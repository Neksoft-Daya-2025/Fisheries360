use super::*;
use server_tests::{admin, headers, TestDb};
async fn account(db: &TestDb, h: &HeaderMap, name: &str, role: &str) -> HeaderMap {
    let _ = create_user(
        State(db.state()),
        h.clone(),
        Json(json!({"name":name,"password":"test-only-password-123","role":role,"farms":[1]})),
    )
    .await
    .unwrap();
    let response = login(
        State(db.state()),
        headers(),
        Json(json!({"name":name,"password":"test-only-password-123"})),
    )
    .await
    .unwrap();
    let mut out = headers();
    out.insert(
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
    out.insert("x-farm-id", "1".parse().unwrap());
    out
}
async fn draft(db: &TestDb, h: &HeaderMap, key: &str) -> Value {
    enterprise::create_document(State(db.state()),h.clone(),Json(json!({"kind":"expenses","payload":{"date":"2020-01-15","category":"Fuel","description":"Generator fuel","amount":100},"idempotencyKey":key}))).await.unwrap().0
}
async fn action(db: &TestDb, h: &HeaderMap, doc: &Value, action: &str) -> ApiResult<Json<Value>> {
    enterprise::document_action(
        State(db.state()),
        Path((doc["id"].as_str().unwrap().into(), action.into())),
        h.clone(),
        Json(json!({"expectedVersion":doc["version"],"reason":"Test review"})),
    )
    .await
}
#[tokio::test]
async fn independent_approval_idempotency_versions_and_posting() {
    let db = TestDb::new();
    let maker = admin(&db).await;
    let checker = account(&db, &maker, "Checker", "approver").await;
    let d = draft(&db, &maker, "once").await;
    assert_eq!(draft(&db, &maker, "once").await["id"], d["id"]);
    let submitted = action(&db, &maker, &d, "submit").await.unwrap().0;
    assert_eq!(
        action(&db, &maker, &submitted, "approve")
            .await
            .unwrap_err()
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        action(&db, &checker, &d, "approve").await.unwrap_err().0,
        StatusCode::CONFLICT
    );
    let approved = action(&db, &checker, &submitted, "approve")
        .await
        .unwrap()
        .0;
    let before = get_state(State(db.state()), maker.clone()).await.unwrap().0;
    assert!(before["expenses"].as_array().unwrap().is_empty());
    let (a, b) = tokio::join!(
        action(&db, &maker, &approved, "post"),
        action(&db, &maker, &approved, "post")
    );
    assert_eq!(a.unwrap().0["status"], "Posted");
    assert_eq!(b.unwrap().0["status"], "Posted");
    let posted = get_state(State(db.state()), maker).await.unwrap().0;
    assert_eq!(posted["expenses"].as_array().unwrap().len(), 1);
    assert_eq!(posted["journal"].as_array().unwrap().len(), 2);
}
#[tokio::test]
async fn direct_post_bypass_is_denied_and_period_locks_apply() {
    let db = TestDb::new();
    let h = admin(&db).await;
    assert_eq!(
        add_record(
            State(db.state()),
            Path("expenses".into()),
            h.clone(),
            Json(json!({"date":"2020-01-15","category":"Fuel","description":"Bypass","amount":1}))
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::CONFLICT
    );
    let _ = enterprise::set_period(
        State(db.state()),
        h.clone(),
        Json(
            json!({"month":"2020-01","closed":true,"reason":"Month-end close","expectedVersion":0}),
        ),
    )
    .await
    .unwrap();
    assert_eq!(enterprise::create_document(State(db.state()),h.clone(),Json(json!({"kind":"expenses","payload":{"date":"2020-01-15","category":"Fuel","description":"Closed","amount":1},"idempotencyKey":"closed"}))).await.unwrap_err().0,StatusCode::CONFLICT);
    assert_eq!(
        enterprise::set_period(
            State(db.state()),
            h,
            Json(json!({"month":"2020-01","closed":false,"reason":"Reopen","expectedVersion":0}))
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::CONFLICT
    );
}
#[tokio::test]
async fn reversal_preserves_original_and_balances_journal() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let checker = account(&db, &h, "Checker", "approver").await;
    let d = draft(&db, &h, "original").await;
    let d = action(&db, &h, &d, "submit").await.unwrap().0;
    let d = action(&db, &checker, &d, "approve").await.unwrap().0;
    let d = action(&db, &h, &d, "post").await.unwrap().0;
    let reversal=enterprise::create_document(State(db.state()),h.clone(),Json(json!({"kind":"reversal","payload":{"documentId":d["id"],"date":"2020-01-16","reason":"Incorrect expense"},"idempotencyKey":"reverse"}))).await.unwrap().0;
    let reversal = action(&db, &h, &reversal, "submit").await.unwrap().0;
    let reversal = action(&db, &checker, &reversal, "approve").await.unwrap().0;
    let _ = action(&db, &h, &reversal, "post").await.unwrap();
    let doc = get_state(State(db.state()), h).await.unwrap().0;
    assert_eq!(doc["expenses"][0]["reversed"], true);
    assert_eq!(doc["journal"].as_array().unwrap().len(), 4);
    let expense = doc["journal"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["account"] == "Fuel expense")
        .map(|r| r["debitPaise"].as_i64().unwrap() - r["creditPaise"].as_i64().unwrap())
        .sum::<i64>();
    assert_eq!(expense, 0);
}
#[tokio::test]
async fn custom_farm_role_restricts_reads_and_mutations() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let operator = account(&db, &h, "Operator", "operator").await;
    let Json(state) = get_state(State(db.state()), operator.clone())
        .await
        .unwrap();
    assert!(state["employees"].as_array().unwrap().is_empty());
    assert!(state["journal"].as_array().unwrap().is_empty());
    assert!(state["inventory"][0].get("valuePaise").is_none());
    let _ = enterprise::save_role(
        State(db.state()),
        h.clone(),
        Json(json!({"name":"water-specialist","permissions":["production.read"]})),
    )
    .await
    .unwrap();
    let uid = auth::user(&connection(&db.path).unwrap(), &operator)
        .unwrap()
        .id;
    let _ = enterprise::assign_role(
        State(db.state()),
        h.clone(),
        Json(json!({"userId":uid,"farmId":1,"role":"water-specialist"})),
    )
    .await
    .unwrap();
    let Json(state) = get_state(State(db.state()), operator.clone())
        .await
        .unwrap();
    assert_eq!(state["access"]["role"], "water-specialist");
    assert!(state["inventory"].as_array().unwrap().is_empty());
    assert_eq!(
        add_record(
            State(db.state()),
            Path("ponds".into()),
            operator.clone(),
            Json(json!({"name":"Denied","species":"Rohu","area":1,"oxygenMin":5}))
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::FORBIDDEN
    );
    let reset = json!({"userId":uid,"farmId":1,"role":":default"});
    assert_eq!(
        enterprise::assign_role(State(db.state()), operator.clone(), Json(reset.clone()))
            .await.unwrap_err().0,
        StatusCode::FORBIDDEN
    );
    let _ = enterprise::assign_role(State(db.state()), h.clone(), Json(reset))
        .await.unwrap();
    let Json(restored) = get_state(State(db.state()), operator).await.unwrap();
    assert_eq!(restored["access"]["role"], "operator");
    assert!(!restored["inventory"].as_array().unwrap().is_empty());
    assert!(enterprise::assign_role(
        State(db.state()),
        h,
        Json(json!({"userId":uid,"farmId":999,"role":"water-specialist"}))
    )
    .await
    .is_err());
}
#[tokio::test]
async fn normalized_storage_paging_and_full_backup_round_trip() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let c = connection(&db.path).unwrap();
    let old: String = c
        .query_row(
            "SELECT document FROM farm_records WHERE farm_id=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    drop(c);
    let _ = add_record(
        State(db.state()),
        Path("customers".into()),
        h.clone(),
        Json(json!({"name":"New Customer","contact":"123"})),
    )
    .await
    .unwrap();
    let c = connection(&db.path).unwrap();
    let unchanged: String = c
        .query_row(
            "SELECT document FROM farm_records WHERE farm_id=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(unchanged, old);
    let (rows, total) = storage::page(&c, 1, "customers", "New Customer", "", "", 1, 0).unwrap();
    assert_eq!(total, 1);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["version"], 1);
    let bytes = enterprise::sqlite_backup(&c).unwrap();
    drop(c);
    let restored = std::env::temp_dir().join(format!("fisheries-restored-{}.db", domain::id()));
    std::fs::write(&restored, bytes).unwrap();
    let c = connection(&restored).unwrap();
    assert_eq!(
        read(&c, 1).unwrap()["customers"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        c.query_row("SELECT COUNT(*) FROM users", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    drop(c);
    drop(TestDb { path: restored });
}
#[tokio::test]
async fn operational_retries_are_idempotent_and_stale_master_edits_fail() {
    let db = TestDb::new();
    let mut h = admin(&db).await;
    h.insert("idempotency-key", "pond-create-once".parse().unwrap());
    let payload = json!({"name":"Once","species":"Rohu","area":1,"oxygenMin":5});
    let mut wrong_actor = h.clone();
    wrong_actor.insert("x-record-actor", "-1".parse().unwrap());
    assert_eq!(
        add_record(State(db.state()), Path("ponds".into()), wrong_actor, Json(payload.clone()))
            .await.unwrap_err().0,
        StatusCode::FORBIDDEN
    );
    let Json(first) = add_record(
        State(db.state()),
        Path("ponds".into()),
        h.clone(),
        Json(payload.clone()),
    )
    .await
    .unwrap();
    let Json(second) = add_record(
        State(db.state()),
        Path("ponds".into()),
        h.clone(),
        Json(payload),
    )
    .await
    .unwrap();
    assert_eq!(
        first["ponds"].as_array().unwrap().len(),
        second["ponds"].as_array().unwrap().len()
    );
    let r = second["ponds"].as_array().unwrap().last().unwrap();
    let key = r["id"].as_str().unwrap().to_string();
    let updated = json!({"name":"Renamed","species":"Rohu","area":2,"oxygenMin":4.5,"expectedVersion":r["version"]});
    let _ = update_record(
        State(db.state()),
        Path(("ponds".into(), key.clone())),
        h.clone(),
        Json(updated.clone()),
    )
    .await
    .unwrap();
    assert_eq!(
        update_record(
            State(db.state()),
            Path(("ponds".into(), key)),
            h,
            Json(updated)
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::CONFLICT
    );
}
#[tokio::test]
async fn enterprise_routes_and_read_permissions_are_enforced_over_http() {
    use axum::{
        body::{to_bytes, Body},
        http::Request,
    };
    use tower::ServiceExt;
    let db = TestDb::new();
    let h = admin(&db).await;
    let app = application(db.state());
    for path in [
        "/api/roles",
        "/api/memberships",
        "/api/security-events",
        "/api/documents",
        "/api/periods",
        "/api/sessions",
        "/enterprise.js",
    ] {
        let mut req = Request::builder().uri(path).body(Body::empty()).unwrap();
        *req.headers_mut() = h.clone();
        assert_eq!(
            app.clone().oneshot(req).await.unwrap().status(),
            StatusCode::OK,
            "{path}"
        );
    }
    let mut req = Request::builder()
        .uri("/api/registers/ponds?page=1&limit=1")
        .body(Body::empty())
        .unwrap();
    *req.headers_mut() = h.clone();
    let response = app.clone().oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["rows"].as_array().unwrap().len(), 1);
    assert_eq!(body["total"], 4);
    let operator = account(&db, &h, "Read-test", "operator").await;
    let mut req = Request::builder()
        .uri("/api/registers/expenses")
        .body(Body::empty())
        .unwrap();
    *req.headers_mut() = operator.clone();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let Json(summary) = portfolio(State(db.state()), operator.clone())
        .await
        .unwrap();
    assert!(summary[0]["revenuePaise"].is_null());
    assert_eq!(
        enterprise::system_backup(State(db.state()), operator)
            .await
            .unwrap_err()
            .0,
        StatusCode::FORBIDDEN
    );
    let response = enterprise::system_backup(State(db.state()), h)
        .await
        .unwrap();
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/vnd.sqlite3"
    );
    let backup = to_bytes(response.into_body(), 10 * 1024 * 1024)
        .await
        .unwrap();
    assert!(backup.starts_with(b"SQLite format 3\0"));
}
#[tokio::test]
async fn pending_documents_block_period_close_and_approved_payload_cannot_change() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let checker = account(&db, &h, "Checker", "approver").await;
    let d = draft(&db, &h, "close-check").await;
    assert_eq!(enterprise::set_period(State(db.state()),h.clone(),Json(json!({"month":"2020-01","closed":true,"reason":"Attempted close","expectedVersion":0}))).await.unwrap_err().0,StatusCode::CONFLICT);
    let submitted = action(&db, &h, &d, "submit").await.unwrap().0;
    let approved = action(&db, &checker, &submitted, "approve")
        .await
        .unwrap()
        .0;
    assert_eq!(enterprise::document_action(State(db.state()),Path((approved["id"].as_str().unwrap().into(),"edit".into())),h,Json(json!({"expectedVersion":approved["version"],"payload":{"date":"2020-01-15","category":"Fuel","description":"Altered after approval","amount":999}}))).await.unwrap_err().0,StatusCode::CONFLICT);
}
#[tokio::test]
async fn exports_require_explicit_permissions_and_do_not_treat_search_as_sql() {
    use std::collections::HashMap;
    let db = TestDb::new();
    let h = admin(&db).await;
    let op = account(&db, &h, "Export-denied", "operator").await;
    assert_eq!(
        enterprise::export_rows(
            State(db.state()),
            Path("ponds".into()),
            axum::extract::Query(HashMap::new()),
            op
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::FORBIDDEN
    );
    let auditor = account(&db, &h, "Export-reader", "auditor").await;
    let Json(export) = enterprise::export_rows(
        State(db.state()),
        Path("ponds".into()),
        axum::extract::Query(HashMap::new()),
        auditor,
    )
    .await
    .unwrap();
    assert_eq!(export["rows"].as_array().unwrap().len(), 4);
    let c = connection(&db.path).unwrap();
    let (rows, total) = storage::page(&c, 1, "ponds", "% OR 1=1", "", "", 10, 0).unwrap();
    assert_eq!(total, 0);
    assert!(rows.is_empty());
    assert!(enterprise::verify_events(&c).unwrap().1);
}
async fn posted_business_document(
    db: &TestDb,
    h: &HeaderMap,
    checker: &HeaderMap,
    kind: &str,
    payload: Value,
    key: &str,
) -> Value {
    let d = enterprise::create_document(
        State(db.state()),
        h.clone(),
        Json(json!({"kind":kind,"payload":payload,"idempotencyKey":key})),
    )
    .await
    .unwrap()
    .0;
    let d = action(db, h, &d, "submit").await.unwrap().0;
    let d = action(db, checker, &d, "approve").await.unwrap().0;
    action(db, h, &d, "post").await.unwrap().0
}
#[tokio::test]
async fn posted_purchase_orders_match_receipts_and_reject_new_unmatched_bills() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let checker = account(&db, &h, "Checker", "approver").await;
    let _ = add_record(
        State(db.state()),
        Path("suppliers".into()),
        h.clone(),
        Json(json!({"name":"Vendor","contact":"123"})),
    )
    .await
    .unwrap();
    let d = read(&connection(&db.path).unwrap(), 1).unwrap();
    let supplier = d["suppliers"][0]["id"].clone();
    let item = d["inventory"][0]["id"].clone();
    let before = d["inventory"][0]["quantity"].as_f64().unwrap();
    let order=posted_business_document(&db,&h,&checker,"purchaseOrders",json!({"supplierId":supplier,"itemId":item,"date":"2020-01-01","deliveryDate":"2020-01-05","quantity":10,"unitCost":60,"reference":"PO-API"}),"po-api").await;
    let payload = json!({"purchaseOrderId":order["recordId"],"supplierId":supplier,"itemId":item,"date":"2020-01-02","dueDate":"2020-01-20","quantity":6,"unitCost":60,"reference":"BILL-API"});
    let _ = posted_business_document(
        &db,
        &h,
        &checker,
        "purchases",
        payload.clone(),
        "receipt-api",
    )
    .await;
    let c = connection(&db.path).unwrap();
    let after = read(&c, 1).unwrap();
    assert_eq!(
        after["inventory"][0]["quantity"].as_f64().unwrap(),
        before + 6.0
    );
    drop(c);
    let mut over = payload.clone();
    over["quantity"] = json!(5);
    over["reference"] = json!("BILL-OVER");
    assert!(enterprise::create_document(
        State(db.state()),
        h.clone(),
        Json(json!({"kind":"purchases","payload":over,"idempotencyKey":"over"}))
    )
    .await
    .is_err());
    let mut unmatched = payload;
    unmatched.as_object_mut().unwrap().remove("purchaseOrderId");
    unmatched["reference"] = json!("NO-PO");
    assert!(enterprise::create_document(
        State(db.state()),
        h,
        Json(json!({"kind":"purchases","payload":unmatched,"idempotencyKey":"unmatched"}))
    )
    .await
    .is_err());
}
#[tokio::test]
async fn approval_history_has_authorized_pages_beyond_two_hundred() {
    use std::collections::HashMap;
    let db = TestDb::new();
    let h = admin(&db).await;
    {
        let mut c = connection(&db.path).unwrap();
        let u = auth::user(&c, &h).unwrap();
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .unwrap();
        for i in 0..201 {
            workflow::create(&tx,&u,1,&json!({"kind":"expenses","payload":{"date":"2020-01-01","category":"Fuel","description":"Paged document","amount":1},"idempotencyKey":format!("page-{i}")})).unwrap();
        }
        tx.commit().unwrap();
    }
    let Json(first) = enterprise::documents(
        State(db.state()),
        axum::extract::Query(HashMap::from([("page".into(), "1".into())])),
        h.clone(),
    )
    .await
    .unwrap();
    let Json(second) = enterprise::documents(
        State(db.state()),
        axum::extract::Query(HashMap::from([("page".into(), "2".into())])),
        h,
    )
    .await
    .unwrap();
    assert_eq!(first.as_array().unwrap().len(), 200);
    assert_eq!(second.as_array().unwrap().len(), 1);
    assert_ne!(first[0]["id"], second[0]["id"]);
}
#[tokio::test]
async fn approved_bank_and_asset_workflows_post_in_the_correct_ledgers() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let checker = account(&db, &h, "Checker", "approver").await;
    let bank=posted_business_document(&db,&h,&checker,"bankAccounts",json!({"date":"2020-01-01","name":"Operating","bankName":"Example Bank","lastFour":"1234","statementOpening":0}),"bank-approved").await;
    let _=posted_business_document(&db,&h,&checker,"funds",json!({"date":"2020-01-01","description":"Capital","amount":1000,"bankAccountId":bank["recordId"]}),"fund-bank").await;
    let state = read(&connection(&db.path).unwrap(), 1).unwrap();
    assert!(state["journal"]
        .as_array()
        .unwrap()
        .iter()
        .any(|j| j["account"] == "Bank / Operating" && j["debitPaise"] == 100000));
    let asset=posted_business_document(&db,&h,&checker,"assets",json!({"date":"2020-01-01","name":"Pump","category":"Equipment","serial":"P-1","amount":300,"bankAccountId":bank["recordId"]}),"asset-pump").await;
    let schedule = posted_business_document(
        &db,
        &h,
        &checker,
        "depreciationSchedules",
        json!({"date":"2020-01-01","assetId":asset["recordId"],"lifeMonths":3,"salvage":0}),
        "asset-schedule",
    )
    .await;
    let _ = posted_business_document(
        &db,
        &h,
        &checker,
        "depreciationEntries",
        json!({"date":"2020-01-31","scheduleId":schedule["recordId"]}),
        "dep-1",
    )
    .await;
    let d = read(&connection(&db.path).unwrap(), 1).unwrap();
    assert_eq!(d["depreciationEntries"][0]["amountPaise"], 10000);
}
#[tokio::test]
async fn approved_payroll_liabilities_and_partial_settlements_are_persisted() {
    let db = TestDb::new();
    let h = admin(&db).await;
    let checker = account(&db, &h, "Payroll Checker", "approver").await;
    let employee=add_record(State(db.state()),axum::extract::Path("employees".into()),h.clone(),Json(json!({"name":"Payroll Operator","jobTitle":"Operator","contact":"internal","dailyRate":100}))).await.unwrap().0["employees"].as_array().unwrap().last().unwrap().clone();
    let run=posted_business_document(&db,&h,&checker,"payrollRuns",json!({"date":"2020-01-31","employeeId":employee["id"],"periodStart":"2020-01-01","periodEnd":"2020-01-31","basic":1000,"allowance":0,"deduction":100,"employerContribution":50,"deductionReference":"Reviewed wage sheet","note":"January"}),"payroll-accrual-api").await;
    posted_business_document(
        &db,
        &h,
        &checker,
        "payrollSettlements",
        json!({"date":"2020-02-01","runId":run["recordId"],"amount":500,"reference":"WAGE-BANK-1"}),
        "payroll-pay-api",
    )
    .await;
    let d = read(&connection(&db.path).unwrap(), 1).unwrap();
    assert_eq!(d["payrollRuns"][0]["netPaise"], 90000);
    assert_eq!(d["payrollSettlements"][0]["amountPaise"], 50000);
    let balance = domain::rows(&d, "journal")
        .iter()
        .filter(|j| j["account"] == "Wages payable")
        .map(|j| j["creditPaise"].as_i64().unwrap() - j["debitPaise"].as_i64().unwrap())
        .sum::<i64>();
    assert_eq!(balance, 40000);
}


#[tokio::test]
async fn procurement_three_way_documents_obey_approval_and_persist_exact_stock() {
    let db=TestDb::new();let maker=admin(&db).await;
    let checker=account(&db,&maker,"Receipt reviewer","approver").await;
    let _ = add_record(State(db.state()),Path("suppliers".into()),maker.clone(),Json(json!({"name":"Three-way API vendor","contact":"123"}))).await.unwrap();
    let initial=read(&connection(&db.path).unwrap(),1).unwrap();
    let item=initial["inventory"][0]["id"].clone();let supplier=initial["suppliers"][0]["id"].clone();
    let opening=initial["inventory"][0]["quantity"].as_f64().unwrap();
    let requisition=posted_business_document(&db,&maker,&checker,"purchaseRequisitions",json!({"date":"2020-01-01","itemId":item,"quantity":10,"requiredDate":"2020-01-05","reference":"REQ-API-3","reason":"Feed replenishment"}),"req-api-3").await;
    let order=posted_business_document(&db,&maker,&checker,"purchaseOrders",json!({"date":"2020-01-01","requisitionId":requisition["recordId"],"supplierId":supplier,"itemId":item,"quantity":10,"unitCost":60,"deliveryDate":"2020-01-05","reference":"PO-API-3"}),"po-api-3").await;
    let receipt_payload=json!({"date":"2020-01-02","purchaseOrderId":order["recordId"],"quantity":6,"reference":"GRN-API-3"});
    assert_eq!(add_record(State(db.state()),Path("goodsReceipts".into()),maker.clone(),Json(receipt_payload.clone())).await.unwrap_err().0,StatusCode::CONFLICT);
    let grn=posted_business_document(&db,&maker,&checker,"goodsReceipts",receipt_payload,"grn-api-3").await;
    let visible=enterprise::documents(State(db.state()),axum::extract::Query(std::collections::HashMap::new()),maker.clone()).await.unwrap().0;
    assert!(visible.as_array().unwrap().iter().any(|d|d["id"]==grn["id"]),"new workflow documents must be visible in the approval inbox");
    let invoice=json!({"date":"2020-01-03","goodsReceiptId":grn["recordId"],"purchaseOrderId":order["recordId"],"supplierId":supplier,"itemId":item,"quantity":6,"unitCost":60,"reference":"BILL-API-3"});
    posted_business_document(&db,&maker,&checker,"purchases",invoice.clone(),"bill-api-3").await;
    let after=read(&connection(&db.path).unwrap(),1).unwrap();
    assert_eq!(after["inventory"][0]["quantity"].as_f64().unwrap(),opening+6.0);
    assert_eq!(after["goodsReceipts"].as_array().unwrap().len(),1);
    let residual:i64=domain::rows(&after,"journal").iter().filter(|r|r["account"]=="Goods received not invoiced").map(|r|r["debitPaise"].as_i64().unwrap()-r["creditPaise"].as_i64().unwrap()).sum();assert_eq!(residual,0);
    let operator=account(&db,&maker,"Receipt operator","operator").await;
    assert_eq!(enterprise::create_document(State(db.state()),operator,Json(json!({"kind":"goodsReceipts","payload":invoice,"idempotencyKey":"denied-grn"}))).await.unwrap_err().0,StatusCode::FORBIDDEN);
}


#[tokio::test]
async fn fulfilment_approval_flow_persists_reservation_dispatch_and_delivery() {
    let db=TestDb::new();let maker=admin(&db).await;
    let checker=account(&db,&maker,"Logistics reviewer","approver").await;
    let state=read(&connection(&db.path).unwrap(),1).unwrap();
    let pond=state["ponds"][0]["id"].clone();
    let batch=add_record(State(db.state()),Path("batches".into()),maker.clone(),Json(json!({"name":"API logistics cycle","pondId":pond,"species":"Rohu","date":"2020-01-01","stock":1000,"initialWeight":10}))).await.unwrap().0;
    let batch=domain::rows(&batch,"batches").iter().find(|b|b["name"]=="API logistics cycle").unwrap()["id"].clone();
    let state=add_record(State(db.state()),Path("harvests".into()),maker.clone(),Json(json!({"date":"2020-01-02","batchId":batch,"count":100,"weight":20}))).await.unwrap().0;
    let harvest=domain::rows(&state,"harvests").iter().find(|r|r["batchId"]==batch).unwrap()["id"].clone();
    let state=add_record(State(db.state()),Path("customers".into()),maker.clone(),Json(json!({"name":"API logistics buyer","contact":"123"}))).await.unwrap().0;
    let customer=domain::rows(&state,"customers").iter().find(|r|r["name"]=="API logistics buyer").unwrap()["id"].clone();
    let order=posted_business_document(&db,&maker,&checker,"salesOrders",json!({"date":"2020-01-02","customerId":customer,"species":"Rohu","weight":20,"unitPrice":100,"deliveryDate":"2020-01-04","reference":"SO-LOG-API"}),"so-log-api").await;
    posted_business_document(&db,&maker,&checker,"salesReservations",json!({"date":"2020-01-02","salesOrderId":order["recordId"],"harvestId":harvest,"weight":10,"reference":"RES-LOG-API"}),"res-log-api").await;
    let invoice=posted_business_document(&db,&maker,&checker,"sales",json!({"date":"2020-01-03","customerId":customer,"salesOrderId":order["recordId"],"harvestId":harvest,"weight":10,"unitPrice":100,"reference":"INV-LOG-API"}),"inv-log-api").await;
    let dispatch=posted_business_document(&db,&maker,&checker,"dispatches",json!({"date":"2020-01-03","saleId":invoice["recordId"],"weight":10,"reference":"DSP-LOG-API","vehicle":"DEMO truck","destination":"DEMO buyer gate"}),"dsp-log-api").await;
    posted_business_document(&db,&maker,&checker,"deliveries",json!({"date":"2020-01-04","dispatchId":dispatch["recordId"],"weight":8,"reference":"POD-LOG-API","receivedBy":"Demo recipient"}),"pod-log-api").await;
    let state=read(&connection(&db.path).unwrap(),1).unwrap();
    for k in ["salesReservations","dispatches","deliveries"] {assert_eq!(domain::rows(&state,k).len(),1);}
    let visible=enterprise::documents(State(db.state()),axum::extract::Query(std::collections::HashMap::new()),checker).await.unwrap().0;
    for k in ["salesReservations","dispatches","deliveries"] {assert!(visible.as_array().unwrap().iter().any(|d|d["kind"]==k));}
}


#[tokio::test]
async fn cost_summary_is_authoritative_without_exposing_employee_payroll_records() {
    let db=TestDb::new();let maker=admin(&db).await;
    let reader=account(&db,&maker,"Cost report reader","viewer").await;
    let mut c=connection(&db.path).unwrap();let u=auth::user(&c,&reader).unwrap();
    policy::save_role(&c,"cost-read-only",&json!(["finance.read"])).unwrap();
    c.execute("INSERT INTO farm_roles(user_id,farm_id,role_name)VALUES(?1,1,'cost-read-only')",[u.id]).unwrap();
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();let mut d=read(&tx,1).unwrap();
    let employee=domain::apply(&mut d,"employees",&json!({"name":"Private employee identity","jobTitle":"Technician","contact":"private@example.invalid","dailyRate":100}),"tester").unwrap();
    domain::apply(&mut d,"payrollRuns",&json!({"date":"2020-01-31","employeeId":employee["id"],"periodStart":"2020-01-01","periodEnd":"2020-01-31","basic":100,"allowance":0,"deduction":0,"employerContribution":0,"deductionReference":"Reviewed wage sheet","note":"Monthly wages"}),"tester").unwrap();
    storage::save(&tx,1,&d).unwrap();tx.commit().unwrap();drop(c);
    let result=get_state(State(db.state()),reader).await.unwrap().0;
    assert!(result["payrollRuns"].as_array().unwrap().is_empty());
    assert!(!result.to_string().contains("Private employee identity"));
    assert!(result["costSummary"]["costs"].as_array().unwrap().iter().any(|r|r["category"]=="Payroll"&&r["amountPaise"]==10000));
}


#[tokio::test]
async fn cost_budget_is_rechecked_atomically_when_approved_documents_compete() {
    let db=TestDb::new();let maker=admin(&db).await;let checker=account(&db,&maker,"Cost budget reviewer","approver").await;
    let state=add_record(State(db.state()),Path("costCentres".into()),maker.clone(),Json(json!({"date":"2020-01-01","code":"OPS","name":"Operations centre","description":"Farm operation","status":"Active"}))).await.unwrap().0;
    let centre=state["costCentres"][0]["id"].clone();
    posted_business_document(&db,&maker,&checker,"budgets",json!({"date":"2020-01-01","category":"All costs","costCentreId":centre,"amount":100,"description":"Centre budget"}),"centre-budget").await;
    let mut documents=vec![];
    for key in ["cost-a","cost-b"] {
        let draft=enterprise::create_document(State(db.state()),maker.clone(),Json(json!({"kind":"expenses","payload":{"date":"2020-01-02","category":"Fuel","amount":70,"description":"Generator fuel","costCentreId":centre},"idempotencyKey":key}))).await.unwrap().0;
        let submitted=action(&db,&maker,&draft,"submit").await.unwrap().0;documents.push(action(&db,&checker,&submitted,"approve").await.unwrap().0);
    }
    let (a,b)=tokio::join!(action(&db,&maker,&documents[0],"post"),action(&db,&maker,&documents[1],"post"));
    assert_eq!(usize::from(a.is_ok())+usize::from(b.is_ok()),1);
    let state=get_state(State(db.state()),maker).await.unwrap().0;assert_eq!(state["expenses"].as_array().unwrap().len(),1);assert_eq!(state["costSummary"]["budgets"][0]["spentPaise"],7000);
}


#[tokio::test]
async fn payroll_approval_pins_rules_and_does_not_trust_client_rule_subsets() {
    let db=TestDb::new();let maker=admin(&db).await;let checker=account(&db,&maker,"Payroll rule reviewer","approver").await;
    let state=add_record(State(db.state()),Path("employees".into()),maker.clone(),Json(json!({"name":"Pinned payroll employee","jobTitle":"Technician","contact":"123","dailyRate":100}))).await.unwrap().0;
    let employee=state["employees"].as_array().unwrap().last().unwrap()["id"].clone();
    let set=posted_business_document(&db,&maker,&checker,"payrollRuleSets",json!({"date":"2020-01-01","name":"Pinned approved schedule","effectiveFrom":"2020-01-01","effectiveTo":"2020-12-31","reference":"Approved demonstration schedule","rounding":"Paise"}),"rule-set-pins").await;
    let rule=json!({"date":"2020-01-01","ruleSetId":set["recordId"],"code":"ONE","name":"First deduction","component":"Employee deduction","basis":"Basic","method":"Percent","rate":5,"rounding":"Paise","reference":"First approved rule"});
    let first=posted_business_document(&db,&maker,&checker,"payrollRules",rule.clone(),"rule-one").await;
    let payload=json!({"date":"2020-01-31","employeeId":employee,"periodStart":"2020-01-01","periodEnd":"2020-01-31","basic":1000,"allowance":0,"ruleSetId":set["recordId"],"deductionReference":"Approved schedule","note":"First schedule payroll"});
    let draft=enterprise::create_document(State(db.state()),maker.clone(),Json(json!({"kind":"payrollRuns","payload":payload,"idempotencyKey":"pinned-run"}))).await.unwrap().0;
    assert_eq!(draft["payload"]["calculationSnapshot"]["deductionPaise"],5000);
    let submitted=action(&db,&maker,&draft,"submit").await.unwrap().0;let approved=action(&db,&checker,&submitted,"approve").await.unwrap().0;
    let mut second=rule;second["code"]=json!("TWO");second["name"]=json!("Second deduction");posted_business_document(&db,&maker,&checker,"payrollRules",second,"rule-two").await;
    let _ = action(&db,&maker,&approved,"post").await.unwrap();
    let state=get_state(State(db.state()),maker.clone()).await.unwrap().0;
    assert_eq!(state["payrollRuns"][0]["deductionPaise"],5000);assert_eq!(state["payrollRuns"][0]["ruleIds"].as_array().unwrap().len(),1);
    let later=json!({"date":"2020-02-29","employeeId":employee,"periodStart":"2020-02-01","periodEnd":"2020-02-29","basic":1000,"allowance":0,"ruleSetId":set["recordId"],"ruleIds":[first["recordId"]],"deductionReference":"Approved schedule","note":"Client cannot omit second rule"});
    let doc=enterprise::create_document(State(db.state()),maker,Json(json!({"kind":"payrollRuns","payload":later,"idempotencyKey":"complete-rules"}))).await.unwrap().0;
    assert_eq!(doc["payload"]["ruleIds"].as_array().unwrap().len(),2);assert_eq!(doc["payload"]["calculationSnapshot"]["deductionPaise"],10000);
}
#[tokio::test]
async fn employee_workspace_isolates_identity_and_requires_independent_leave_review(){
 let db=TestDb::new();let admin=admin(&db).await;let staff=account(&db,&admin,"Worker","operator").await;let checker=account(&db,&admin,"Leave checker","approver").await;
 let c=connection(&db.path).unwrap();let employee=domain::apply(&mut read(&c,1).unwrap(),"employees",&json!({"name":"Employee One","jobTitle":"Pond technician","contact":"Private contact","dailyRate":500}),"Admin").unwrap();
 let mut d=read(&c,1).unwrap();d["employees"].as_array_mut().unwrap().push(employee.clone());storage::save(&c,1,&d).unwrap();let uid=auth::user(&c,&staff).unwrap().id;drop(c);
 assert_eq!(employee_workspace::own(State(db.state()),staff.clone()).await.unwrap().0["linked"],false);
 let _=employee_workspace::links(State(db.state()),admin.clone(),Json(json!({"userId":uid,"employeeId":employee["id"]}))).await.unwrap();
 let own=employee_workspace::own(State(db.state()),staff.clone()).await.unwrap().0;assert_eq!(own["employee"]["name"],"Employee One");assert!(own["employee"]["dailyRatePaise"].is_null());assert_eq!(employee_workspace::own(State(db.state()),checker.clone()).await.unwrap().0["linked"],false);
 assert_eq!(employee_workspace::links(State(db.state()),staff.clone(),Json(json!({"userId":uid,"employeeId":""}))).await.unwrap_err().0,StatusCode::FORBIDDEN);
 let leave=employee_workspace::request(State(db.state()),staff.clone(),Json(json!({"start":"2026-12-20","end":"2026-12-21","reason":"Family visit","employeeId":"spoof","status":"Approved"}))).await.unwrap().0;
 let rows=employee_workspace::review_list(State(db.state()),checker.clone()).await.unwrap().0;assert_eq!(rows[0]["employeeId"],employee["id"]);assert_eq!(rows[0]["status"],"Submitted");
 let request=json!({"id":leave["id"],"version":1,"status":"Approved","note":"Coverage arranged"});assert!(employee_workspace::review(State(db.state()),staff.clone(),Json(request.clone())).await.is_err());
 let _=employee_workspace::review(State(db.state()),checker.clone(),Json(request.clone())).await.unwrap();assert!(employee_workspace::review(State(db.state()),checker.clone(),Json(request)).await.is_err());
 assert_eq!(employee_workspace::own(State(db.state()),staff.clone()).await.unwrap().0["leave"][0]["status"],"Approved");
 assert!(employee_workspace::request(State(db.state()),staff,Json(json!({"start":"2026-12-21","end":"2026-12-22","reason":"Overlap"}))).await.is_err());
}
