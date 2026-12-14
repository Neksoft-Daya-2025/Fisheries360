use super::*;
pub(super) struct TestDb {
    pub(super) path: PathBuf,
}
impl TestDb {
    pub(super) fn new() -> Self {
        let path = std::env::temp_dir().join(format!("fisheries360-test-{}.db", domain::id()));
        initialize(&path).unwrap();
        Self { path }
    }
    pub(super) fn state(&self) -> AppState {
        AppState {
            db: Arc::new(self.path.clone()),
            vault_key: Arc::new([7; 32]),
            require_mfa: false,
        }
    }
}
impl Drop for TestDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        for s in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{s}", self.path.display()));
        }
    }
}
pub(super) fn headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::HOST, "localhost:3600".parse().unwrap());
    h.insert(header::ORIGIN, "http://localhost:3600".parse().unwrap());
    h
}
pub(super) async fn admin(db: &TestDb) -> HeaderMap {
    let response = setup(
        State(db.state()),
        headers(),
        Json(json!({"name":"Admin","password":"test-only-password-123"})),
    )
    .await
    .unwrap();
    let cookie = response.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let mut h = headers();
    h.insert(header::COOKIE, cookie.parse().unwrap());
    h.insert("x-farm-id", "1".parse().unwrap());
    h
}
#[tokio::test]
async fn setup_authentication_farm_isolation_and_logout() {
    let db = TestDb::new();
    let h = admin(&db).await;
    assert!(setup(
        State(db.state()),
        headers(),
        Json(json!({"name":"Other","password":"test-only-password-123"}))
    )
    .await
    .is_err());
    let Json(f) = create_farm(
        State(db.state()),
        h.clone(),
        Json(json!({"name":"Second farm","location":"Andhra Pradesh"})),
    )
    .await
    .unwrap();
    let fid = f["id"].as_i64().unwrap();
    let _ = create_user(State(db.state()),h.clone(),Json(json!({"name":"Operator","password":"test-only-password-123","role":"operator","farms":[fid]}))).await.unwrap();
    let response = login(
        State(db.state()),
        headers(),
        Json(json!({"name":"Operator","password":"test-only-password-123"})),
    )
    .await
    .unwrap();
    let mut op = headers();
    op.insert(
        header::COOKIE,
        response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .parse()
            .unwrap(),
    );
    op.insert("x-farm-id", "1".parse().unwrap());
    assert_eq!(
        get_state(State(db.state()), op.clone())
            .await
            .unwrap_err()
            .0,
        StatusCode::FORBIDDEN
    );
    op.insert("x-farm-id", fid.to_string().parse().unwrap());
    let Json(state) = get_state(State(db.state()), op.clone()).await.unwrap();
    assert!(state["ponds"].as_array().unwrap().is_empty());
    let Json(assigned) = farms(State(db.state()), op.clone()).await.unwrap();
    assert_eq!(assigned.as_array().unwrap().len(), 1);
    assert_eq!(
        add_record(
            State(db.state()),
            Path("funds".into()),
            op.clone(),
            Json(json!({"amount":100,"date":"2026-12-04","description":"Denied"}))
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::FORBIDDEN
    );
    logout(State(db.state()), op.clone()).await.unwrap();
    assert_eq!(
        get_state(State(db.state()), op).await.unwrap_err().0,
        StatusCode::UNAUTHORIZED
    );
    let c = connection(&db.path).unwrap();
    let hash: String = c
        .query_row(
            "SELECT password_hash FROM users WHERE name='Operator'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    assert!(!hash.contains("test-only-password"));
}
#[tokio::test]
async fn atomic_rollback_and_concurrent_appends() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let Json(before) = get_state(State(db.state()), h.clone()).await.unwrap();
    assert!(add_record(State(db.state()),Path("inventory".into()),h.clone(),Json(json!({"name":"Bad","unit":"kg","quantity":10,"minimum":1,"unitCost":10,"category":"Invalid"}))).await.is_err());
    let Json(after) = get_state(State(db.state()), h.clone()).await.unwrap();
    assert_eq!(after, before);
    let one = add_record(
        State(db.state()),
        Path("customers".into()),
        h.clone(),
        Json(json!({"name":"Buyer1","contact":"123"})),
    );
    let two = add_record(
        State(db.state()),
        Path("customers".into()),
        h.clone(),
        Json(json!({"name":"Buyer2","contact":"456"})),
    );
    let (a, b) = tokio::join!(one, two);
    let _ = a.unwrap();
    let _ = b.unwrap();
    let Json(doc) = get_state(State(db.state()), h).await.unwrap();
    assert_eq!(doc["customers"].as_array().unwrap().len(), 2);
}
#[tokio::test]
async fn legacy_database_migrates_without_deleting_original() {
    let path = std::env::temp_dir().join(format!("fisheries-legacy-{}.db", domain::id()));
    {
        let c = connection(&path).unwrap();
        c.execute_batch(
            "CREATE TABLE workspace(id INTEGER PRIMARY KEY CHECK(id=1),document TEXT NOT NULL);",
        )
        .unwrap();
        c.execute(
            "INSERT INTO workspace VALUES(1,?1)",
            [include_str!("../seed.json")],
        )
        .unwrap();
    }
    initialize(&path).unwrap();
    initialize(&path).unwrap();
    {
        let c = connection(&path).unwrap();
        let d = read(&c, 1).unwrap();
        assert_eq!(d["ponds"].as_array().unwrap().len(), 4);
        let preserved: String = c
            .query_row("SELECT document FROM workspace WHERE id=1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(preserved, include_str!("../seed.json"));
    }
    drop(TestDb { path });
}
#[tokio::test]
async fn gateway_tokens_are_scoped_rotatable_and_accept_valid_measurements() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let Json(doc) = get_state(State(db.state()), h.clone()).await.unwrap();
    let pond = doc["ponds"][0]["id"].clone();
    let Json(doc) = add_record(
        State(db.state()),
        Path("devices".into()),
        h.clone(),
        Json(json!({"name":"DO gateway","pondId":pond,"protocol":"HTTP gateway"})),
    )
    .await
    .unwrap();
    let device = doc["devices"][0]["id"].as_str().unwrap().to_owned();
    let Json(key) = issue_device_key(State(db.state()), Path(device.clone()), h.clone())
        .await
        .unwrap();
    let token = key["token"].as_str().unwrap();
    let mut gateway = headers();
    gateway.insert(
        header::AUTHORIZATION,
        format!("Bearer {token}").parse().unwrap(),
    );
    let payload = json!({"measuredAt":domain::now(),"oxygen":6.5,"ph":7.5,"temperature":28,"ammonia":0.01,"salinity":5,"pondId":"untrusted-override"});
    let _ = telemetry(State(db.state()), gateway.clone(), Json(payload.clone()))
        .await
        .unwrap();
    let Json(doc) = get_state(State(db.state()), h.clone()).await.unwrap();
    assert_eq!(doc["readings"][0]["pondId"], pond);
    assert_eq!(doc["readings"][0]["source"], "Device gateway");
    assert!(!doc.to_string().contains(token));
    let _ = issue_device_key(State(db.state()), Path(device), h)
        .await
        .unwrap();
    assert_eq!(
        telemetry(State(db.state()), gateway, Json(payload))
            .await
            .unwrap_err()
            .0,
        StatusCode::UNAUTHORIZED
    );
}
#[tokio::test]
async fn disabling_users_revokes_sessions_and_cannot_disable_self() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let Json(u)=create_user(State(db.state()),h.clone(),Json(json!({"name":"Viewer","password":"test-only-password-123","role":"viewer","farms":[1]}))).await.unwrap();
    let id = u["id"].as_i64().unwrap();
    let response = login(
        State(db.state()),
        headers(),
        Json(json!({"name":"Viewer","password":"test-only-password-123"})),
    )
    .await
    .unwrap();
    let mut viewer = headers();
    viewer.insert(
        header::COOKIE,
        response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .parse()
            .unwrap(),
    );
    viewer.insert("x-farm-id", "1".parse().unwrap());
    let _ = edit_user(
        State(db.state()),
        Path(id),
        h.clone(),
        Json(json!({"disabled":true})),
    )
    .await
    .unwrap();
    assert_eq!(
        get_state(State(db.state()), viewer).await.unwrap_err().0,
        StatusCode::UNAUTHORIZED
    );
    assert!(edit_user(
        State(db.state()),
        Path(1),
        h,
        Json(json!({"disabled":true}))
    )
    .await
    .is_err());
}
#[tokio::test]
async fn router_serves_assets_protects_data_and_rejects_cross_origin_writes() {
    use axum::{
        body::{to_bytes, Body},
        http::Request,
    };
    use tower::ServiceExt;
    let db = TestDb::new();
    let app = application(db.state());
    let response = app
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response
        .headers()
        .contains_key(header::CONTENT_SECURITY_POLICY));
    let html = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    assert!(std::str::from_utf8(&html).unwrap().contains("erp.js"));
    for path in [
        "/app.js", "/erp.js", "/help.js", "/styles.css", "/site/", "/site/index.html",
        "/site/features.html", "/site/fish.html", "/site/reports.html",
        "/site/cages.html", "/site/cages.webp", "/site/system.webp", "/site/scene.htm",
        "/site/operations.html", "/site/water.html", "/site/business.html",
        "/site/access.html", "/site/guide.html", "/site/demo.html", "/site/site.css",
        "/site/site.js", "/site/mark.svg", "/site/ponds.webp", "/site/rohu.webp", "/site/water.webp",
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let policy = response.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
        assert_eq!(policy.contains("sandbox allow-scripts"), path == "/site/scene.htm");
        assert_eq!(policy.contains("cdn.jsdelivr.net"), path == "/site/scene.htm");
    }
    let request = Request::builder()
        .uri("/api/state")
        .header(header::HOST, "localhost:3600")
        .header("x-farm-id", "1")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(request).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/data/fisheries360.db")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let payload = json!({"name":"RouterAdmin","password":"test-only-password-123"}).to_string();
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/setup")
                .header(header::HOST, "localhost:3600")
                .header(header::ORIGIN, "https://attacker.invalid")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/setup")
                .header(header::HOST, "localhost:3600")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/users")
                .header(header::HOST, "localhost:3600")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let body = std::str::from_utf8(&body).unwrap();
    assert!(!body.contains("password"));
    assert!(!body.contains("argon2"));
}
#[tokio::test]
async fn gateway_partial_readings_and_camera_events_are_scoped_and_deduplicated() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let state = add_record(
        State(db.state()),
        Path("ponds".into()),
        h.clone(),
        Json(json!({"name":"Monitoring pond","species":"Rohu","area":1,"oxygenMin":5})),
    )
    .await
    .unwrap()
    .0;
    let pond = state["ponds"].as_array().unwrap().last().unwrap()["id"].clone();
    let state = add_record(
        State(db.state()),
        Path("devices".into()),
        h.clone(),
        Json(json!({"name":"Water probe","pondId":pond,"protocol":"HTTP gateway"})),
    )
    .await
    .unwrap()
    .0;
    let device = state["devices"].as_array().unwrap().last().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let token = issue_device_key(State(db.state()), Path(device), h.clone())
        .await
        .unwrap()
        .0["token"]
        .as_str()
        .unwrap()
        .to_string();
    let mut gateway = headers();
    gateway.insert(
        header::AUTHORIZATION,
        format!("Bearer {token}").parse().unwrap(),
    );
    let measured = chrono::Utc::now().to_rfc3339();
    let payload =
        json!({"measuredAt":measured,"eventId":"probe-event-1","temperature":23.5,"turbidity":32.});
    let first = telemetry(State(db.state()), gateway.clone(), Json(payload.clone()))
        .await
        .unwrap()
        .0;
    let replay = telemetry(State(db.state()), gateway.clone(), Json(payload.clone()))
        .await
        .unwrap()
        .0;
    assert_eq!(first["readingId"], replay["readingId"]);
    assert_eq!(replay["replayed"], true);
    let mut altered = payload;
    altered["turbidity"] = json!(40);
    assert_eq!(
        telemetry(State(db.state()), gateway.clone(), Json(altered))
            .await
            .unwrap_err()
            .0,
        StatusCode::CONFLICT
    );
    let camera_payload = json!({"kind":"fishObservations","measuredAt":measured,"eventId":"frame-1","estimatedCount":12,"confidence":75,"zone":"East","appetite":"Not assessed","behaviour":"Normal","signs":"Frame observation","evidenceReference":"frame-1"});
    assert!(
        telemetry(State(db.state()), gateway, Json(camera_payload.clone()))
            .await
            .is_err()
    );
    let state = add_record(
        State(db.state()),
        Path("devices".into()),
        h.clone(),
        Json(json!({"name":"Fish camera","pondId":pond,"protocol":"Camera gateway"})),
    )
    .await
    .unwrap()
    .0;
    let device = state["devices"].as_array().unwrap().last().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let token = issue_device_key(State(db.state()), Path(device), h)
        .await
        .unwrap()
        .0["token"]
        .as_str()
        .unwrap()
        .to_string();
    let mut gateway = headers();
    gateway.insert(
        header::AUTHORIZATION,
        format!("Bearer {token}").parse().unwrap(),
    );
    let _ = telemetry(State(db.state()), gateway, Json(camera_payload))
        .await
        .unwrap();
    let state = read(&connection(&db.path).unwrap(), 1).unwrap();
    assert_eq!(state["readings"].as_array().unwrap().len(), 1);
    assert!(state["readings"][0]["oxygen"].is_null());
    assert_eq!(state["fishObservations"][0]["method"], "Camera estimate");
    assert_eq!(state["fishObservations"][0]["pondId"], pond);
}
#[tokio::test]
async fn weather_disabled_and_cached_forecasts_need_permissions_and_match_location() {
    let db = TestDb::new();
    let h = admin(&db).await;
    assert!(weather::forecast(State(db.state()), h.clone())
        .await
        .is_err());
    let _ = add_record(State(db.state()),Path("weatherSettings".into()),h.clone(),Json(json!({"date":"2020-01-01","latitude":23.25469,"longitude":77.40289,"provider":"Disabled","locationName":"Bhopal"}))).await.unwrap();
    assert!(weather::forecast(State(db.state()), h.clone())
        .await
        .is_err());
    let settings=add_record(State(db.state()),Path("weatherSettings".into()),h.clone(),Json(json!({"date":"2020-01-01","latitude":23.25469,"longitude":77.40289,"provider":"Open-Meteo non-commercial","locationName":"Bhopal"}))).await.unwrap().0["weatherSettings"].as_array().unwrap().last().unwrap().clone();
    connection(&db.path)
        .unwrap()
        .execute(
            "INSERT INTO weather_cache(farm_id,settings_id,fetched_at,payload)VALUES(1,?1,?2,?3)",
            params![
                settings["id"].as_str().unwrap(),
                auth::epoch(),
                json!({"provider":"test fixture","forecast":{"current":{"temperature_2m":21}}})
                    .to_string()
            ],
        )
        .unwrap();
    assert_eq!(
        weather::forecast(State(db.state()), h.clone())
            .await
            .unwrap()
            .0["forecast"]["current"]["temperature_2m"],
        21
    );
    let mut unauthorized = headers();
    unauthorized.insert("x-farm-id", "1".parse().unwrap());
    assert_eq!(
        weather::forecast(State(db.state()), unauthorized)
            .await
            .unwrap_err()
            .0,
        StatusCode::UNAUTHORIZED
    );
    let mut other = h;
    other.insert("x-farm-id", "999".parse().unwrap());
    assert!(weather::forecast(State(db.state()), other).await.is_err());
}
#[tokio::test]
async fn onboarding_cycle_is_atomic_retry_safe_and_progress_is_versioned() {
    let db = TestDb::new();
    let mut h = admin(&db).await;
    h.insert("idempotency-key", "cycle-setup-1".parse().unwrap());
    let base = json!({"pond":{"name":"Setup pond","species":"Rohu","area":1,"oxygenMin":5},"batch":{"name":"Rohu first cycle","species":"Rohu","date":"2026-12-01","stock":5000,"initialWeight":25},"plan":{"seedSource":"Demo hatchery","stage":"Grow-out","targetDate":"2027-03-01","targetWeight":800,"downsideWeight":600,"expectedSurvival":92,"downsideSurvival":85,"saleBasis":"Per kg","expectedPrice":180,"downsidePrice":150,"budget":90000,"marketNotes":"Demo fresh-fish buyers"}});
    let before = read(&connection(&db.path).unwrap(), 1).unwrap();
    let mut bad = base.clone();
    bad["plan"]["downsideSurvival"] = json!(99);
    assert!(onboarding::cycle(State(db.state()), h.clone(), Json(bad))
        .await
        .is_err());
    assert_eq!(before, read(&connection(&db.path).unwrap(), 1).unwrap());
    let first = onboarding::cycle(State(db.state()), h.clone(), Json(base.clone()))
        .await
        .unwrap()
        .0;
    let replay = onboarding::cycle(State(db.state()), h.clone(), Json(base.clone()))
        .await
        .unwrap()
        .0;
    assert_eq!(replay["replayed"], true);
    assert_eq!(
        first["state"]["batches"].as_array().unwrap().len(),
        replay["state"]["batches"].as_array().unwrap().len()
    );
    let mut conflict = base;
    conflict["batch"]["stock"] = json!(6000);
    assert_eq!(
        onboarding::cycle(State(db.state()), h.clone(), Json(conflict))
            .await
            .unwrap_err()
            .0,
        StatusCode::CONFLICT
    );
    let status = onboarding::status(State(db.state()), h.clone())
        .await
        .unwrap()
        .0;
    assert_eq!(status["steps"][1]["complete"], true);
    assert_eq!(status["canFinishTour"], false);
    let saved = onboarding::progress(
        State(db.state()),
        h.clone(),
        Json(json!({"action":"progress","currentStep":2,"expectedVersion":0})),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(saved["version"], 1);
    assert_eq!(saved["currentStep"], 2);
    assert_eq!(
        onboarding::progress(
            State(db.state()),
            h.clone(),
            Json(json!({"action":"progress","currentStep":3,"expectedVersion":0}))
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::CONFLICT
    );
    assert!(onboarding::progress(
        State(db.state()),
        h,
        Json(json!({"action":"finish","expectedVersion":1}))
    )
    .await
    .is_err());
}
#[tokio::test]
async fn fish_outlook_redacts_financial_assumptions_for_operators() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let _=create_user(State(db.state()),h,Json(json!({"name":"Fish operator","password":"test-only-password-123","role":"operator","farms":[1]}))).await.unwrap();
    let login = login(
        State(db.state()),
        headers(),
        Json(json!({"name":"Fish operator","password":"test-only-password-123"})),
    )
    .await
    .unwrap();
    let mut h = headers();
    h.insert(
        header::COOKIE,
        login.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .parse()
            .unwrap(),
    );
    h.insert("x-farm-id", "1".parse().unwrap());
    let mut c = connection(&db.path).unwrap();
    let mut d = read(&c, 1).unwrap();
    let pond = domain::apply(
        &mut d,
        "ponds",
        &json!({"name":"Privacy pond","species":"Rohu","area":1,"oxygenMin":5}),
        "tester",
    )
    .unwrap();
    let b=domain::apply(&mut d,"batches",&json!({"name":"Private forecast","pondId":pond["id"],"species":"Rohu","date":"2026-12-01","stock":1000,"initialWeight":20}),"tester").unwrap();
    domain::apply(&mut d,"speciesPlans",&json!({"date":"2026-12-01","batchId":b["id"],"seedSource":"Demo seed","stage":"Grow-out","targetDate":"2027-01-01","targetWeight":800,"downsideWeight":600,"expectedSurvival":90,"downsideSurvival":80,"saleBasis":"Per kg","expectedPrice":180,"downsidePrice":150,"budget":80000,"marketNotes":"Private price assumptions"}),"tester").unwrap();
    let tx = c.transaction().unwrap();
    storage::save(&tx, 1, &d).unwrap();
    tx.commit().unwrap();
    drop(c);
    let result = onboarding::outlook(State(db.state()), h.clone())
        .await
        .unwrap()
        .0;
    assert_eq!(result[0]["expectedKg"], 720.);
    assert!(result[0]["expectedGrossPaise"].is_null());
    let state = get_state(State(db.state()), h).await.unwrap().0;
    assert!(state["speciesPlans"][0]["expectedPricePaise"].is_null());
}
#[tokio::test]
async fn demo_onboarding_completion_never_claims_real_farm_readiness() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let mut c = connection(&db.path).unwrap();
    let tx = c.transaction().unwrap();
    tx.execute("INSERT INTO demo_seed_farms(farm_id,version,seeded_at,scenario_date)VALUES(1,1,?1,'2026-12-04')",[domain::now()]).unwrap();
    let mut d = read(&tx, 1).unwrap();
    domain::apply(&mut d,"farmProfiles",&json!({"date":"2026-12-01","businessName":"Demo fish farm","farmStory":"A fictional freshwater farm","system":"Earthen ponds","waterSource":"Mixed","purpose":"Food-size fish","market":"Demo buyers"}),"tester").unwrap();
    let p = domain::apply(
        &mut d,
        "ponds",
        &json!({"name":"Tour pond","species":"Rohu","area":1,"oxygenMin":5}),
        "tester",
    )
    .unwrap();
    let b=domain::apply(&mut d,"batches",&json!({"name":"Tour fish","pondId":p["id"],"species":"Rohu","date":"2026-12-01","stock":1000,"initialWeight":20}),"tester").unwrap();
    domain::apply(&mut d,"speciesPlans",&json!({"date":"2026-12-01","batchId":b["id"],"seedSource":"Demo seed","stage":"Grow-out","targetDate":"2027-01-01","targetWeight":800,"downsideWeight":600,"expectedSurvival":90,"downsideSurvival":80,"saleBasis":"Per kg","marketNotes":"Illustrative only"}),"tester").unwrap();
    domain::apply(
        &mut d,
        "samples",
        &json!({"date":"2026-12-01","batchId":b["id"],"sampleCount":30,"averageWeight":100}),
        "tester",
    )
    .unwrap();
    storage::save(&tx, 1, &d).unwrap();
    tx.commit().unwrap();
    drop(c);
    let status = onboarding::status(State(db.state()), h.clone())
        .await
        .unwrap()
        .0;
    assert_eq!(status["canFinishTour"], true);
    assert_eq!(status["basicSetupReady"], false);
    let finished = onboarding::progress(
        State(db.state()),
        h,
        Json(json!({"action":"finish","expectedVersion":0})),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(finished["tourCompleted"], true);
    assert_eq!(finished["basicSetupReady"], false);
    assert_eq!(finished["demo"], true);
}


#[tokio::test]
async fn universal_iot_mapping_heartbeat_and_simulation_are_scoped() {
    use axum::{body::{Body,to_bytes},http::Request};use tower::ServiceExt;
    let db=TestDb::new();let h=admin(&db).await;
    let initial=get_state(State(db.state()),h.clone()).await.unwrap().0;
    let pond=initial["ponds"][0]["id"].clone();
    let created=add_record(State(db.state()),Path("devices".into()),h.clone(),Json(json!({"name":"Vendor-neutral gateway","pondId":pond,"protocol":"MQTT adapter"}))).await.unwrap().0;
    let device=domain::rows(&created,"devices").last().unwrap()["id"].as_str().unwrap().to_string();
    let _=add_record(State(db.state()),Path("sensorMappings".into()),h.clone(),Json(json!({"date":chrono::Utc::now().format("%Y-%m-%d").to_string(),"deviceId":device,"metric":"temperature","sourceKey":"water.temp_f","scale":0.5555555555555556,"offset":-17.77777777777778,"sourceUnit":"Fahrenheit"}))).await.unwrap();
    let key=issue_device_key(State(db.state()),Path(device.clone()),h.clone()).await.unwrap().0;
    let app=application(db.state());
    let response=app.clone().oneshot(Request::builder().uri("/api/iot/heartbeat").method("POST").header(header::HOST,"localhost:3600").header(header::AUTHORIZATION,format!("Bearer {}",key["token"].as_str().unwrap())).header(header::CONTENT_TYPE,"application/json").body(Body::from(r#"{"simulated":true}"#)).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::OK);
    let updated=get_state(State(db.state()),h.clone()).await.unwrap().0;
    let status=updated["iot"]["devices"].as_array().unwrap().iter().find(|r|r["id"]==device).unwrap();
    assert_eq!(status["connection"],"Simulation active");
    assert!(status["lastMeasurementAt"].is_null(),"heartbeats must not invent a water reading");
    let mut gateway=headers();gateway.insert(header::AUTHORIZATION,format!("Bearer {}",key["token"].as_str().unwrap()).parse().unwrap());
    let payload=json!({"eventId":"universal-1","measuredAt":domain::now(),"values":{"water":{"temp_f":77}},"simulated":true});
    let accepted=telemetry(State(db.state()),gateway.clone(),Json(payload.clone())).await.unwrap().0;
    let replay=telemetry(State(db.state()),gateway.clone(),Json(payload)).await.unwrap().0;
    assert_eq!(accepted["readingId"],replay["readingId"]);
    let state=get_state(State(db.state()),h.clone()).await.unwrap().0;
    let r=domain::rows(&state,"readings").iter().find(|r|r["id"]==accepted["readingId"]).unwrap();
    assert!((r["temperature"].as_f64().unwrap()-25.0).abs()<1e-8);assert_eq!(r["demo"],true);assert!(r["oxygen"].is_null());
    let bad=json!({"eventId":"universal-bad","measuredAt":domain::now(),"values":{"water":{"temp_f":"broken"}}});
    assert_eq!(telemetry(State(db.state()),gateway.clone(),Json(bad)).await.unwrap_err().0,StatusCode::BAD_REQUEST);
    let weather=json!({"kind":"weatherReadings","eventId":"weather-station-1","measuredAt":domain::now(),"airTemperature":29.,"humidity":68.,"note":"Station rain accumulation since midnight UTC"});
    let accepted_weather=telemetry(State(db.state()),gateway.clone(),Json(weather)).await.unwrap().0;
    let weather_state=get_state(State(db.state()),h.clone()).await.unwrap().0;
    assert!(domain::rows(&weather_state,"weatherReadings").iter().any(|r|r["id"]==accepted_weather["readingId"]&&r["airTemperature"]==29.));
    let mut mixed=json!({"eventId":"mixed-fields","measuredAt":domain::now(),"temperature":25,"values":{"water":{"temp_f":77}}});
    assert_eq!(telemetry(State(db.state()),gateway.clone(),Json(mixed.clone())).await.unwrap_err().0,StatusCode::BAD_REQUEST);
    mixed.as_object_mut().unwrap().remove("temperature");mixed["values"]["water"]["temp_f"]=json!(99999);
    assert_eq!(telemetry(State(db.state()),gateway.clone(),Json(mixed)).await.unwrap_err().0,StatusCode::BAD_REQUEST);
    let c=connection(&db.path).unwrap();
    c.execute("UPDATE device_contacts SET last_seen='2000-01-01T00:00:00Z' WHERE device_id=?1",[&device]).unwrap();drop(c);
    let state=get_state(State(db.state()),h.clone()).await.unwrap().0;
    assert_eq!(state["iot"]["devices"].as_array().unwrap().iter().find(|r|r["id"]==device).unwrap()["connection"],"Offline");
    let response=app.oneshot(Request::builder().uri("/api/iot/heartbeat").method("POST").header(header::HOST,"localhost:3600").header(header::AUTHORIZATION,"Bearer invalid").header(header::CONTENT_TYPE,"application/json").body(Body::from("{}")).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::UNAUTHORIZED);
    let body=to_bytes(response.into_body(),4096).await.unwrap();assert!(!String::from_utf8_lossy(&body).contains(key["token"].as_str().unwrap()));
}


#[tokio::test]
async fn iot_simulation_is_explicit_and_denied_in_real_farms() {
    let db=TestDb::new();let h=admin(&db).await;
    let initial=get_state(State(db.state()),h.clone()).await.unwrap().0;
    let created=add_record(State(db.state()),Path("devices".into()),h.clone(),Json(json!({"name":"Simulation station","pondId":initial["ponds"][0]["id"],"protocol":"HTTP gateway"}))).await.unwrap().0;
    let device=domain::rows(&created,"devices").last().unwrap()["id"].clone();
    let payload=json!({"deviceId":device,"scenario":"low-oxygen"});
    assert_eq!(iot::simulate(State(db.state()),h.clone(),Json(payload.clone())).await.unwrap_err().0,StatusCode::FORBIDDEN);
    let c=connection(&db.path).unwrap();c.execute("INSERT INTO demo_seed_farms(farm_id,version,seeded_at,scenario_date)VALUES(1,1,?1,?1)",[domain::now()]).unwrap();drop(c);
    let before=get_state(State(db.state()),h.clone()).await.unwrap().0;
    let preview=iot::simulate(State(db.state()),h.clone(),Json(json!({"deviceId":device,"scenario":"preview"}))).await.unwrap().0;
    let frames=preview["frames"].as_array().unwrap();
    assert!(frames.iter().any(|r|r["oxygen"]==2.5));
    assert!(frames.iter().any(|r|r["turbidity"]==95));
    let after=get_state(State(db.state()),h.clone()).await.unwrap().0;
    assert_eq!(after["readings"],before["readings"]);
    assert_eq!(after["iot"],before["iot"]);
    let record=iot::simulate(State(db.state()),h.clone(),Json(payload)).await.unwrap().0;
    let d=get_state(State(db.state()),h).await.unwrap().0;
    let reading=domain::rows(&d,"readings").iter().find(|r|r["id"]==record["readingId"]).unwrap();
    assert_eq!(reading["demo"],true);assert_eq!(reading["oxygen"],2.5);assert!(reading["source"].as_str().unwrap().contains("DEMO"));
}


#[test]
fn normalized_storage_preserves_unchanged_balances_and_only_posts_deltas() {
    let db=TestDb::new();let mut c=connection(&db.path).unwrap();
    let initial=read(&c,1).unwrap();storage::save(&c,1,&initial).unwrap();
    let mut unchanged=read(&c,1).unwrap();let before=c.total_changes();
    storage::save(&c,1,&unchanged).unwrap();
    assert!(c.total_changes()-before<=1,"Saving an unchanged farm must not rewrite inventory balances");
    let before=c.total_changes();
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
    domain::apply(&mut unchanged,"ponds",&json!({"name":"Delta saved pond","species":"Rohu","area":1,"oxygenMin":5}),"tester").unwrap();
    storage::save(&tx,1,&unchanged).unwrap();tx.commit().unwrap();
    assert!(c.total_changes()-before<=3,"A new pond and its audit entry must not rewrite unrelated rows");
    let after=read(&c,1).unwrap();assert_eq!(domain::rows(&after,"ponds").len(),domain::rows(&initial,"ponds").len()+1);
    assert_eq!(after["inventory"],unchanged["inventory"]);
}
