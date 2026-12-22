mod sso;
mod employee_workspace;
mod auth;
mod account;
mod demo;
mod domain;
mod enterprise;
mod mfa;
mod iot;
mod onboarding;
mod policy;
mod reporting;
mod payroll_api;
mod storage;
mod website;
mod weather;
mod workflow;
use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc, time::Duration};
#[derive(Clone)]
struct AppState {
    db: Arc<PathBuf>,
    vault_key: Arc<[u8; 32]>,
    require_mfa: bool,
}
#[derive(Debug)]
struct ApiError(StatusCode, String);
type ApiResult<T> = Result<T, ApiError>;
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}
fn invalid(message: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, message.into())
}
fn internal(error: impl std::fmt::Display) -> ApiError {
    eprintln!("Storage error: {error}");
    ApiError(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Could not access ERP records.".into(),
    )
}
fn connection(path: &std::path::Path) -> ApiResult<Connection> {
    let c = Connection::open(path).map_err(internal)?;
    c.busy_timeout(Duration::from_secs(5)).map_err(internal)?;
    c.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(internal)?;
    Ok(c)
}
fn initialize(path: &std::path::Path) -> ApiResult<()> {
    let mut conn = connection(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS farms(id INTEGER PRIMARY KEY,name TEXT NOT NULL COLLATE NOCASE UNIQUE,location TEXT NOT NULL); CREATE TABLE IF NOT EXISTS farm_records(farm_id INTEGER PRIMARY KEY REFERENCES farms(id),document TEXT NOT NULL);").map_err(internal)?;
    auth::schema(&conn)?;
    mfa::schema(&conn)?;
    iot::schema(&conn)?;
    weather::schema(&conn)?;
    enterprise::schema(&conn)?;
    account::schema(&conn)?;
    employee_workspace::schema(&conn)?;
    sso::schema(&conn)?;
    storage::schema(&conn)?;
    demo::schema(&conn)?;
    onboarding::schema(&conn)?;
    workflow::schema(&conn)?;
    reporting::schema(&conn)?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS device_keys(token_hash TEXT PRIMARY KEY,farm_id INTEGER NOT NULL REFERENCES farms(id),device_id TEXT NOT NULL);").map_err(internal)?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(internal)?;
    tx.execute("INSERT OR IGNORE INTO farms(id,name,location) VALUES(1,'Demo Farm','Configure your farm location')",[]).map_err(internal)?;
    let legacy: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='workspace')",
            [],
            |r| r.get(0),
        )
        .map_err(internal)?;
    let raw = if legacy {
        tx.query_row("SELECT document FROM workspace WHERE id=1", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .map_err(internal)?
        .unwrap_or_else(|| include_str!("../seed.json").into())
    } else {
        include_str!("../seed.json").into()
    };
    let seed: Value = serde_json::from_str(&raw).map_err(internal)?;
    tx.execute(
        "INSERT OR IGNORE INTO farm_records(farm_id,document) VALUES(1,?1)",
        [domain::normalize(seed).to_string()],
    )
    .map_err(internal)?;
    let docs: Vec<(i64, String)> = {
        let mut stmt = tx
            .prepare("SELECT farm_id,document FROM farm_records")
            .map_err(internal)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(internal)?;
        rows.collect::<Result<_, _>>().map_err(internal)?
    };
    for (farm, raw) in docs {
        if storage::exists(&tx, farm)? {
            continue;
        }
        let d: Value = serde_json::from_str(&raw).map_err(internal)?;
        storage::save(&tx, farm, &domain::normalize(d.clone()))?;
        tx.execute(
            "UPDATE farm_records SET document=?1 WHERE farm_id=?2",
            params![domain::normalize(d).to_string(), farm],
        )
        .map_err(internal)?;
    }
    let farms: Vec<i64> = {
        let mut stmt = tx.prepare("SELECT id FROM farms").map_err(internal)?;
        let rows = stmt.query_map([], |r| r.get(0)).map_err(internal)?;
        rows.collect::<Result<_, _>>().map_err(internal)?
    };
    for farm in farms {
        let mut d = storage::load(&tx, farm)?;
        let before = d["accounts"].clone();
        domain::ensure_masters(&mut d);
        if before != d["accounts"] {
            storage::save(&tx, farm, &d)?;
        }
    }
    tx.commit().map_err(internal)?;
    Ok(())
}
async fn database<T, F>(state: AppState, operation: F) -> ApiResult<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> ApiResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let mut c = connection(&state.db)?;
        operation(&mut c)
    })
    .await
    .map_err(internal)?
}
fn read(conn: &Connection, farm: i64) -> ApiResult<Value> {
    if conn.is_autocommit() {
        let tx = conn.unchecked_transaction().map_err(internal)?;
        let result = storage::load(&tx, farm)?;
        tx.commit().map_err(internal)?;
        Ok(result)
    } else {
        storage::load(conn, farm)
    }
}

fn local_request(h: &HeaderMap) -> ApiResult<()> {
    let host = h
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if host != "127.0.0.1:3600" && host != "localhost:3600" {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "Invalid local host.".into(),
        ));
    }
    if let Some(o) = h.get(header::ORIGIN) {
        if o.to_str().ok() != Some(format!("http://{host}").as_str()) {
            return Err(ApiError(
                StatusCode::FORBIDDEN,
                "Cross-origin request rejected.".into(),
            ));
        }
    }
    Ok(())
}
fn farm_id(h: &HeaderMap) -> ApiResult<i64> {
    h.get("x-farm-id")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.parse::<i64>().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid("Select a farm first."))
}
async fn session(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let count: i64 = c
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .map_err(internal)?;
        if count == 0 {
            return Ok(Json(json!({"setupRequired":true})));
        }
        Ok(Json(
            json!({"user":auth::user(c,&h)?.public(),"setupRequired":false}),
        ))
    })
    .await
}
async fn setup(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Response> {
    local_request(&h)?;
    let (user, cookie) = auth::login(state.clone(), v, true).await?;
    audit_login(state, &user, "setup.completed", &cookie, &h).await?;
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({"user":user}))).into_response())
}
async fn login(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Response> {
    local_request(&h)?;
    let (user, cookie) = auth::login(state.clone(), v, false).await?;
    audit_login(state, &user, "login.succeeded", &cookie, &h).await?;
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({"user":user}))).into_response())
}
async fn logout(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Response> {
    local_request(&h)?;
    database(state, move |c| {
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let user = auth::user(&tx, &h).ok();
        tx.execute(
            "DELETE FROM sessions WHERE token_hash=?1",
            [auth::digest(&auth::token(&h))],
        )
        .map_err(internal)?;
        if let Some(u) = user {
            enterprise::event(
                &tx,
                &u,
                None,
                "logout.completed",
                &u.id.to_string(),
                json!({}),
            )?;
        }
        tx.commit().map_err(internal)?;
        Ok(())
    })
    .await?;
    Ok((
        [(
            header::SET_COOKIE,
            "f360_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        )],
        Json(json!({"ok":true})),
    )
        .into_response())
}

async fn farms(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;let mut stmt=c.prepare("SELECT id,name,location,EXISTS(SELECT 1 FROM demo_seed_farms s WHERE s.farm_id=farms.id) FROM farms ORDER BY id").map_err(internal)?;let list=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"location":r.get::<_,String>(2)?,"demo":r.get::<_,bool>(3)?}))).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;Ok(Json(json!(list.into_iter().filter(|f|u.farm(f["id"].as_i64().unwrap()).is_ok()).collect::<Vec<_>>())))}).await
}
async fn create_farm(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;u.admin()?;let name=domain::s(&v,"name").map_err(invalid)?;let location=domain::s(&v,"location").map_err(invalid)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM farms WHERE name=?1)",[&name],|r|r.get(0)).map_err(internal)?;if exists{return Err(invalid("Farm name already exists."))}tx.execute("INSERT INTO farms(name,location) VALUES(?1,?2)",params![name,location]).map_err(internal)?;let id=tx.last_insert_rowid();let mut doc=domain::normalize(json!({}));domain::ensure_masters(&mut doc);doc["audit"].as_array_mut().unwrap().push(json!({"id":domain::id(),"at":domain::now(),"actor":u.name,"action":"Created farm","register":"farms","recordId":id}));tx.execute("INSERT INTO farm_records(farm_id,document) VALUES(?1,?2)",params![id,doc.to_string()]).map_err(internal)?;storage::save(&tx,id,&doc)?;enterprise::event(&tx,&u,Some(id),"farm.created",&id.to_string(),json!({}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"id":id,"name":name,"location":location})))}).await
}
async fn users(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{auth::user(c,&h)?.admin()?;let mut stmt=c.prepare("SELECT id,name,role,farms,disabled FROM users ORDER BY id").map_err(internal)?;let list=stmt.query_map([],|r|{let f:String=r.get(3)?;Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"role":r.get::<_,String>(2)?,"disabled":r.get::<_,bool>(4)?,"farms":serde_json::from_str::<Value>(&f).unwrap_or(json!([]))}))}).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;Ok(Json(json!(list)))}).await
}
async fn create_user(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let actor = auth::user(&tx, &h)?;
        actor.admin()?;
        let created = auth::create(&tx, &v, false)?;
        enterprise::event(
            &tx,
            &actor,
            None,
            "user.created",
            &created.id.to_string(),
            json!({"role":created.role,"farms":created.farms}),
        )?;
        tx.commit().map_err(internal)?;
        Ok(Json(created.public()))
    })
    .await
}
async fn get_state(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        u.farm(farm)?;
        let mut doc=policy::filter(c, &u, farm, read(c, farm)?)?;
        doc["iot"]=iot::snapshot(c,farm,&doc)?;
        Ok(Json(doc))
    })
    .await
}
async fn add_record(
    State(state): State<AppState>,
    Path(kind): Path<String>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        u.farm(farm)?;
        policy::record(c, &u, farm, &kind, "create")?;
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        policy::record(&tx, &u, farm, &kind, "create")?;
        if let Some(actor) = h.get("x-record-actor") {
            if actor.to_str().ok().and_then(|s| s.parse::<i64>().ok()) != Some(u.id) {
                return Err(ApiError(StatusCode::FORBIDDEN, "Sign in as the original recorder.".into()));
            }
        }
        if enterprise::request_replay(&tx, &u, farm, &kind, &h, &v)? {
            return Ok(Json(policy::filter(&tx, &u, farm, read(&tx, farm)?)?));
        }
        let mut doc = read(&tx, farm)?;
        if workflow::controlled(&kind, &v) {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "This transaction requires an independently approved document.".into(),
            ));
        }
        if ["feed", "treatments"].contains(&kind.as_str()) {
            workflow::open_period(&tx, farm, &workflow::posting_date(&kind, &v)?)?;
        }
        let mut payload = v.clone();
        if kind == "catchControls" && v["status"] == "Released" {
            policy::require(&tx, &u, farm, "sales.approve")?;
        }
        if kind=="healthEvents" {
            let permission=if v["action"]=="Clear" {"production.approve"} else {"production.create"};
            policy::require(&tx,&u,farm,permission)?;
        }
        if kind=="serviceEvents" && v["issueId"].as_str().is_some_and(|s|!s.is_empty()) {
            policy::require(&tx,&u,farm,"inventory.read")?;
        }
        if matches!(kind.as_str(), "fieldRounds" | "roundReviews" | "catchControls" | "healthEvents") {
            payload.as_object_mut().ok_or_else(|| invalid("Expected a record."))?
                .insert("actorId".into(), json!(u.id));
        }
        let created = domain::apply(&mut doc, &kind, &payload, &u.name).map_err(invalid)?;
        storage::save(&tx, farm, &doc)?;
        enterprise::event(
            &tx,
            &u,
            Some(farm),
            "record.created",
            created["id"].as_str().unwrap(),
            json!({"register":kind,"recordHash":auth::digest(&created.to_string())}),
        )?;
        enterprise::remember_request(&tx, &u, farm, &kind, &h, &v)?;
        tx.commit().map_err(internal)?;
        Ok(Json(policy::filter(c, &u, farm, read(c, farm)?)?))
    })
    .await
}
async fn update_record(
    State(state): State<AppState>,
    Path((kind, id)): Path<(String, String)>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        u.farm(farm)?;
        policy::record(c, &u, farm, &kind, "update")?;
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        policy::record(&tx, &u, farm, &kind, "update")?;
        let mut doc = read(&tx, farm)?;
        let record = domain::find(&doc, &kind, &id).map_err(invalid)?;
        if v["expectedVersion"].as_i64() != record["version"].as_i64() {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "This record changed. Refresh before saving.".into(),
            ));
        }
        if ["tasks", "maintenance"].contains(&kind.as_str()) {
            domain::set_status(&mut doc, &kind, &id, &v, &u.name).map_err(invalid)?;
        } else {
            domain::update_master(&mut doc, &kind, &id, &v, &u.name).map_err(invalid)?;
        }
        storage::save(&tx, farm, &doc)?;
        enterprise::event(
            &tx,
            &u,
            Some(farm),
            "record.updated",
            &id,
            json!({"register":kind,"previousVersion":record["version"]}),
        )?;
        tx.commit().map_err(internal)?;
        Ok(Json(policy::filter(c, &u, farm, read(c, farm)?)?))
    })
    .await
}
async fn backup(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Response> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        u.farm(farm)?;
        policy::require(c, &u, farm, "backups.export")?;
        for resource in policy::RESOURCES {
            policy::require(c, &u, farm, &format!("{resource}.read"))?;
        }
        let doc = read(c, farm)?;
        Ok((
            [(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=fisheries360-farm-{farm}.json"),
            )],
            Json(json!({"farmId":farm,"exportedAt":domain::now(),"currency":"INR","document":doc})),
        )
            .into_response())
    })
    .await
}
// Standalone launches must not depend on Cargo's RUST_MIN_STACK environment.
const WORKER_STACK: usize = 16 * 1024 * 1024;
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    std::thread::Builder::new().name("fisheries-startup".into()).stack_size(WORKER_STACK).spawn(|| {
        tokio::runtime::Builder::new_multi_thread().enable_all().thread_stack_size(WORKER_STACK).build()?.block_on(run())
    })?.join().map_err(|_| std::io::Error::other("Fisheries startup worker failed."))?
}
async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let db = PathBuf::from(
        std::env::var("FISHERIES_DB").unwrap_or_else(|_| "data/fisheries360.db".into()),
    );
    if let Some(parent) = db.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?
    }
    initialize(&db).map_err(|e| std::io::Error::other(e.1))?;
    if std::env::args().nth(1).as_deref() == Some("--seed-demo-viewer") {
        use std::io::IsTerminal;
        if std::io::stdin().is_terminal() {
            return Err("Supply a unique demo password through protected standard input.".into());
        }
        let mut password = String::new();
        std::io::stdin().read_line(&mut password)?;
        let mut c = connection(&db).map_err(|e| std::io::Error::other(e.1))?;
        demo::seed_viewer(&mut c, password.trim_end_matches(['\r','\n']))
            .map_err(|e| std::io::Error::other(e.1))?;
        println!("Created demo.viewer for the Lakeview demo only.");
        return Ok(());
    }
    if std::env::args().any(|a| a == "--seed-demo") {
        let mut c = connection(&db).map_err(|e| std::io::Error::other(e.1))?;
        let backup = db.with_file_name(format!(
            "before-demo-{}.sqlite",
            chrono::Utc::now().format("%Y%m%d-%H%M%S")
        ));
        std::fs::write(
            &backup,
            enterprise::sqlite_backup(&c).map_err(|e| std::io::Error::other(e.1))?,
        )?;
        let report = demo::seed(&mut c, chrono::Utc::now().date_naive())
            .map_err(|e| std::io::Error::other(e.1))?;
        println!("Backup: {}", backup.display());
        println!("{report}");
        return Ok(());
    }
    let key_path = std::env::var_os("FISHERIES_KEY_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/mfa-master.key"));
    let vault_key =
        Arc::new(mfa::load_key(&key_path, &db).map_err(|e| std::io::Error::other(e.1))?);
    let state = AppState {
        db: Arc::new(db),
        vault_key,
        require_mfa: std::env::var("FISHERIES_REQUIRE_MFA").as_deref() != Ok("0"),
    };
    let app = application(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3600").await?;
    println!("Fisheries 360 ERP: http://127.0.0.1:3600 · multi-farm · INR");
    reporting::start(state);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_only() {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, "127.0.0.1:3600".parse().unwrap());
        assert!(local_request(&h).is_ok());
        h.insert(header::ORIGIN, "https://example.com".parse().unwrap());
        assert!(local_request(&h).is_err());
    }
}
#[cfg(test)]
#[path = "server_tests.rs"]
mod server_tests;
async fn edit_user(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state, move |c| {
        let u = auth::user(c, &h)?;
        let updated = auth::update(c, &u, id, &v)?;
        enterprise::event(
            c,
            &u,
            None,
            if v["resetPassword"].is_string() { "password.reset" } else { "user.updated" },
            &id.to_string(),
            json!({"role":v["role"],"disabled":v["disabled"]}),
        )?;
        Ok(Json(updated.public()))
    })
    .await
}
async fn edit_farm(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;u.admin()?;let name=domain::s(&v,"name").map_err(invalid)?;let location=domain::s(&v,"location").map_err(invalid)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let duplicate:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM farms WHERE name=?1 AND id<>?2)",params![name,id],|r|r.get(0)).map_err(internal)?;if duplicate{return Err(invalid("Farm name already exists."))}let mut doc=read(&tx,id)?;doc["audit"].as_array_mut().unwrap().push(json!({"id":domain::id(),"at":domain::now(),"actor":u.name,"action":"Updated farm","register":"farms","recordId":id}));tx.execute("UPDATE farms SET name=?1,location=?2 WHERE id=?3",params![name,location,id]).map_err(internal)?;storage::save(&tx,id,&doc)?;enterprise::event(&tx,&u,Some(id),"farm.updated",&id.to_string(),json!({}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"id":id,"name":name,"location":location})))}).await
}
async fn portfolio(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;let entries:Vec<(i64,String,String)>={let mut stmt=c.prepare("SELECT id,name,location,EXISTS(SELECT 1 FROM demo_seed_farms s WHERE s.farm_id=farms.id) FROM farms ORDER BY id").map_err(internal)?;let rows=stmt.query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(internal)?;rows.collect::<Result<_,_>>().map_err(internal)?};let mut result=vec![];for(id,name,location)in entries{if u.farm(id).is_err(){continue}let d=policy::filter(c,&u,id,read(c,id)?)?;let finance=policy::can(c,&u,id,"finance.read")?;let revenue=domain::rows(&d,"journal").iter().filter(|r|domain::rows(&d,"accounts").iter().any(|a|a["name"]==r["account"]&&a["class"]=="Income")).map(|r|r["creditPaise"].as_i64().unwrap_or(0)-r["debitPaise"].as_i64().unwrap_or(0)).sum::<i64>();let costs=domain::rows(&d,"journal").iter().filter(|r|domain::rows(&d,"accounts").iter().any(|a|a["name"]==r["account"]&&a["class"]=="Expense")).map(|r|r["debitPaise"].as_i64().unwrap_or(0)-r["creditPaise"].as_i64().unwrap_or(0)).sum::<i64>();let cash=domain::rows(&d,"journal").iter().filter(|r|r["account"]=="Cash / bank"||r["account"].as_str().unwrap_or("").starts_with("Bank / ")).map(|r|r["debitPaise"].as_i64().unwrap_or(0)-r["creditPaise"].as_i64().unwrap_or(0)).sum::<i64>();let outstanding=|register:&str,_payments:&str,_key:&str|domain::rows(&d,register).iter().filter(|r|r["reversed"]!=true).map(|r|domain::document_balance(&d,register,r["id"].as_str().unwrap()).unwrap_or(0)).sum::<i64>();let live=domain::rows(&d,"batches").iter().map(|b|domain::live_count(&d,b["id"].as_str().unwrap())).sum::<f64>();result.push(json!({"id":id,"name":name,"location":location,"pondCount":domain::rows(&d,"ponds").len(),"liveStock":live,"revenuePaise":if finance{Some(revenue)}else{None},"expensesPaise":if finance{Some(costs)}else{None},"netPaise":if finance{Some(revenue-costs)}else{None},"cashPaise":if finance{Some(cash)}else{None},"payablePaise":if finance{Some(outstanding("purchases","payments","purchaseId"))}else{None},"receivablePaise":if finance{Some(outstanding("sales","receipts","saleId"))}else{None}}));}Ok(Json(json!(result)))}).await
}
async fn issue_device_key(
    State(state): State<AppState>,
    Path(device): Path<String>,
    h: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state,move|c|{let u=auth::user(c,&h)?;u.farm(farm)?;policy::require(c,&u,farm,"devices.update")?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let mut doc=read(&tx,farm)?;domain::find(&doc,"devices",&device).map_err(invalid)?;let secret=domain::id();tx.execute("DELETE FROM device_keys WHERE farm_id=?1 AND device_id=?2",params![farm,device]).map_err(internal)?;tx.execute("INSERT INTO device_keys(token_hash,farm_id,device_id) VALUES(?1,?2,?3)",params![auth::digest(&secret),farm,device]).map_err(internal)?;doc["audit"].as_array_mut().unwrap().push(json!({"id":domain::id(),"at":domain::now(),"actor":u.name,"action":"Rotated gateway token","register":"devices","recordId":device}));storage::save(&tx,farm,&doc)?;enterprise::event(&tx,&u,Some(farm),"device.token_rotated",&device,json!({}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"token":secret,"deviceId":device,"farmId":farm,"endpoint":"http://127.0.0.1:3600/api/telemetry"})))}).await
}
async fn telemetry(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(mut v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    if !v.is_object() {
        return Err(invalid("A JSON object is required."));
    }
    let secret = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|s| !s.is_empty())
        .ok_or(ApiError(
            StatusCode::UNAUTHORIZED,
            "A gateway token is required.".into(),
        ))?
        .to_owned();
    database(state, move |c| {
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let key: Option<(i64, String)> = tx
            .query_row(
                "SELECT farm_id,device_id FROM device_keys WHERE token_hash=?1",
                [auth::digest(&secret)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(internal)?;
        let (farm, device) = key.ok_or(ApiError(
            StatusCode::UNAUTHORIZED,
            "Invalid gateway token.".into(),
        ))?;
        let mut doc = read(&tx, farm)?;
        let dev = domain::find(&doc, "devices", &device).map_err(invalid)?;
        let measured = chrono::DateTime::parse_from_rfc3339(v["measuredAt"].as_str().unwrap_or(""))
            .map_err(|_| invalid("measuredAt must be an RFC3339 timestamp."))?;
        let now = chrono::Utc::now();
        let measured = measured.with_timezone(&chrono::Utc);
        if measured > now + chrono::Duration::minutes(5)
            || measured < now - chrono::Duration::days(7)
        {
            return Err(invalid(
                "Gateway readings must be within the past 7 days and no more than 5 minutes ahead.",
            ));
        }
        v["pondId"] = dev["pondId"].clone();
        v["date"] = json!(measured.format("%Y-%m-%d").to_string());
        if !v["simulated"].is_null()&&!v["simulated"].is_boolean() {return Err(invalid("simulated must be boolean."));}
        let simulated=v["simulated"]==true;
        let actor = format!("Device: {}", dev["name"].as_str().unwrap_or("gateway"));
        let kind = v["kind"].as_str().unwrap_or("readings").to_string();
        if !["readings", "fishObservations", "weatherReadings"].contains(&kind.as_str()) {
            return Err(invalid(
                "Gateway kind must be readings, fishObservations or weatherReadings.",
            ));
        }
        if kind == "fishObservations" {
            v["method"] = json!(match dev["protocol"].as_str() {
                Some("Camera gateway") => "Camera estimate",
                Some("Sonar gateway") => "Sonar estimate",
                _ =>
                    return Err(invalid(
                        "Fish detections require a Camera gateway or Sonar gateway device."
                    )),
            });
        }
        let event_id = v["eventId"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if event_id.as_ref().is_some_and(|s| s.len() > 120) {
            return Err(invalid("eventId must contain at most 120 bytes."));
        }
        let ingestion_hash = auth::digest(&v.to_string());

        if let Some(event) = &event_id {
            if let Some(old) = domain::rows(&doc, &kind)
                .iter()
                .find(|r| r["deviceId"] == device && r["eventId"] == *event)
            {
                if old["ingestionHash"] != ingestion_hash {
                    return Err(ApiError(
                        StatusCode::CONFLICT,
                        "Gateway eventId was already used with different data.".into(),
                    ));
                }
                let reading_id=old["id"].clone();
                iot::seen(&tx,farm,&device,simulated)?;tx.commit().map_err(internal)?;
                return Ok(Json(json!({"accepted":true,"readingId":reading_id,"replayed":true})));
            }
        }
        let mappings=if kind=="readings" {iot::map_values(&doc,&device,&mut v).map_err(invalid)?} else {vec![]};
        let mut record = domain::apply(&mut doc, &kind, &v, &actor).map_err(invalid)?;
        if let Some(event) = event_id {
            record["eventId"] = json!(event);
            record["ingestionHash"] = json!(ingestion_hash);
        }

        record["source"] = json!(if simulated {"Gateway simulation"} else {"Device gateway"});
        record["demo"]=json!(simulated);
        record["mappingIds"]=json!(mappings);
        record["deviceId"] = json!(device);
        record["measuredAt"] = json!(measured.to_rfc3339());
        let exists = doc[&kind].as_array_mut().unwrap().last_mut().unwrap();
        *exists = record.clone();
        storage::save(&tx, farm, &doc)?;
        iot::seen(&tx,farm,&device,simulated)?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"accepted":true,"readingId":record["id"]})))
    })
    .await
}

fn application(state: AppState) -> Router {
    Router::new()
        .route("/site", get(|| async { axum::response::Redirect::permanent("/site/") }))
        .route("/site/", get(|| async { Html(include_str!("../website/index.html")) }))
        .route("/site/{name}", get(website::asset))
        .route("/template-assets/{name}",get(template_asset))
        .route("/help.js",get(||async { ([(header::CONTENT_TYPE,"text/javascript; charset=utf-8")],include_str!("../help.js")) }))
        .route("/management.js",get(||async { ([(header::CONTENT_TYPE,"text/javascript; charset=utf-8")],include_str!("../management.js")) }))
        .route(
            "/onboarding.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../onboarding.js"),
                )
            }),
        )
        .route(
            "/api/onboarding",
            get(onboarding::status).post(onboarding::progress),
        )
        .route("/api/onboarding/cycle", post(onboarding::cycle))
        .route("/api/harvest-outlook", get(onboarding::outlook))
        .route(
            "/monitoring.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../monitoring.js"),
                )
            }),
        )
        .route("/api/weather", get(weather::forecast).post(weather::nearby))
        .route("/api/mfa", get(mfa::status))
        .route("/api/mfa/{action}", post(mfa::action))
        .route(
            "/finance.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../finance.js"),
                )
            }),
        )
        .route(
            "/commerce.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../commerce.js"),
                )
            }),
        )
        .route("/api/exports/{kind}", get(enterprise::export_rows))
        .route(
            "/enterprise.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../enterprise.js"),
                )
            }),
        )
        .route("/api/system-backup", get(enterprise::system_backup))
        .route("/api/sessions", get(enterprise::sessions))
        .route(
            "/api/sessions/{id}/revoke",
            post(enterprise::revoke_session),
        )
        .route("/api/registers/{kind}", get(enterprise::register_page))
        .route(
            "/api/documents",
            get(enterprise::documents).post(enterprise::create_document),
        )
        .route(
            "/api/documents/{id}/{action}",
            post(enterprise::document_action),
        )
        .route(
            "/api/periods",
            get(enterprise::periods).post(enterprise::set_period),
        )
        .route("/qr.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript")], include_bytes!("../qr.js").as_slice()) }))
        .route("/farm.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript")], include_bytes!("../farm.js").as_slice()) }))
        .route("/insights.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript")], include_bytes!("../insights.js").as_slice()) }))
        .route("/field.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript")], include_bytes!("../field.js").as_slice()) }))
        .route("/field.css", get(|| async { ([(header::CONTENT_TYPE, "text/css")], include_bytes!("../field.css").as_slice()) }))
        .route("/app.webmanifest", get(|| async { ([(header::CONTENT_TYPE, "application/manifest+json")], include_bytes!("../app.webmanifest").as_slice()) }))
        .route("/sw.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript")], include_bytes!("../sw.js").as_slice()) }))
        .route("/icon-192.png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], include_bytes!("../icon-192.png").as_slice()) }))
        .route("/icon-512.png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], include_bytes!("../icon-512.png").as_slice()) }))
        .route("/", get(|| async { Html(include_str!("../index.html")) }))
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../app.js"),
                )
            }),
        )
        .route(
            "/erp.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../erp.js"),
                )
            }),
        )
        .route(
            "/styles.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../styles.css"),
                )
            }),
        )
        .route(
            "/api/roles",
            get(enterprise::roles).post(enterprise::save_role),
        )
        .route(
            "/api/memberships",
            get(enterprise::memberships).post(enterprise::assign_role),
        )
        .route("/api/security-events", get(enterprise::security_events))
        .route("/account.js", get(|| async { ([(header::CONTENT_TYPE,"text/javascript; charset=utf-8")],include_str!("../account.js")) }))
        .route("/api/account", get(account::get_account).post(account::update).layer(DefaultBodyLimit::max(112 * 1024)))
        .route("/api/account/{action}", post(account::security))
        .route("/api/users/invitations", get(account::team).post(account::invite))
        .route("/api/join", post(account::join))
        .route("/api/session", get(session))
        .route("/api/setup", post(setup))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/farms", get(farms).post(create_farm))
        .route("/api/farms/{id}", patch(edit_farm))
        .route("/api/users", get(users).post(create_user))
        .route("/api/users/{id}", patch(edit_user))
        .route("/api/portfolio", get(portfolio))
        .route("/api/management-reports",get(reporting::get).post(reporting::update))
        .route("/api/state", get(get_state))
        .route("/api/backup", get(backup))
        .route("/api/device-keys/{device}", post(issue_device_key))
        .route("/api/telemetry", post(telemetry))
        .route("/api/payroll/preview", post(payroll_api::preview))
        .route("/api/sso/status", get(sso::status))
        .route("/api/sso/start", post(sso::start))
        .route("/api/sso/callback", get(sso::callback))
        .route("/api/sso/link", post(sso::link))
        .route("/api/employee/own", get(employee_workspace::own))
        .route("/api/employee/links", post(employee_workspace::links))
        .route("/api/employee/leave", get(employee_workspace::review_list).post(employee_workspace::request))
        .route("/api/employee/leave/review", post(employee_workspace::review))
        .route("/api/iot/heartbeat", post(iot::heartbeat))
        .route("/api/iot/simulate", post(iot::simulate))
        .route("/api/records/{kind}", post(add_record))
        .route("/api/records/{kind}/{id}", patch(update_record))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            mfa::privileged_gate,
        ))
        .layer(axum::middleware::map_response(security_headers))
        .with_state(state)
}
async fn security_headers(mut response: Response) -> Response {
    let is_scene = response.extensions().get::<website::PondScene>().is_some();
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    if is_scene {
        headers.insert(header::CONTENT_SECURITY_POLICY, website::SCENE_POLICY.parse().unwrap());
    } else {
        headers.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; img-src 'self' data:; script-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'".parse().unwrap());
    }
    response
}
#[cfg(test)]
#[path = "enterprise_tests.rs"]
mod enterprise_tests;

async fn audit_login(state: AppState, value: &Value, action: &'static str, cookie: &str, h: &HeaderMap) -> ApiResult<()> {
    let u = auth::User {
        id: value["id"].as_i64().unwrap(),
        name: value["name"].as_str().unwrap().into(),
        role: value["role"].as_str().unwrap().into(),
        farms: serde_json::from_value(value["farms"].clone()).map_err(internal)?,
    };
    let device = account::device(h);
    let session = auth::digest(cookie.trim_start_matches("f360_session=").split(';').next().unwrap_or(""));
    database(state, move |c| {
        c.execute("INSERT INTO session_clients(session,device) SELECT token_hash,?1 FROM sessions WHERE token_hash=?2",params![device,session]).map_err(internal)?;
        enterprise::event(c, &u, None, action, &u.id.to_string(), json!({"device":device}))
    })
    .await
}

// Only these packaged template assets are served; never expose the supplied Laravel trees.
async fn template_asset(Path(name):Path<String>)->Response {
    let asset:Option<(&'static str,&'static [u8])>=match name.as_str(){
        "smarthr.css"=>Some(("text/css; charset=utf-8",include_bytes!("../assets/template/smarthr/smarthr.css"))),
        "tabler-icons.woff2"=>Some(("font/woff2",include_bytes!("../assets/template/smarthr/tabler-icons.woff2"))),
        "style.css"=>Some(("text/css; charset=utf-8",include_bytes!("../assets/template/fsm/style.css"))),
        "fonts.css"=>Some(("text/css; charset=utf-8",include_bytes!("../assets/template/fsm/fonts.css"))),
        "instrument-sans-400-normal.woff2"=>Some(("font/woff2",include_bytes!("../assets/template/fsm/instrument-sans-400-normal.woff2"))),
        "instrument-sans-500-normal.woff2"=>Some(("font/woff2",include_bytes!("../assets/template/fsm/instrument-sans-500-normal.woff2"))),
        "instrument-sans-600-normal.woff2"=>Some(("font/woff2",include_bytes!("../assets/template/fsm/instrument-sans-600-normal.woff2"))),
        "instrument-sans-400-normal.woff"=>Some(("font/woff",include_bytes!("../assets/template/fsm/instrument-sans-400-normal.woff"))),
        "instrument-sans-500-normal.woff"=>Some(("font/woff",include_bytes!("../assets/template/fsm/instrument-sans-500-normal.woff"))),
        "instrument-sans-600-normal.woff"=>Some(("font/woff",include_bytes!("../assets/template/fsm/instrument-sans-600-normal.woff"))),
        _=>None
    };
    match asset{Some((mime,bytes))=>([(header::CONTENT_TYPE,mime)],bytes).into_response(),None=>StatusCode::NOT_FOUND.into_response()}
}
