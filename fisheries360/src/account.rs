//! Signed-in account settings and administrator-issued team invitations.
use crate::*;

pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS account_profiles(
            user_id INTEGER PRIMARY KEY REFERENCES users(id), profile TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS session_clients(
            session TEXT PRIMARY KEY REFERENCES sessions(token_hash) ON DELETE CASCADE,
            device TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS team_invites(
            id INTEGER PRIMARY KEY, digest TEXT UNIQUE NOT NULL, name TEXT NOT NULL COLLATE NOCASE,
            role TEXT NOT NULL, farm INTEGER NOT NULL REFERENCES farms(id),
            issuer INTEGER NOT NULL REFERENCES users(id), expires INTEGER NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending');
        CREATE INDEX IF NOT EXISTS account_activity ON security_events(actor_id,seq);
    ",
    )
    .map_err(internal)
}

pub fn device(h: &HeaderMap) -> String {
    let ua = h
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let label = |choices: &[(&str, &str)], fallback: &str| {
        choices
            .iter()
            .find(|(needle, _)| ua.contains(*needle))
            .map(|(_, label)| label.to_string())
            .unwrap_or_else(|| fallback.into())
    };
    format!(
        "{} · {}",
        label(
            &[
                ("Edg", "Edge"),
                ("Firefox", "Firefox"),
                ("FxiOS", "Firefox"),
                ("Chrome", "Chrome"),
                ("CriOS", "Chrome"),
                ("Safari", "Safari")
            ],
            "Browser"
        ),
        label(
            &[
                ("Android", "Android"),
                ("iPhone", "iPhone"),
                ("iPad", "iPad"),
                ("Windows", "Windows"),
                ("Macintosh", "Mac"),
                ("Linux", "Linux")
            ],
            "Unknown device"
        )
    )
}

fn history(c: &Connection, uid: Option<i64>) -> ApiResult<Vec<Value>> {
    let mut s = c
        .prepare(
            "SELECT actor,at,action,detail FROM security_events
        WHERE (?1 IS NULL OR actor_id=?1) AND (action LIKE 'login.%' OR action LIKE 'logout%'
        OR action LIKE 'mfa.%' OR action LIKE 'password.%' OR action LIKE 'sso.login%')
        ORDER BY seq DESC LIMIT 40",
        )
        .map_err(internal)?;
    let rows = s
        .query_map([uid], |r| {
            let meta: Value = serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or(Value::Null);
            Ok(
                json!({"name":r.get::<_,String>(0)?,"at":r.get::<_,String>(1)?,
            "action":r.get::<_,String>(2)?,"device":meta["device"]}),
            )
        })
        .map_err(internal)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(internal)
}

pub async fn get_account(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        let raw: Option<String> = c
            .query_row(
                "SELECT profile FROM account_profiles WHERE user_id=?1",
                [u.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal)?;
        let profile: Value =
            serde_json::from_str(raw.as_deref().unwrap_or("{}")).map_err(internal)?;
        let mut access = vec![];
        let mut stmt = c
            .prepare("SELECT id,name FROM farms ORDER BY id")
            .map_err(internal)?;
        for row in stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(internal)?
        {
            let (id, name) = row.map_err(internal)?;
            if u.farm(id).is_err() {
                continue;
            }
            let (role, permissions) = policy::effective(c, &u, id)?;
            access.push(json!({"id":id,"name":name,"role":role,"permissions":permissions}));
        }
        Ok(Json(
            json!({"profile":profile,"farms":access,"history":history(c,Some(u.id))?}),
        ))
    })
    .await
}

pub async fn update(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let mut profile = json!({});
    for (key, limit) in [
        ("displayName", 80),
        ("phone", 32),
        ("email", 180),
        ("jobTitle", 80),
        ("photo", 100000),
    ] {
        let text = v[key].as_str().unwrap_or("").trim();
        if text.chars().count() > limit || text.chars().any(char::is_control) {
            return Err(invalid("Invalid profile field length or format."));
        }
        if key == "photo"
            && !text.is_empty()
            && !text
                .strip_prefix("data:image/jpeg;base64,/9j/")
                .is_some_and(|s| {
                    s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
                })
        {
            return Err(invalid("Choose a smaller JPEG photo."));
        }
        if key == "email"
            && !text.is_empty()
            && !text
                .split_once('@')
                .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('@'))
        {
            return Err(invalid("Enter a valid contact email."));
        }
        profile[key] = json!(text);
    }
    if !matches!(v["theme"].as_str(), Some("dark" | "light" | "system"))
        || !matches!(v["language"].as_str(), Some("en" | "hi"))
    {
        return Err(invalid("Select a valid language and appearance."));
    }
    for k in ["theme", "language"] {
        profile[k] = v[k].clone()
    }
    for k in ["waterAlerts", "taskAlerts"] {
        profile[k] = json!(v[k].as_bool().unwrap_or(true))
    }
    database(state,move|c|{
        let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
        let u=auth::user(&tx,&h)?;
        tx.execute("INSERT INTO account_profiles VALUES(?1,?2) ON CONFLICT(user_id) DO UPDATE SET profile=excluded.profile",
            params![u.id,profile.to_string()]).map_err(internal)?;
        enterprise::event(&tx,&u,None,"profile.updated",&u.id.to_string(),json!({}))?;
        tx.commit().map_err(internal)?;
        Ok(Json(profile))
    }).await
}

pub async fn security(
    State(state): State<AppState>,
    Path(action): Path<String>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        let event = match action.as_str() {
            "password" => {
                mfa::attempts(&tx, u.id)?;
                let old = v["currentPassword"].as_str().unwrap_or("");
                if !mfa::password(&tx, &u, old)? {
                    mfa::failed(&tx, &u)?;
                    tx.commit().map_err(internal)?;
                    return Err(invalid("The current password is incorrect."));
                }
                if v["password"] == old {
                    return Err(invalid("Choose a different password."));
                }
                let hash = auth::hash_password(&v)?;
                tx.execute(
                    "UPDATE users SET password_hash=?1 WHERE id=?2",
                    params![hash, u.id],
                )
                .map_err(internal)?;
                tx.execute("DELETE FROM mfa_attempts WHERE user_id=?1", [u.id])
                    .map_err(internal)?;
                "password.changed"
            }
            "logout-all" => "logout.all",
            _ => return Err(invalid("Unknown account action.")),
        };
        tx.execute("DELETE FROM sessions WHERE user_id=?1", [u.id])
            .map_err(internal)?;
        enterprise::event(
            &tx,
            &u,
            None,
            event,
            &u.id.to_string(),
            json!({"device":device(&h)}),
        )?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"ok":true})))
    })
    .await
}

pub async fn team(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{
        auth::user(c,&h)?.admin()?;
        let mut s=c.prepare("SELECT i.id,i.name,i.role,f.name,i.expires FROM team_invites i JOIN farms f ON i.farm=f.id
            WHERE i.status='pending' AND i.expires>?1 ORDER BY i.id DESC").map_err(internal)?;
        let invites=s.query_map([auth::epoch()],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
            "role":r.get::<_,String>(2)?,"farm":r.get::<_,String>(3)?,"expires":r.get::<_,i64>(4)?})))
            .map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
        Ok(Json(json!({"invites":invites,"history":history(c,None)?})))
    }).await
}

pub async fn invite(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{
        let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
        let u=auth::user(&tx,&h)?;
        u.admin()?;
        let result=if let Some(id)=v["cancel"].as_i64(){
            if tx.execute("UPDATE team_invites SET status='cancelled' WHERE id=?1 AND status='pending'",[id]).map_err(internal)?!=1{return Err(invalid("Invitation is no longer pending."))}
            enterprise::event(&tx,&u,None,"invite.cancelled",&id.to_string(),json!({}))?;
            json!({"ok":true})
        }else{
            let name=domain::s(&v,"name").map_err(invalid)?;
            let role=domain::s(&v,"role").map_err(invalid)?;
            let farm=v["farm"].as_i64().ok_or_else(||invalid("Choose a farm."))?;
            if name.chars().count()>120 || name.starts_with("[DEMO]") || !matches!(role.as_str(),"viewer"|"operator"|"manager"|"accountant"|"auditor"|"approver"){
                return Err(invalid("Choose a valid username and team role."))
            }
            let available:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM farms WHERE id=?1)
                AND NOT EXISTS(SELECT 1 FROM users WHERE name=?2)
                AND NOT EXISTS(SELECT 1 FROM team_invites WHERE name=?2 AND status='pending' AND expires>?3)",
                params![farm,name,auth::epoch()],|r|r.get(0)).map_err(internal)?;
            if !available{return Err(invalid("Check the farm, existing users and pending invitations."))}
            let token=uuid::Uuid::new_v4().simple().to_string();
            tx.execute("INSERT INTO team_invites(digest,name,role,farm,issuer,expires) VALUES(?1,?2,?3,?4,?5,?6)",
                params![auth::digest(&token),name,role,farm,u.id,auth::epoch()+172800]).map_err(internal)?;
            enterprise::event(&tx,&u,Some(farm),"invite.created",&tx.last_insert_rowid().to_string(),json!({"name":name,"role":role}))?;
            json!({"token":token})
        };
        tx.commit().map_err(internal)?;
        Ok(Json(result))
    }).await
}

pub async fn join(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let digest = auth::digest(v["token"].as_str().unwrap_or(""));
    database(state,move|c|{
        let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
        let (id,name,role,farm):(i64,String,String,i64)=tx.query_row(
            "SELECT i.id,i.name,i.role,i.farm FROM team_invites i JOIN users u ON u.id=i.issuer
             WHERE i.digest=?1 AND i.status='pending' AND i.expires>?2 AND u.role='admin' AND u.disabled=0",
            params![digest,auth::epoch()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))
            .optional().map_err(internal)?.ok_or_else(||invalid("This invitation is expired, cancelled or already used."))?;
        let created=auth::create(&tx,&json!({"name":name,"role":role,"farms":[farm],"password":v["password"]}),false)?;
        tx.execute("UPDATE team_invites SET status='accepted' WHERE id=?1",[id]).map_err(internal)?;
        enterprise::event(&tx,&created,Some(farm),"invite.accepted",&id.to_string(),json!({"role":role}))?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"name":name})))
    }).await
}
