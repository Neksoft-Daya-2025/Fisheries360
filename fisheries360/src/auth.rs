use crate::{database, internal, invalid, ApiError, ApiResult, AppState};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::http::{header, HeaderMap, StatusCode};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
#[derive(Clone, Debug)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub role: String,
    pub farms: Vec<i64>,
}
impl User {
    pub fn public(&self) -> Value {
        json!({"id":self.id,"name":self.name,"role":self.role,"farms":self.farms})
    }
    pub fn farm(&self, id: i64) -> ApiResult<()> {
        if self.role == "admin" || self.farms.contains(&id) {
            Ok(())
        } else {
            Err(ApiError(
                StatusCode::FORBIDDEN,
                "You do not have access to this farm.".into(),
            ))
        }
    }
    pub fn admin(&self) -> ApiResult<()> {
        if self.role == "admin" {
            Ok(())
        } else {
            Err(ApiError(
                StatusCode::FORBIDDEN,
                "Administrator access is required.".into(),
            ))
        }
    }
}
pub fn epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn digest(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
pub fn schema(conn: &Connection) -> ApiResult<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY,name TEXT NOT NULL COLLATE NOCASE UNIQUE,password_hash TEXT NOT NULL,role TEXT NOT NULL,farms TEXT NOT NULL,disabled INTEGER NOT NULL DEFAULT 0); CREATE TABLE IF NOT EXISTS sessions(token_hash TEXT PRIMARY KEY,user_id INTEGER NOT NULL,expires INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS login_attempts(name TEXT PRIMARY KEY,attempts INTEGER NOT NULL,locked_until INTEGER NOT NULL);").map_err(internal)?;
    let has_disabled: bool = {
        let mut stmt = conn.prepare("PRAGMA table_info(users)").map_err(internal)?;
        let columns = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(internal)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(internal)?;
        columns.iter().any(|c| c == "disabled")
    };
    if !has_disabled {
        conn.execute(
            "ALTER TABLE users ADD COLUMN disabled INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(internal)?;
    }
    Ok(())
}
pub(crate) fn hash_password(v: &Value) -> ApiResult<String> {
    let password = v["password"].as_str().unwrap_or("");
    if password.len() < 12 || password.len() > 128 {
        return Err(invalid("Use a password of 12–128 characters."));
    }
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes()).map_err(internal)?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(internal)
}
fn grants(conn: &Connection, v: &Value) -> ApiResult<Vec<i64>> {
    let ids = v["farms"]
        .as_array()
        .ok_or_else(|| invalid("Select at least one farm."))?;
    let mut farms = vec![];
    for id in ids {
        let id = id.as_i64().ok_or_else(|| invalid("Invalid farm ID."))?;
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM farms WHERE id=?1)",
                [id],
                |r| r.get(0),
            )
            .map_err(internal)?;
        if !exists {
            return Err(invalid("Selected farm does not exist."));
        }
        if !farms.contains(&id) {
            farms.push(id)
        }
    }
    if farms.is_empty() {
        return Err(invalid("Select at least one farm."));
    }
    Ok(farms)
}
pub fn cookie(token: &str) -> String {
    format!("f360_session={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age=28800")
}
pub fn token(headers: &HeaderMap) -> String {
    headers
        .get(header::COOKIE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("")
        .split(';')
        .find_map(|c| c.trim().strip_prefix("f360_session="))
        .unwrap_or("")
        .to_owned()
}
pub fn user(conn: &Connection, headers: &HeaderMap) -> ApiResult<User> {
    let token = token(headers);
    if token.is_empty() {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "Please sign in.".into()));
    }
    conn.query_row("SELECT u.id,u.name,u.role,u.farms FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?1 AND s.expires>?2 AND u.disabled=0",params![digest(&token),epoch()],|r|{let farms:String=r.get(3)?;Ok(User{id:r.get(0)?,name:r.get(1)?,role:r.get(2)?,farms:serde_json::from_str(&farms).unwrap_or_default()})}).optional().map_err(internal)?.ok_or(ApiError(StatusCode::UNAUTHORIZED,"Your session has expired. Please sign in.".into()))
}
pub fn create(conn: &Connection, v: &Value, setup: bool) -> ApiResult<User> {
    let name = crate::domain::s(v, "name").map_err(invalid)?;
    let role = if setup {
        "admin".into()
    } else {
        crate::domain::s(v, "role").map_err(invalid)?
    };
    if ![
        "admin",
        "manager",
        "operator",
        "viewer",
        "accountant",
        "approver",
        "auditor",
    ]
    .contains(&role.as_str())
    {
        return Err(invalid("Invalid user role."));
    }
    let farms = if setup { vec![1] } else { grants(conn, v)? };
    let hash = hash_password(v)?;
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE name=?1)",
            [&name],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if exists {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Username already exists.".into(),
        ));
    }
    conn.execute(
        "INSERT INTO users(name,password_hash,role,farms) VALUES (?1,?2,?3,?4)",
        params![
            name,
            hash,
            role,
            serde_json::to_string(&farms).map_err(internal)?
        ],
    )
    .map_err(internal)?;
    Ok(User {
        id: conn.last_insert_rowid(),
        name,
        role,
        farms,
    })
}
pub async fn login(state: AppState, v: Value, setup: bool) -> ApiResult<(Value, String)> {
    let vault_key = state.vault_key.clone();
    database(state,move|conn|{
 if setup {let tx=conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let count:i64=tx.query_row("SELECT COUNT(*) FROM users",[],|r|r.get(0)).map_err(internal)?;if count>0{return Err(ApiError(StatusCode::CONFLICT,"Setup is already complete.".into()))}let user=create(&tx,&v,true)?;let token=Uuid::new_v4().to_string();tx.execute("INSERT INTO sessions(token_hash,user_id,expires) VALUES(?1,?2,?3)",params![digest(&token),user.id,epoch()+28800]).map_err(internal)?;tx.commit().map_err(internal)?;return Ok((user.public(),cookie(&token)))}
 let name=crate::domain::s(&v,"name").map_err(invalid)?;let key=name.to_lowercase();let blocked:Option<i64>=conn.query_row("SELECT locked_until FROM login_attempts WHERE name=?1",[&key],|r|r.get(0)).optional().map_err(internal)?;if blocked.unwrap_or(0)>epoch(){return Err(ApiError(StatusCode::TOO_MANY_REQUESTS,"Too many attempts. Try again in 5 minutes.".into()))}
 let row:Option<(i64,String,String,String,String)>=conn.query_row("SELECT id,name,password_hash,role,farms FROM users WHERE name=?1 AND disabled=0",[&name],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(internal)?;
 let password=v["password"].as_str().unwrap_or("");if password.len()>128{return Err(invalid("Invalid credentials."))}
 let valid=row.as_ref().map(|r|PasswordHash::new(&r.2).map(|hash|Argon2::default().verify_password(password.as_bytes(),&hash).is_ok()).unwrap_or(false)).unwrap_or(false);
 if !valid {conn.execute("INSERT INTO login_attempts(name,attempts,locked_until) VALUES(?1,1,0) ON CONFLICT(name) DO UPDATE SET attempts=CASE WHEN locked_until>0 AND locked_until<=?2 THEN 1 ELSE attempts+1 END,locked_until=CASE WHEN locked_until>0 AND locked_until<=?2 THEN 0 WHEN attempts>=4 THEN ?2+300 ELSE 0 END",params![key,epoch()]).map_err(internal)?;let actor=User{id:row.as_ref().map(|r|r.0).unwrap_or(0),name:name.clone(),role:"unauthenticated".into(),farms:vec![]};crate::enterprise::event(conn,&actor,None,"login.failed",&name,json!({}))?;return Err(ApiError(StatusCode::UNAUTHORIZED,"Incorrect username or password.".into()))}

 let (uid,name,_,role,farms)=row.unwrap();let user=User{id:uid,name,role,farms:serde_json::from_str(&farms).map_err(internal)?};let tx=conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
 let verified=match crate::mfa::verify_login(&tx,uid,&user.name,v["code"].as_str().unwrap_or(""),&vault_key){Ok(ok)=>ok,Err(e)=>{drop(tx);conn.execute("INSERT INTO login_attempts(name,attempts,locked_until) VALUES(?1,1,0) ON CONFLICT(name) DO UPDATE SET attempts=CASE WHEN locked_until>0 AND locked_until<=?2 THEN 1 ELSE attempts+1 END,locked_until=CASE WHEN locked_until>0 AND locked_until<=?2 THEN 0 WHEN attempts>=4 THEN ?2+300 ELSE 0 END",params![key,epoch()]).map_err(internal)?;return Err(e)}};
 let token=Uuid::new_v4().to_string();tx.execute("DELETE FROM sessions WHERE expires<=?1",[epoch()]).map_err(internal)?;tx.execute("INSERT INTO sessions(token_hash,user_id,expires,mfa_verified) VALUES(?1,?2,?3,?4)",params![digest(&token),uid,epoch()+28800,verified]).map_err(internal)?;tx.execute("DELETE FROM login_attempts WHERE name=?1",[key]).map_err(internal)?;tx.commit().map_err(internal)?;Ok((user.public(),cookie(&token)))
 }).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn farm_grants_and_admin_guard() {
        let operator = User {
            id: 1,
            name: "Op".into(),
            role: "operator".into(),
            farms: vec![2],
        };
        assert!(operator.farm(2).is_ok());
        assert!(operator.farm(1).is_err());
        assert!(operator.admin().is_err());
        let viewer = User {
            role: "viewer".into(),
            ..operator
        };
        assert!(viewer.admin().is_err());
    }
}
pub fn update(conn: &mut Connection, current: &User, target: i64, v: &Value) -> ApiResult<User> {
    current.admin()?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(internal)?;
    let exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id=?1)",
            [target],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if !exists {
        return Err(invalid("User not found."));
    }
    if let Some(password) = v["resetPassword"].as_str() {
        if target == current.id {
            return Err(invalid("Use My account to change your password."));
        }
        let hash = hash_password(&json!({"password":password}))?;
        if tx.execute("UPDATE users SET password_hash=?1 WHERE id=?2 AND disabled=0",
            params![hash,target]).map_err(internal)? != 1 {
            return Err(invalid("Choose an active account."));
        }
        tx.execute("DELETE FROM sessions WHERE user_id=?1", [target]).map_err(internal)?;
        tx.commit().map_err(internal)?;
        return Ok(current.clone());
    }
    if let Some(disabled) = v["disabled"].as_bool() {
        if target == current.id {
            return Err(invalid("You cannot disable your own account."));
        }
        tx.execute(
            "UPDATE users SET disabled=?1 WHERE id=?2",
            params![disabled, target],
        )
        .map_err(internal)?;
        tx.execute("DELETE FROM sessions WHERE user_id=?1", [target])
            .map_err(internal)?;
        tx.commit().map_err(internal)?;
        return Ok(current.clone());
    }
    let name = crate::domain::s(v, "name").map_err(invalid)?;
    let role = crate::domain::s(v, "role").map_err(invalid)?;
    if ![
        "admin",
        "manager",
        "operator",
        "viewer",
        "accountant",
        "approver",
        "auditor",
    ]
    .contains(&role.as_str())
    {
        return Err(invalid("Invalid role."));
    }
    if target == current.id && role != "admin" {
        return Err(invalid("You cannot remove your own administrator role."));
    }
    let farms = grants(&tx, v)?;
    let duplicate: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE name=?1 AND id<>?2)",
            params![name, target],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if duplicate {
        return Err(invalid("Username already exists."));
    }
    tx.execute(
        "UPDATE users SET name=?1,role=?2,farms=?3 WHERE id=?4",
        params![
            name,
            role,
            serde_json::to_string(&farms).map_err(internal)?,
            target
        ],
    )
    .map_err(internal)?;
    tx.execute("DELETE FROM farm_roles WHERE user_id=?1 AND farm_id NOT IN(SELECT value FROM json_each(?2))",params![target,serde_json::to_string(&farms).map_err(internal)?]).map_err(internal)?;
    if v["password"].as_str().is_some_and(|p| !p.is_empty()) {
        let hash = hash_password(v)?;
        tx.execute(
            "UPDATE users SET password_hash=?1 WHERE id=?2",
            params![hash, target],
        )
        .map_err(internal)?;
        tx.execute("DELETE FROM sessions WHERE user_id=?1", [target])
            .map_err(internal)?;
    }
    tx.commit().map_err(internal)?;
    Ok(User {
        id: target,
        name,
        role,
        farms,
    })
}
