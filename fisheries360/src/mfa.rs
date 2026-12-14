use crate::{
    auth, database, enterprise, internal, invalid, local_request, ApiError, ApiResult, AppState,
};
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordVerifier},
    Argon2,
};
use axum::{
    extract::{Path, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use totp_rs::{Builder, Secret, Totp};
pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS user_mfa(user_id INTEGER PRIMARY KEY REFERENCES users(id),secret BLOB,pending_secret BLOB,pending_until INTEGER NOT NULL DEFAULT 0,enabled INTEGER NOT NULL DEFAULT 0,last_step INTEGER NOT NULL DEFAULT -1);CREATE TABLE IF NOT EXISTS mfa_recovery(user_id INTEGER NOT NULL REFERENCES users(id),code_hash TEXT NOT NULL,PRIMARY KEY(user_id,code_hash));CREATE TABLE IF NOT EXISTS mfa_attempts(user_id INTEGER PRIMARY KEY,attempts INTEGER NOT NULL,locked_until INTEGER NOT NULL);").map_err(internal)?;
    let has = {
        let mut stmt = c.prepare("PRAGMA table_info(sessions)").map_err(internal)?;
        let cols = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(internal)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(internal)?;
        cols.iter().any(|x| x == "mfa_verified")
    };
    if !has {
        c.execute(
            "ALTER TABLE sessions ADD COLUMN mfa_verified INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(internal)?;
    }
    Ok(())
}
pub fn random<const N: usize>() -> ApiResult<[u8; N]> {
    let mut out = [0; N];
    getrandom::fill(&mut out).map_err(internal)?;
    Ok(out)
}
pub fn load_key(path: &std::path::Path, db: &std::path::Path) -> ApiResult<[u8; 32]> {
    if path.exists() {
        let key: [u8; 32] = std::fs::read(path)
            .map_err(internal)?
            .try_into()
            .map_err(|_| internal("MFA master key must contain exactly 32 bytes"))?;
        let c = crate::connection(db)?;
        let mut stmt = c
            .prepare("SELECT user_id,secret FROM user_mfa WHERE enabled=1")
            .map_err(internal)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?)))
            .map_err(internal)?;
        for row in rows {
            let (uid, secret) = row.map_err(internal)?;
            open(&key, uid, &secret)?;
        }
        return Ok(key);
    }
    let c = crate::connection(db)?;
    let enabled: i64 = c
        .query_row("SELECT COUNT(*) FROM user_mfa WHERE enabled=1", [], |r| {
            r.get(0)
        })
        .map_err(internal)?;
    if enabled > 0 {
        return Err(internal(
            "MFA master key is missing. Restore the original key backup before starting.",
        ));
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(internal)?
    }
    let key = random()?;
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(internal)?;
    file.write_all(&key).map_err(internal)?;
    file.sync_all().map_err(internal)?;
    Ok(key)
}
fn seal(key: &[u8; 32], uid: i64, secret: &[u8]) -> ApiResult<Vec<u8>> {
    let nonce = random::<12>()?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(internal)?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: secret,
                aad: &uid.to_le_bytes(),
            },
        )
        .map_err(|_| internal("Could not encrypt MFA secret"))?;
    let mut out = nonce.to_vec();
    out.extend(ciphertext);
    Ok(out)
}
fn open(key: &[u8; 32], uid: i64, ciphertext: &[u8]) -> ApiResult<Vec<u8>> {
    if ciphertext.len() < 28 {
        return Err(internal("Invalid encrypted MFA secret"));
    }
    Aes256Gcm::new_from_slice(key)
        .map_err(internal)?
        .decrypt(
            Nonce::from_slice(&ciphertext[..12]),
            Payload {
                msg: &ciphertext[12..],
                aad: &uid.to_le_bytes(),
            },
        )
        .map_err(|_| internal("MFA key does not match this database"))
}
pub fn authenticator(secret: Vec<u8>, name: &str) -> ApiResult<Totp> {
    Builder::new()
        .with_secret(secret)
        .with_account_name(name)
        .with_issuer(Some("Fisheries 360"))
        .with_skew(1)
        .build()
        .map_err(internal)
}
fn enabled(c: &Connection, uid: i64) -> ApiResult<bool> {
    c.query_row(
        "SELECT enabled FROM user_mfa WHERE user_id=?1",
        [uid],
        |r| r.get(0),
    )
    .optional()
    .map_err(internal)
    .map(|b| b.unwrap_or(false))
}
pub(crate) fn attempts(c: &Connection, uid: i64) -> ApiResult<()> {
    let until: Option<i64> = c
        .query_row(
            "SELECT locked_until FROM mfa_attempts WHERE user_id=?1",
            [uid],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?;
    if until.unwrap_or(0) > auth::epoch() {
        Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many authentication attempts. Wait five minutes.".into(),
        ))
    } else {
        Ok(())
    }
}
pub(crate) fn failed(c: &Connection, u: &auth::User) -> ApiResult<()> {
    c.execute("INSERT INTO mfa_attempts(user_id,attempts,locked_until)VALUES(?1,1,0)ON CONFLICT(user_id)DO UPDATE SET attempts=CASE WHEN locked_until>0 AND locked_until<=?2 THEN 1 ELSE attempts+1 END,locked_until=CASE WHEN locked_until>0 AND locked_until<=?2 THEN 0 WHEN attempts>=4 THEN ?2+300 ELSE 0 END",params![u.id,auth::epoch()]).map_err(internal)?;
    enterprise::event(
        c,
        u,
        None,
        "mfa.authentication_failed",
        &u.id.to_string(),
        json!({}),
    )
}
pub(crate) fn password(c: &Connection, u: &auth::User, input: &str) -> ApiResult<bool> {
    if input.len() > 128 {
        return Ok(false);
    }
    let hash: String = c
        .query_row("SELECT password_hash FROM users WHERE id=?1", [u.id], |r| {
            r.get(0)
        })
        .map_err(internal)?;
    Ok(PasswordHash::new(&hash)
        .map(|h| {
            Argon2::default()
                .verify_password(input.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false))
}
/// Called inside the same immediate transaction that creates the authenticated session.
pub fn verify_login(
    c: &Connection,
    uid: i64,
    name: &str,
    input: &str,
    key: &[u8; 32],
) -> ApiResult<bool> {
    if !enabled(c, uid)? {
        return Ok(false);
    }
    let (secret, last): (Vec<u8>, i64) = c
        .query_row(
            "SELECT secret,last_step FROM user_mfa WHERE user_id=?1",
            [uid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(internal)?;
    let code = input.trim().to_uppercase();
    let hash = auth::digest(&code);
    let recovery: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM mfa_recovery WHERE user_id=?1 AND code_hash=?2)",
            params![uid, hash],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if recovery {
        c.execute(
            "DELETE FROM mfa_recovery WHERE user_id=?1 AND code_hash=?2",
            params![uid, hash],
        )
        .map_err(internal)?;
        return Ok(true);
    }
    let totp = authenticator(open(key, uid, &secret)?, name)?;
    if let Some(step) = totp.check(&code, auth::epoch() as u64) {
        if step as i64 > last {
            c.execute(
                "UPDATE user_mfa SET last_step=?1 WHERE user_id=?2",
                params![step as i64, uid],
            )
            .map_err(internal)?;
            return Ok(true);
        }
    }
    Err(ApiError(
        StatusCode::UNAUTHORIZED,
        "Authentication code is invalid, expired or already used.".into(),
    ))
}
pub async fn status(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let required = state.require_mfa;
    database(state,move|c|{let u=auth::user(c,&h)?;let recovery:i64=c.query_row("SELECT COUNT(*) FROM mfa_recovery WHERE user_id=?1",[u.id],|r|r.get(0)).map_err(internal)?;let verified:bool=c.query_row("SELECT mfa_verified FROM sessions WHERE token_hash=?1",[auth::digest(&auth::token(&h))],|r|r.get(0)).map_err(internal)?;Ok(Json(json!({"enabled":enabled(c,u.id)?,"recoveryCodesRemaining":recovery,"sessionVerified":verified,"requiredForPrivilegedActions":required})))}).await
}
pub async fn action(
    State(state): State<AppState>,
    Path(action): Path<String>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let key = state.vault_key.clone();
    database(state,move|c|{let u=auth::user(c,&h)?;attempts(c,u.id)?;if !password(c,&u,v["password"].as_str().unwrap_or(""))?{failed(c,&u)?;return Err(ApiError(StatusCode::UNAUTHORIZED,"Password verification failed.".into()))}
 let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let outcome=(||->ApiResult<Value>{match action.as_str(){
 "verify"=>{if !verify_login(&tx,u.id,&u.name,v["code"].as_str().unwrap_or(""),&key)?{return Err(invalid("Enroll an authenticator first."))}tx.execute("UPDATE sessions SET mfa_verified=1 WHERE user_id=?1 AND token_hash=?2",params![u.id,auth::digest(&auth::token(&h))]).map_err(internal)?;Ok(json!({"verified":true}))},
 "enroll"=>{if enabled(&tx,u.id)?{return Err(invalid("Disable existing MFA using a current code before enrolling another authenticator."))}let raw=random::<20>()?;let totp=authenticator(raw.to_vec(),&u.name)?;tx.execute("INSERT INTO user_mfa(user_id,pending_secret,pending_until)VALUES(?1,?2,?3)ON CONFLICT(user_id)DO UPDATE SET pending_secret=excluded.pending_secret,pending_until=excluded.pending_until",params![u.id,seal(&key,u.id,&raw)?,auth::epoch()+600]).map_err(internal)?;Ok(json!({"secret":Secret::from(raw).to_base32(),"uri":totp.to_url().map_err(internal)?,"expiresInSeconds":600}))},
 "confirm"=>{let pending:Option<(Vec<u8>,i64)>=tx.query_row("SELECT pending_secret,pending_until FROM user_mfa WHERE user_id=?1 AND pending_secret IS NOT NULL AND enabled=0",[u.id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;let(secret,until)=pending.ok_or_else(||invalid("Start authenticator enrollment first."))?;if until<auth::epoch(){return Err(invalid("Enrollment expired. Start again."))}let totp=authenticator(open(&key,u.id,&secret)?,&u.name)?;let step=totp.check(v["code"].as_str().unwrap_or(""),auth::epoch()as u64).ok_or_else(||ApiError(StatusCode::UNAUTHORIZED,"Invalid authenticator code.".into()))?;tx.execute("UPDATE user_mfa SET secret=pending_secret,pending_secret=NULL,pending_until=0,enabled=1,last_step=?2 WHERE user_id=?1",params![u.id,step as i64]).map_err(internal)?;tx.execute("DELETE FROM mfa_recovery WHERE user_id=?1",[u.id]).map_err(internal)?;let mut recovery=vec![];for _ in 0..10{let code=random::<12>()?.iter().map(|b|format!("{b:02X}")).collect::<String>();tx.execute("INSERT INTO mfa_recovery(user_id,code_hash)VALUES(?1,?2)",params![u.id,auth::digest(&code)]).map_err(internal)?;recovery.push(code)}let current=auth::digest(&auth::token(&h));tx.execute("DELETE FROM sessions WHERE user_id=?1 AND token_hash<>?2",params![u.id,current]).map_err(internal)?;tx.execute("UPDATE sessions SET mfa_verified=1 WHERE user_id=?1 AND token_hash=?2",params![u.id,current]).map_err(internal)?;Ok(json!({"enabled":true,"recoveryCodes":recovery}))},
 "disable"=>{if !enabled(&tx,u.id)?{return Err(invalid("MFA is not enabled."))}verify_login(&tx,u.id,&u.name,v["code"].as_str().unwrap_or(""),&key)?;tx.execute("DELETE FROM user_mfa WHERE user_id=?1",[u.id]).map_err(internal)?;tx.execute("DELETE FROM mfa_recovery WHERE user_id=?1",[u.id]).map_err(internal)?;let current=auth::digest(&auth::token(&h));tx.execute("DELETE FROM sessions WHERE user_id=?1 AND token_hash<>?2",params![u.id,current]).map_err(internal)?;tx.execute("UPDATE sessions SET mfa_verified=0 WHERE user_id=?1",[u.id]).map_err(internal)?;Ok(json!({"enabled":false}))},
 _=>Err(invalid("Unknown MFA action."))}})();
 match outcome{Ok(response)=>{tx.execute("DELETE FROM mfa_attempts WHERE user_id=?1",[u.id]).map_err(internal)?;enterprise::event(&tx,&u,None,&format!("mfa.{action}"),&u.id.to_string(),json!({}))?;tx.commit().map_err(internal)?;Ok(Json(response))},Err(error)=>{drop(tx);if error.0==StatusCode::UNAUTHORIZED{failed(c,&u)?;}Err(error)}}
 }).await
}
pub async fn privileged_gate(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    if !state.require_mfa {
        return next.run(request).await;
    }
    let path = request.uri().path();
    let write = request.method() != axum::http::Method::GET;
    let privileged = (write
        && [
            "/api/documents",
            "/api/users",
            "/api/sso/link",
            "/api/employee/links",
            "/api/employee/leave/review",
            "/api/farms",
            "/api/roles",
            "/api/memberships",
            "/api/periods",
            "/api/device-keys",
            "/api/sessions",
        ]
        .iter()
        .any(|p| path == *p || path.starts_with(&format!("{p}/"))))
        || ["/api/system-backup", "/api/backup"].contains(&path);
    if !privileged {
        return next.run(request).await;
    }
    let headers = request.headers().clone();
    match database(state, move |c| {
        let u = auth::user(c, &headers)?;
        let verified: bool = c
            .query_row(
                "SELECT mfa_verified FROM sessions WHERE token_hash=?1",
                [auth::digest(&auth::token(&headers))],
                |r| r.get(0),
            )
            .map_err(internal)?;
        if !enabled(c, u.id)? || !verified {
            return Err(ApiError(
                StatusCode::PRECONDITION_REQUIRED,
                "Enable authenticator MFA in Security & sessions before privileged ERP actions."
                    .into(),
            ));
        }
        Ok(())
    })
    .await
    {
        Ok(()) => next.run(request).await,
        Err(error) => error.into_response(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authenticated_encryption_rejects_wrong_key_or_identity() {
        let key = [7u8; 32];
        let encrypted = seal(&key, 1, b"sensitive-secret").unwrap();
        assert_eq!(open(&key, 1, &encrypted).unwrap(), b"sensitive-secret");
        assert!(open(&[8; 32], 1, &encrypted).is_err());
        assert!(open(&key, 2, &encrypted).is_err());
    }
}
#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::server_tests::{admin, headers, TestDb};
    use tower::ServiceExt;
    #[tokio::test]
    async fn enrollment_replay_recovery_and_privileged_gate() {
        let db = TestDb::new();
        let h = admin(&db).await;
        let mut state = db.state();
        state.require_mfa = true;
        let blocked = crate::application(state.clone())
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/documents")
                    .header("host", "localhost:3600")
                    .header("cookie", h["cookie"].clone())
                    .header("origin", "http://localhost:3600")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked.status(), StatusCode::PRECONDITION_REQUIRED);
        let enrolled = action(
            State(state.clone()),
            Path("enroll".into()),
            h.clone(),
            Json(json!({"password":"test-only-password-123"})),
        )
        .await
        .unwrap()
        .0;
        assert!(enrolled["uri"].as_str().unwrap().starts_with("otpauth://"));
        let c = crate::connection(&db.path).unwrap();
        let secret: Vec<u8> = c
            .query_row(
                "SELECT pending_secret FROM user_mfa WHERE user_id=1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let raw = open(&[7; 32], 1, &secret).unwrap();
        assert_ne!(secret, raw);
        let code = authenticator(raw, "Admin")
            .unwrap()
            .generate_current()
            .to_string();
        drop(c);
        let confirmed = action(
            State(state.clone()),
            Path("confirm".into()),
            h.clone(),
            Json(json!({"password":"test-only-password-123","code":code})),
        )
        .await
        .unwrap()
        .0;
        assert_eq!(confirmed["recoveryCodes"].as_array().unwrap().len(), 10);
        assert!(
            status(State(state.clone()), h.clone()).await.unwrap().0["sessionVerified"]
                .as_bool()
                .unwrap()
        );
        assert!(auth::login(
            state.clone(),
            json!({"name":"Admin","password":"test-only-password-123"}),
            false
        )
        .await
        .is_err());
        assert!(auth::login(
            state.clone(),
            json!({"name":"Admin","password":"test-only-password-123","code":code}),
            false
        )
        .await
        .is_err());
        let recovery = confirmed["recoveryCodes"][0].as_str().unwrap();
        let (_, cookie) = auth::login(
            state.clone(),
            json!({"name":"Admin","password":"test-only-password-123","code":recovery}),
            false,
        )
        .await
        .unwrap();
        assert!(auth::login(
            state.clone(),
            json!({"name":"Admin","password":"test-only-password-123","code":recovery}),
            false
        )
        .await
        .is_err());
        let allowed = crate::application(state.clone())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/system-backup")
                    .header("host", "localhost:3600")
                    .header("cookie", cookie.split(';').next().unwrap())
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let mut hh = headers();
        hh.insert(
            axum::http::header::COOKIE,
            cookie.split(';').next().unwrap().parse().unwrap(),
        );
        assert_eq!(
            status(State(state), hh).await.unwrap().0["recoveryCodesRemaining"],
            9
        );
    }
    #[test]
    fn missing_key_never_replaces_enabled_authenticator() {
        let db = TestDb::new();
        let c = crate::connection(&db.path).unwrap();
        c.execute(
            "INSERT INTO users(name,password_hash,role,farms)VALUES('Test','unused','admin','[1]')",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO user_mfa(user_id,enabled,secret)VALUES(1,1,X'01')",
            [],
        )
        .unwrap();
        let path = db.path.with_extension("missing-key");
        assert!(load_key(&path, &db.path).is_err());
        assert!(!path.exists());
    }
}
