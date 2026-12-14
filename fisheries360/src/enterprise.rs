use crate::{
    auth, database, domain, farm_id, internal, invalid, local_request, policy, ApiError, ApiResult,
    AppState,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
pub fn schema(c: &Connection) -> ApiResult<()> {
    policy::schema(c)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS api_requests(farm_id INTEGER NOT NULL REFERENCES farms(id),user_id INTEGER NOT NULL REFERENCES users(id),kind TEXT NOT NULL,request_key TEXT NOT NULL,request_hash TEXT NOT NULL,PRIMARY KEY(farm_id,user_id,kind,request_key));").map_err(internal)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS security_events(seq INTEGER PRIMARY KEY AUTOINCREMENT,farm_id INTEGER,at TEXT NOT NULL,actor_id INTEGER NOT NULL,actor TEXT NOT NULL,action TEXT NOT NULL,target TEXT NOT NULL,detail TEXT NOT NULL,previous_hash TEXT NOT NULL,event_hash TEXT NOT NULL);CREATE TRIGGER IF NOT EXISTS security_events_no_update BEFORE UPDATE ON security_events BEGIN SELECT RAISE(ABORT,'Security events are immutable'); END;CREATE TRIGGER IF NOT EXISTS security_events_no_delete BEFORE DELETE ON security_events BEGIN SELECT RAISE(ABORT,'Security events are immutable'); END;").map_err(internal)?;
    Ok(())
}
pub fn event(
    c: &Connection,
    u: &auth::User,
    farm: Option<i64>,
    action: &str,
    target: &str,
    detail: Value,
) -> ApiResult<()> {
    let own = c.is_autocommit();
    if own {
        c.execute_batch("BEGIN IMMEDIATE").map_err(internal)?;
    }
    let result = (|| {
        let previous: String = c
            .query_row(
                "SELECT event_hash FROM security_events ORDER BY seq DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal)?
            .unwrap_or_else(|| "GENESIS".into());
        let at = domain::now();
        let detail = detail.to_string();
        let contents =
            json!([farm, at, u.id, u.name, action, target, detail, previous]).to_string();
        let hash = auth::digest(&contents);
        c.execute("INSERT INTO security_events(farm_id,at,actor_id,actor,action,target,detail,previous_hash,event_hash) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![farm,at,u.id,u.name,action,target,detail,previous,hash]).map_err(internal)?;
        Ok(())
    })();
    if own {
        if result.is_ok() {
            c.execute_batch("COMMIT").map_err(internal)?;
        } else {
            let _ = c.execute_batch("ROLLBACK");
        }
    }
    result
}
pub fn verify_events(c: &Connection) -> ApiResult<(usize, bool)> {
    let mut stmt=c.prepare("SELECT farm_id,at,actor_id,actor,action,target,detail,previous_hash,event_hash FROM security_events ORDER BY seq").map_err(internal)?;
    let entries = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, Option<i64>>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
            ))
        })
        .map_err(internal)?;
    let mut previous = "GENESIS".to_string();
    let mut count = 0;
    for entry in entries {
        let (farm, at, id, name, action, target, detail, prev, hash) = entry.map_err(internal)?;
        if prev != previous
            || auth::digest(&json!([farm, at, id, name, action, target, detail, prev]).to_string())
                != hash
        {
            return Ok((count, false));
        }
        previous = hash;
        count += 1;
    }
    Ok((count, true))
}
pub async fn roles(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{auth::user(c,&h)?.admin()?;let mut stmt=c.prepare("SELECT name,permissions,builtin FROM roles ORDER BY builtin DESC,name").map_err(internal)?;let values=stmt.query_map([],|r|{let raw:String=r.get(1)?;Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(0)?,"permissions":serde_json::from_str::<Value>(&raw).unwrap_or(json!([])),"builtin":r.get::<_,bool>(2)?}))}).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;Ok(Json(json!({"roles":values,"catalog":policy::catalog()})))}).await
}
pub async fn save_role(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        u.admin()?;
        let name = domain::s(&v, "name").map_err(invalid)?;
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        policy::save_role(&tx, &name, &v["permissions"])?;
        event(
            &tx,
            &u,
            None,
            "role.saved",
            &name,
            json!({"permissions":v["permissions"]}),
        )?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"ok":true})))
    })
    .await
}
pub async fn memberships(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{auth::user(c,&h)?.admin()?;let mut stmt=c.prepare("SELECT m.user_id,m.farm_id,m.role_name,u.name,f.name FROM farm_roles m JOIN users u ON u.id=m.user_id JOIN farms f ON f.id=m.farm_id ORDER BY m.user_id,m.farm_id").map_err(internal)?;let rows=stmt.query_map([],|r|Ok(json!({"userId":r.get::<_,i64>(0)?,"farmId":r.get::<_,i64>(1)?,"role":r.get::<_,String>(2)?,"username":r.get::<_,String>(3)?,"farmName":r.get::<_,String>(4)?}))).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;Ok(Json(json!(rows)))}).await
}
pub async fn assign_role(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        u.admin()?;
        let uid = v["userId"]
            .as_i64()
            .ok_or_else(|| invalid("Select a user."))?;
        let farm = v["farmId"]
            .as_i64()
            .ok_or_else(|| invalid("Select a farm."))?;
        let role = domain::s(&v, "role").map_err(invalid)?;
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        policy::assign(&tx, uid, farm, &role)?;
        event(
            &tx,
            &u,
            Some(farm),
            "membership.changed",
            &uid.to_string(),
            json!({"role":role}),
        )?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"ok":true})))
    })
    .await
}
pub async fn security_events(
    State(state): State<AppState>,
    h: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{auth::user(c,&h)?.admin()?;let(count,valid)=verify_events(c)?;let mut stmt=c.prepare("SELECT seq,farm_id,at,actor,action,target,detail,event_hash FROM security_events ORDER BY seq DESC LIMIT 200").map_err(internal)?;let entries=stmt.query_map([],|r|{let detail:String=r.get(6)?;Ok(json!({"id":r.get::<_,i64>(0)?,"farmId":r.get::<_,Option<i64>>(1)?,"at":r.get::<_,String>(2)?,"actor":r.get::<_,String>(3)?,"action":r.get::<_,String>(4)?,"target":r.get::<_,String>(5)?,"detail":serde_json::from_str::<Value>(&detail).unwrap_or(json!({})),"hash":r.get::<_,String>(7)?}))}).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;Ok(Json(json!({"events":entries,"verifiedCount":count,"chainValid":valid})))}).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn event_chain_detects_tampering_and_triggers_reject_edits() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE users(id INTEGER PRIMARY KEY);CREATE TABLE farms(id INTEGER PRIMARY KEY);").unwrap();
        schema(&c).unwrap();
        let u = auth::User {
            id: 1,
            name: "Test".into(),
            role: "admin".into(),
            farms: vec![1],
        };
        event(&c, &u, Some(1), "test", "record", json!({})).unwrap();
        assert_eq!(verify_events(&c).unwrap(), (1, true));
        assert!(c.execute("DELETE FROM security_events", []).is_err());
        c.execute_batch(
            "DROP TRIGGER security_events_no_update;UPDATE security_events SET action='tampered';",
        )
        .unwrap();
        assert!(!verify_events(&c).unwrap().1);
    }
}
pub async fn documents(
    State(state): State<AppState>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
    h: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;u.farm(farm)?;
 let page=query.get("page").and_then(|p|p.parse::<i64>().ok()).unwrap_or(1).clamp(1,1000000);let limit=query.get("limit").and_then(|p|p.parse::<i64>().ok()).unwrap_or(200).clamp(1,200);let status=query.get("status").cloned().unwrap_or_default();if !["","Draft","Submitted","Approved","Rejected","Posted","Cancelled"].contains(&status.as_str()){return Err(invalid("Invalid document status."))}
 let mut kinds=vec![];for kind in crate::workflow::CONTROLLED_KINDS.iter().copied().chain(std::iter::once("inventory")){let r=policy::resource(kind).unwrap();if !policy::can(c,&u,farm,&format!("{r}.read"))?{continue}if policy::can(c,&u,farm,"finance.read")?||["create","approve","post","reverse"].iter().any(|a|policy::can(c,&u,farm,&format!("{r}.{a}")).unwrap_or(false)){kinds.push(kind)}}
 let allowed=serde_json::to_string(&kinds).map_err(internal)?;let ids:Vec<String>={let mut stmt=c.prepare("SELECT d.id FROM approval_documents d LEFT JOIN approval_documents original ON original.id=json_extract(d.payload,'$.documentId') AND original.farm_id=d.farm_id WHERE d.farm_id=?1 AND (d.kind IN(SELECT value FROM json_each(?2)) OR (d.kind='reversal' AND original.kind IN(SELECT value FROM json_each(?2)))) AND (?3='' OR d.status=?3) ORDER BY d.created_at DESC,d.id DESC LIMIT ?4 OFFSET ?5").map_err(internal)?;let rows=stmt.query_map(params![farm,allowed,status,limit,(page-1)*limit],|r|r.get(0)).map_err(internal)?;rows.collect::<Result<_,_>>().map_err(internal)?};let mut docs=vec![];for id in ids{let mut d=crate::workflow::get(c,farm,&id)?;if d["kind"]=="reversal"{let original=crate::workflow::get(c,farm,d["payload"]["documentId"].as_str().unwrap_or(""))?;d["sourceKind"]=original["kind"].clone();}docs.push(d)}Ok(Json(json!(docs)))
 }).await
}

pub async fn create_document(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        let doc = crate::workflow::create(&tx, &u, farm, &v)?;
        tx.commit().map_err(internal)?;
        Ok(Json(doc))
    })
    .await
}
pub async fn document_action(
    State(state): State<AppState>,
    Path((id, action)): Path<(String, String)>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        let doc = crate::workflow::change(&tx, &u, farm, &id, &action, &v)?;
        tx.commit().map_err(internal)?;
        Ok(Json(doc))
    })
    .await
}
pub async fn periods(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;policy::require(c,&u,farm,"periods.read")?;let mut stmt=c.prepare("SELECT month,closed,actor,reason,changed_at,version FROM fiscal_periods WHERE farm_id=?1 ORDER BY month DESC").map_err(internal)?;let rows=stmt.query_map([farm],|r|Ok(json!({"month":r.get::<_,String>(0)?,"closed":r.get::<_,bool>(1)?,"actor":r.get::<_,String>(2)?,"reason":r.get::<_,String>(3)?,"changedAt":r.get::<_,String>(4)?,"version":r.get::<_,i64>(5)?}))).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;Ok(Json(json!(rows)))}).await
}
pub async fn set_period(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;let closed=v["closed"].as_bool().ok_or_else(||invalid("Choose close or reopen."))?;policy::require(c,&u,farm,if closed{"periods.close"}else{"periods.reopen"})?;let month=domain::s(&v,"month").map_err(invalid)?;let parsed=chrono::NaiveDate::parse_from_str(&format!("{month}-01"),"%Y-%m-%d").map_err(|_|invalid("Use YYYY-MM for the period."))?;if parsed.format("%Y-%m").to_string()!=month{return Err(invalid("Invalid month."))}if closed&&month>=chrono::Utc::now().format("%Y-%m").to_string(){return Err(invalid("Only completed calendar months can be closed."))}let reason=domain::s(&v,"reason").map_err(invalid)?;let expected=v["expectedVersion"].as_i64().ok_or_else(||invalid("Expected version is required."))?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let version:i64=tx.query_row("SELECT version FROM fiscal_periods WHERE farm_id=?1 AND month=?2",params![farm,month],|r|r.get(0)).optional().map_err(internal)?.unwrap_or(0);if version!=expected{return Err(ApiError(StatusCode::CONFLICT,"Period status changed. Refresh before continuing.".into()))}if closed{let pending:i64=tx.query_row("SELECT COUNT(*) FROM approval_documents WHERE farm_id=?1 AND status IN('Draft','Submitted','Approved') AND substr(COALESCE(json_extract(payload,'$.date'),created_at),1,7)=?2",params![farm,month],|r|r.get(0)).map_err(internal)?;if pending>0{return Err(ApiError(StatusCode::CONFLICT,"Resolve pending documents before closing this period.".into()))}}tx.execute("INSERT INTO fiscal_periods(farm_id,month,closed,actor,reason,changed_at,version)VALUES(?1,?2,?3,?4,?5,?6,1)ON CONFLICT(farm_id,month)DO UPDATE SET closed=excluded.closed,actor=excluded.actor,reason=excluded.reason,changed_at=excluded.changed_at,version=version+1",params![farm,month,closed,u.name,reason,domain::now()]).map_err(internal)?;event(&tx,&u,Some(farm),if closed{"period.closed"}else{"period.reopened"},&month,json!({"reason":reason}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"ok":true,"version":version+1})))}).await
}
pub async fn sessions(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;let mut stmt=c.prepare("SELECT s.token_hash,s.user_id,u.name,s.expires,sc.device FROM sessions s JOIN users u ON u.id=s.user_id LEFT JOIN session_clients sc ON sc.session=s.token_hash WHERE s.expires>?1 AND (?2='admin' OR s.user_id=?3) ORDER BY s.expires DESC LIMIT 200").map_err(internal)?;let current=auth::digest(&auth::token(&h));let rows=stmt.query_map(params![auth::epoch(),u.role,u.id],|r|{let id:String=r.get(0)?;Ok(json!({"id":id,"userId":r.get::<_,i64>(1)?,"username":r.get::<_,String>(2)?,"expires":r.get::<_,i64>(3)?,"device":r.get::<_,Option<String>>(4)?,"current":id==current}))}).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;Ok(Json(json!(rows)))}).await
}
pub async fn revoke_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
    h: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let uid: Option<i64> = tx
            .query_row(
                "SELECT user_id FROM sessions WHERE token_hash=?1",
                [&id],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal)?;
        if let Some(owner) = uid {
            if owner != u.id && u.role != "admin" {
                return Err(ApiError(
                    StatusCode::FORBIDDEN,
                    "You can revoke only your own sessions.".into(),
                ));
            }
            tx.execute("DELETE FROM sessions WHERE token_hash=?1", [&id])
                .map_err(internal)?;
            event(
                &tx,
                &u,
                None,
                "session.revoked",
                &owner.to_string(),
                json!({}),
            )?;
        }
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"ok":true})))
    })
    .await
}
pub fn sqlite_backup(c: &Connection) -> ApiResult<Vec<u8>> {
    let path = std::env::temp_dir().join(format!("fisheries-backup-{}.db", domain::id()));
    let result = (|| {
        c.backup("main", &path, rusqlite::backup::NO_PROGRESS)
            .map_err(internal)?;
        let check = Connection::open(&path).map_err(internal)?;
        let integrity: String = check
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(internal)?;
        if integrity != "ok" {
            return Err(internal("Backup integrity check failed"));
        }
        drop(check);
        std::fs::read(&path).map_err(internal)
    })();
    let _ = std::fs::remove_file(&path);
    result
}
pub async fn system_backup(
    State(state): State<AppState>,
    h: HeaderMap,
) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    local_request(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        u.admin()?;
        event(c, &u, None, "backup.exported", "system", json!({}))?;
        let bytes = sqlite_backup(c)?;
        Ok((
            [
                (axum::http::header::CONTENT_TYPE, "application/vnd.sqlite3"),
                (
                    axum::http::header::CONTENT_DISPOSITION,
                    "attachment; filename=fisheries360-system.db",
                ),
            ],
            bytes,
        )
            .into_response())
    })
    .await
}
pub async fn register_page(
    State(state): State<AppState>,
    Path(kind): Path<String>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
    h: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        policy::record(c, &u, farm, &kind, "read")?;
        let page = query
            .get("page")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(1)
            .clamp(1, 1000000);
        let limit = query
            .get("limit")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(20)
            .clamp(1, 100);
        let q = query.get("q").cloned().unwrap_or_default();
        if q.len() > 120 {
            return Err(invalid("Search is too long."));
        }
        let from = query.get("from").cloned().unwrap_or_default();
        let to = query.get("to").cloned().unwrap_or_default();
        let mut d = domain::normalize(json!({}));
        let (values, total) =
            crate::storage::page(c, farm, &kind, &q, &from, &to, limit, (page - 1) * limit)?;
        d[&kind] = json!(values);
        let filtered = policy::filter(c, &u, farm, d)?;
        Ok(Json(
            json!({"rows":filtered[&kind],"total":total,"page":page,"limit":limit}),
        ))
    })
    .await
}
pub fn request_replay(
    c: &Connection,
    u: &auth::User,
    farm: i64,
    kind: &str,
    h: &HeaderMap,
    payload: &Value,
) -> ApiResult<bool> {
    let Some(key) = h.get("idempotency-key").and_then(|v| v.to_str().ok()) else {
        return Ok(false);
    };
    if key.is_empty() || key.len() > 128 {
        return Err(invalid("Idempotency keys must contain 1–128 characters."));
    }
    let old:Option<String>=c.query_row("SELECT request_hash FROM api_requests WHERE farm_id=?1 AND user_id=?2 AND kind=?3 AND request_key=?4",params![farm,u.id,kind,key],|r|r.get(0)).optional().map_err(internal)?;
    if let Some(old) = old {
        if old != auth::digest(&payload.to_string()) {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "This idempotency key was used for a different request.".into(),
            ));
        }
        Ok(true)
    } else {
        Ok(false)
    }
}
pub fn remember_request(
    c: &Connection,
    u: &auth::User,
    farm: i64,
    kind: &str,
    h: &HeaderMap,
    payload: &Value,
) -> ApiResult<()> {
    if let Some(key) = h.get("idempotency-key").and_then(|v| v.to_str().ok()) {
        c.execute("INSERT INTO api_requests(farm_id,user_id,kind,request_key,request_hash)VALUES(?1,?2,?3,?4,?5)",params![farm,u.id,kind,key,auth::digest(&payload.to_string())]).map_err(internal)?;
    }
    Ok(())
}
pub async fn export_rows(
    State(state): State<AppState>,
    Path(kind): Path<String>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
    h: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        policy::record(c, &u, farm, &kind, "read")?;
        policy::record(c, &u, farm, &kind, "export")?;
        let q = query.get("q").cloned().unwrap_or_default();
        if q.len() > 120 {
            return Err(invalid("Search is too long."));
        }
        let from = query.get("from").cloned().unwrap_or_default();
        let to = query.get("to").cloned().unwrap_or_default();
        let tx = c.unchecked_transaction().map_err(internal)?;
        let mut offset = 0;
        let mut all = vec![];
        loop {
            let (rows, total) =
                crate::storage::page(&tx, farm, &kind, &q, &from, &to, 100, offset)?;
            all.extend(rows);
            offset += 100;
            if offset >= total {
                break;
            }
            if all.len() > 100000 {
                return Err(invalid("Export is too large. Narrow the date range."));
            }
        }
        let mut d = domain::normalize(json!({}));
        d[&kind] = json!(all);
        let filtered = policy::filter(&tx, &u, farm, d)?;
        tx.commit().map_err(internal)?;
        event(
            c,
            &u,
            Some(farm),
            "register.exported",
            &kind,
            json!({"count":filtered[&kind].as_array().unwrap().len()}),
        )?;
        Ok(Json(json!({"rows":filtered[&kind]})))
    })
    .await
}
