use super::*;
fn doc() -> Value {
    normalize(json!({}))
}
fn add(d: &mut Value, k: &str, v: Value) -> Value {
    apply(d, k, &v, "tester").unwrap()
}
fn fixture() -> (Value, String, String, String) {
    let mut d = doc();
    let p = add(
        &mut d,
        "ponds",
        json!({"name":"P1","species":"Rohu","area":1,"oxygenMin":5}),
    );
    let i = add(
        &mut d,
        "inventory",
        json!({"name":"Grower","category":"Feed","unit":"kg","quantity":100,"minimum":10,"unitCost":50}),
    );
    let b = add(
        &mut d,
        "batches",
        json!({"name":"B1","pondId":p["id"],"species":"Rohu","date":"2026-12-01","stock":1000,"initialWeight":10}),
    );
    (
        d,
        p["id"].as_str().unwrap().into(),
        i["id"].as_str().unwrap().into(),
        b["id"].as_str().unwrap().into(),
    )
}
#[test]
fn feeding_consumes_inventory_and_posts_balanced_cost() {
    let (mut d, _, i, b) = fixture();
    add(
        &mut d,
        "feed",
        json!({"batchId":b,"itemId":i,"date":"2026-12-02","quantity":20}),
    );
    assert_eq!(d["inventory"][0]["quantity"], json!(80.0));
    assert_eq!(d["inventory"][0]["valuePaise"], json!(400000));
    assert_eq!(
        d["journal"]
            .as_array()
            .unwrap()
            .iter()
            .map(|j| j["debitPaise"].as_i64().unwrap() - j["creditPaise"].as_i64().unwrap())
            .sum::<i64>(),
        0
    );
    assert_eq!(d["feed"][0]["costPaise"], json!(100000));
}
#[test]
fn prevents_negative_stock_population_and_cross_farm_references() {
    let (mut d, _, i, b) = fixture();
    assert!(apply(
        &mut d,
        "feed",
        &json!({"batchId":b,"itemId":i,"date":"2026-12-02","quantity":101}),
        "tester"
    )
    .is_err());
    assert!(apply(
        &mut d,
        "mortality",
        &json!({"batchId":b,"date":"2026-12-02","count":1001,"reason":"test"}),
        "tester"
    )
    .is_err());
    assert!(apply(
        &mut doc(),
        "feed",
        &json!({"batchId":b,"itemId":i,"date":"2026-12-02","quantity":1}),
        "tester"
    )
    .is_err());
}
#[test]
fn purchase_sale_settlement_and_harvest_limits() {
    let (mut d, _, i, b) = fixture();
    let supplier = add(
        &mut d,
        "suppliers",
        json!({"name":"Supplier","contact":"123"}),
    );
    let customer = add(&mut d, "customers", json!({"name":"Buyer","contact":"123"}));
    let purchase = add(
        &mut d,
        "purchases",
        json!({"supplierId":supplier["id"],"itemId":i,"date":"2026-12-02","quantity":10,"unitCost":60,"reference":"BILL1"}),
    );
    assert_eq!(purchase["amountPaise"], json!(60000));
    assert!(apply(
        &mut d,
        "payments",
        &json!({"purchaseId":purchase["id"],"date":"2026-12-02","amount":601}),
        "tester"
    )
    .is_err());
    add(
        &mut d,
        "payments",
        json!({"purchaseId":purchase["id"],"date":"2026-12-02","amount":600}),
    );
    assert!(apply(
        &mut d,
        "payments",
        &json!({"purchaseId":purchase["id"],"date":"2026-12-02","amount":1}),
        "tester"
    )
    .is_err());
    let harvest = add(
        &mut d,
        "harvests",
        json!({"batchId":b,"date":"2026-12-03","count":500,"weight":200}),
    );
    add(
        &mut d,
        "sales",
        json!({"harvestId":harvest["id"],"customerId":customer["id"],"date":"2026-12-03","weight":150,"unitPrice":200,"reference":"INV1"}),
    );
    assert!(apply(&mut d,"sales",&json!({"harvestId":harvest["id"],"customerId":customer["id"],"date":"2026-12-03","weight":51,"unitPrice":200,"reference":"INV2"}),"tester").is_err());
    assert_eq!(live_count(&d, &b), 500.0);
}
#[test]
fn treatment_withdrawal_blocks_early_harvest() {
    let (mut d, _, _, b) = fixture();
    let item = add(
        &mut d,
        "inventory",
        json!({"name":"Treatment","category":"Treatment","unit":"kg","quantity":10,"minimum":1,"unitCost":10}),
    );
    add(
        &mut d,
        "treatments",
        json!({"batchId":b,"itemId":item["id"],"date":"2026-12-02","quantity":1,"reason":"Vet protocol","withdrawalDate":"2026-12-09"}),
    );
    assert!(apply(
        &mut d,
        "harvests",
        &json!({"batchId":b,"date":"2026-12-03","count":100,"weight":20}),
        "tester"
    )
    .is_err());
}
#[test]
fn migration_preserves_legacy_records_without_inventing_transactions() {
    let old: Value = serde_json::from_str(include_str!("../seed.json")).unwrap();
    let d = normalize(old.clone());
    assert_eq!(
        d["feed"].as_array().unwrap().len(),
        old["feed"].as_array().unwrap().len()
    );
    assert!(d["journal"].as_array().unwrap().is_empty());
    assert!(d["batches"].as_array().unwrap().is_empty());
    assert_eq!(normalize(d.clone()), d);
}
#[test]
fn failed_post_leaves_no_partial_stock_or_journal_changes() {
    let mut d = doc();
    let before = d.clone();
    assert!(apply(&mut d,"inventory",&json!({"name":"Invalid","category":"Not a category","unit":"kg","quantity":10,"minimum":0,"unitCost":50}),"tester").is_err());
    assert_eq!(d, before);
}
#[test]
fn sampling_and_backdated_production_are_bounded() {
    let (mut d, _, _, b) = fixture();
    assert!(apply(
        &mut d,
        "samples",
        &json!({"batchId":b,"date":"2026-12-02","sampleCount":1001,"averageWeight":20}),
        "tester"
    )
    .is_err());
    add(
        &mut d,
        "mortality",
        json!({"batchId":b,"date":"2026-12-03","count":1,"reason":"Observation"}),
    );
    assert!(apply(
        &mut d,
        "mortality",
        &json!({"batchId":b,"date":"2026-12-02","count":1,"reason":"Backdated"}),
        "tester"
    )
    .is_err());
}
#[test]
fn edits_master_data_without_reposting_opening_balances() {
    let (mut d, p, _, _) = fixture();
    let before = d["journal"].clone();
    update_master(
        &mut d,
        "ponds",
        &p,
        &json!({"name":"P1 renamed","species":"Rohu","area":2,"oxygenMin":4.5}),
        "tester",
    )
    .unwrap();
    assert_eq!(d["ponds"][0]["oxygenMin"], json!(4.5));
    assert_eq!(d["journal"], before);
    assert!(update_master(&mut d, "purchases", "missing", &json!({}), "tester").is_err());
}
#[test]
fn stock_adjustments_reconcile_physical_counts_with_balanced_postings() {
    let (mut d, _, i, _) = fixture();
    add(
        &mut d,
        "stockAdjustments",
        json!({"itemId":i,"date":"2026-12-04","direction":"Decrease","quantity":5,"unitCost":0,"reason":"Physical count"}),
    );
    assert_eq!(d["inventory"][0]["quantity"], json!(95.0));
    assert_eq!(d["inventory"][0]["valuePaise"], json!(475000));
    let before = d.clone();
    assert!(apply(&mut d,"stockAdjustments",&json!({"itemId":i,"date":"2026-12-04","direction":"Decrease","quantity":96,"unitCost":0,"reason":"Invalid"}),"tester").is_err());
    assert_eq!(d, before);
}
#[test]
fn workforce_and_cash_workflows_post_consistent_journals() {
    let mut d = doc();
    add(
        &mut d,
        "funds",
        json!({"date":"2026-12-01","description":"Owner capital","amount":10000}),
    );
    let employee = add(
        &mut d,
        "employees",
        json!({"name":"Worker","jobTitle":"Pond operator","contact":"123","dailyRate":500}),
    );
    add(
        &mut d,
        "attendance",
        json!({"employeeId":employee["id"],"date":"2026-12-01","status":"Present"}),
    );
    assert!(apply(
        &mut d,
        "attendance",
        &json!({"employeeId":employee["id"],"date":"2026-12-01","status":"Absent"}),
        "tester"
    )
    .is_err());
    add(
        &mut d,
        "payroll",
        json!({"employeeId":employee["id"],"periodStart":"2026-12-01","periodEnd":"2026-12-02","date":"2026-12-03","amount":1000,"note":"Approved two days"}),
    );
    assert!(apply(&mut d,"payroll",&json!({"employeeId":employee["id"],"periodStart":"2026-12-02","periodEnd":"2026-12-04","date":"2026-12-04","amount":500,"note":"Overlap"}),"tester").is_err());
    add(
        &mut d,
        "expenses",
        json!({"date":"2026-12-03","category":"Fuel","description":"Generator","amount":200}),
    );
    add(
        &mut d,
        "assets",
        json!({"name":"Pump","serial":"P1","category":"Equipment","date":"2026-12-03","amount":2000}),
    );
    let cash = rows(&d, "journal")
        .iter()
        .filter(|r| r["account"] == "Cash / bank")
        .map(|r| r["debitPaise"].as_i64().unwrap() - r["creditPaise"].as_i64().unwrap())
        .sum::<i64>();
    assert_eq!(cash, 680000);
    assert_eq!(
        rows(&d, "journal")
            .iter()
            .map(|r| r["debitPaise"].as_i64().unwrap() - r["creditPaise"].as_i64().unwrap())
            .sum::<i64>(),
        0
    );
}
#[test]
fn receipts_cannot_exceed_sales_and_full_harvest_closes_batch() {
    let (mut d, _, _, b) = fixture();
    let customer = add(
        &mut d,
        "customers",
        json!({"name":"Customer","contact":"123"}),
    );
    let harvest = add(
        &mut d,
        "harvests",
        json!({"batchId":b,"date":"2026-12-04","count":1000,"weight":200}),
    );
    assert_eq!(d["batches"][0]["closed"], true);
    let sale = add(
        &mut d,
        "sales",
        json!({"customerId":customer["id"],"harvestId":harvest["id"],"date":"2026-12-04","weight":200,"unitPrice":100,"reference":"SALE1"}),
    );
    add(
        &mut d,
        "receipts",
        json!({"saleId":sale["id"],"date":"2026-12-04","amount":20000}),
    );
    assert!(apply(
        &mut d,
        "receipts",
        &json!({"saleId":sale["id"],"date":"2026-12-04","amount":1}),
        "tester"
    )
    .is_err());
}
#[test]
fn purchase_reversal_requires_payment_and_stock_dependencies_to_be_resolved() {
    let (mut d, _, item, batch) = fixture();
    let supplier = add(
        &mut d,
        "suppliers",
        json!({"name":"Supplier","contact":"123"}),
    );
    let purchase = add(
        &mut d,
        "purchases",
        json!({"supplierId":supplier["id"],"itemId":item,"date":"2026-12-02","quantity":10,"unitCost":60,"reference":"BILL-R"}),
    );
    let payment = add(
        &mut d,
        "payments",
        json!({"purchaseId":purchase["id"],"date":"2026-12-02","amount":600}),
    );
    let before = d.clone();
    assert!(reverse_financial(
        &mut d,
        "purchases",
        purchase["id"].as_str().unwrap(),
        "2026-12-03",
        "Correction",
        "tester"
    )
    .is_err());
    assert_eq!(d, before);
    reverse_financial(
        &mut d,
        "payments",
        payment["id"].as_str().unwrap(),
        "2026-12-03",
        "Wrong payment",
        "tester",
    )
    .unwrap();
    reverse_financial(
        &mut d,
        "purchases",
        purchase["id"].as_str().unwrap(),
        "2026-12-03",
        "Wrong bill",
        "tester",
    )
    .unwrap();
    assert_eq!(d["inventory"][0]["quantity"], json!(100.0));
    assert_eq!(d["inventory"][0]["valuePaise"], json!(500000));
    let purchase = add(
        &mut d,
        "purchases",
        json!({"supplierId":supplier["id"],"itemId":item,"date":"2026-12-03","quantity":10,"unitCost":60,"reference":"BILL-R2"}),
    );
    add(
        &mut d,
        "feed",
        json!({"itemId":item,"batchId":batch,"date":"2026-12-03","quantity":1}),
    );
    assert!(reverse_financial(
        &mut d,
        "purchases",
        purchase["id"].as_str().unwrap(),
        "2026-12-04",
        "Consumed stock",
        "tester"
    )
    .is_err());
}
#[test]
fn reversing_receipt_and_sale_restores_unsold_harvest_without_erasing_history() {
    let (mut d, _, _, batch) = fixture();
    let customer = add(&mut d, "customers", json!({"name":"Buyer","contact":"123"}));
    let harvest = add(
        &mut d,
        "harvests",
        json!({"batchId":batch,"date":"2026-12-02","count":100,"weight":20}),
    );
    let sale = add(
        &mut d,
        "sales",
        json!({"customerId":customer["id"],"harvestId":harvest["id"],"date":"2026-12-02","weight":20,"unitPrice":100,"reference":"SALE-R"}),
    );
    let receipt = add(
        &mut d,
        "receipts",
        json!({"saleId":sale["id"],"date":"2026-12-02","amount":2000}),
    );
    assert!(reverse_financial(
        &mut d,
        "sales",
        sale["id"].as_str().unwrap(),
        "2026-12-03",
        "Wrong invoice",
        "tester"
    )
    .is_err());
    reverse_financial(
        &mut d,
        "receipts",
        receipt["id"].as_str().unwrap(),
        "2026-12-03",
        "Wrong receipt",
        "tester",
    )
    .unwrap();
    reverse_financial(
        &mut d,
        "sales",
        sale["id"].as_str().unwrap(),
        "2026-12-03",
        "Wrong invoice",
        "tester",
    )
    .unwrap();
    assert_eq!(
        sum(
            &d,
            "sales",
            "harvestId",
            harvest["id"].as_str().unwrap(),
            "weight"
        ),
        0.0
    );
    assert_eq!(rows(&d, "sales").len(), 1);
    assert_eq!(rows(&d, "receipts").len(), 1);
    assert!(rows(&d, "sales")[0]["reversed"].as_bool().unwrap());
}
#[test]
fn purchase_order_matching_prevents_over_receipt_and_wrong_price() {
    let (mut d, _, item, _) = fixture();
    let supplier = add(
        &mut d,
        "suppliers",
        json!({"name":"Supplier","contact":"123"}),
    );
    let po = add(
        &mut d,
        "purchaseOrders",
        json!({"supplierId":supplier["id"],"itemId":item,"date":"2026-12-01","deliveryDate":"2026-12-05","quantity":10,"unitCost":60,"reference":"PO1"}),
    );
    let payload = json!({"purchaseOrderId":po["id"],"supplierId":supplier["id"],"itemId":item,"date":"2026-12-02","dueDate":"2026-12-20","quantity":6,"unitCost":60,"reference":"B1"});
    add(&mut d, "purchases", payload.clone());
    let mut over = payload.clone();
    over["quantity"] = json!(5);
    over["reference"] = json!("B2");
    assert!(apply(&mut d, "purchases", &over, "tester").is_err());
    over["quantity"] = json!(4);
    over["unitCost"] = json!(61);
    assert!(apply(&mut d, "purchases", &over, "tester").is_err());
    over["unitCost"] = json!(60);
    add(&mut d, "purchases", over);
    assert_eq!(
        sum(
            &d,
            "purchases",
            "purchaseOrderId",
            po["id"].as_str().unwrap(),
            "quantity"
        ),
        10.0
    );
}
#[test]
fn sales_orders_bound_fulfilment_and_product_matching() {
    let (mut d, _, _, batch) = fixture();
    let customer = add(&mut d, "customers", json!({"name":"Buyer","contact":"123"}));
    let so = add(
        &mut d,
        "salesOrders",
        json!({"customerId":customer["id"],"species":"Rohu","date":"2026-12-01","deliveryDate":"2026-12-05","weight":10,"unitPrice":100,"reference":"SO1"}),
    );
    let h = add(
        &mut d,
        "harvests",
        json!({"batchId":batch,"date":"2026-12-02","count":100,"weight":20}),
    );
    let sale = json!({"salesOrderId":so["id"],"customerId":customer["id"],"harvestId":h["id"],"date":"2026-12-02","weight":10,"unitPrice":100,"reference":"I1"});
    add(&mut d, "sales", sale.clone());
    let mut over = sale.clone();
    over["reference"] = json!("I2");
    over["weight"] = json!(1);
    assert!(apply(&mut d, "sales", &over, "tester").is_err());
}
#[test]
fn approved_expense_budgets_and_amendments_enforce_available_limit() {
    let mut d = doc();
    let b = add(
        &mut d,
        "budgets",
        json!({"date":"2026-12-01","category":"Fuel","amount":100,"description":"Monthly fuel limit"}),
    );
    add(
        &mut d,
        "expenses",
        json!({"date":"2026-12-02","category":"Fuel","amount":60,"description":"Generator"}),
    );
    let expense = json!({"date":"2026-12-03","category":"Fuel","amount":41,"description":"Fuel"});
    let before = d.clone();
    assert!(apply(&mut d, "expenses", &expense, "tester").is_err());
    assert_eq!(d, before);
    assert!(apply(
        &mut d,
        "budgetAmendments",
        &json!({"budgetId":b["id"],"date":"2026-12-03","amount":59,"reason":"Too low"}),
        "tester"
    )
    .is_err());
    add(
        &mut d,
        "budgetAmendments",
        json!({"budgetId":b["id"],"date":"2026-12-03","amount":150,"reason":"Approved increase"}),
    );
    add(&mut d, "expenses", expense);
}
#[test]
fn unused_orders_can_be_reversed_without_touching_the_ledger() {
    let (mut d, _, item, _) = fixture();
    let supplier = add(
        &mut d,
        "suppliers",
        json!({"name":"Supplier","contact":"123"}),
    );
    let po = add(
        &mut d,
        "purchaseOrders",
        json!({"supplierId":supplier["id"],"itemId":item,"date":"2026-12-01","deliveryDate":"2026-12-05","quantity":10,"unitCost":60,"reference":"PO-CANCEL"}),
    );
    let journal = d["journal"].clone();
    reverse_financial(
        &mut d,
        "purchaseOrders",
        po["id"].as_str().unwrap(),
        "2026-12-02",
        "Cancelled order",
        "tester",
    )
    .unwrap();
    assert_eq!(d["journal"], journal);
    assert_eq!(d["purchaseOrders"][0]["reversed"], true);
}
#[test]
fn bank_matching_rejects_amounts_and_duplicate_clearing() {
    let mut d = doc();
    let bank = add(
        &mut d,
        "bankAccounts",
        json!({"date":"2020-01-01","name":"Operating","bankName":"Example Bank","lastFour":"1234","statementOpening":0}),
    );
    let funding = add(
        &mut d,
        "funds",
        json!({"date":"2020-01-01","description":"Capital","amount":1000,"bankAccountId":bank["id"]}),
    );
    let line = rows(&d, "journal")
        .iter()
        .find(|r| r["sourceId"] == funding["id"] && r["debitPaise"] == 100000)
        .unwrap()["id"]
        .clone();
    let statement = add(
        &mut d,
        "bankStatements",
        json!({"date":"2020-01-02","bankAccountId":bank["id"],"direction":"Credit","amount":1000,"reference":"TX-1"}),
    );
    let payload = json!({"date":"2020-01-02","bankAccountId":bank["id"],"statementId":statement["id"],"journalLineId":line,"reason":"Matched bank reference"});
    add(&mut d, "bankReconciliations", payload.clone());
    assert!(apply(&mut d, "bankReconciliations", &payload, "tester").is_err());
    assert_eq!(bank["ledgerAccount"], "Bank / Operating");
}
#[test]
fn depreciation_allocates_exact_cost_and_never_below_salvage() {
    let mut d = doc();
    let asset = add(
        &mut d,
        "assets",
        json!({"date":"2020-01-01","name":"Pump","category":"Equipment","serial":"P-1","amount":1000.01}),
    );
    let schedule = add(
        &mut d,
        "depreciationSchedules",
        json!({"date":"2020-01-01","assetId":asset["id"],"lifeMonths":3,"salvage":100}),
    );
    for date in ["2020-01-31", "2020-02-29", "2020-03-31"] {
        add(
            &mut d,
            "depreciationEntries",
            json!({"date":date,"scheduleId":schedule["id"]}),
        );
    }
    assert_eq!(
        sum(
            &d,
            "depreciationEntries",
            "assetId",
            asset["id"].as_str().unwrap(),
            "amountPaise"
        ),
        90001.0
    );
    assert!(apply(
        &mut d,
        "depreciationEntries",
        &json!({"date":"2020-04-30","scheduleId":schedule["id"]}),
        "tester"
    )
    .is_err());
}
#[test]
fn custom_journals_cannot_bypass_control_accounts() {
    let mut d = doc();
    ensure_masters(&mut d);
    let inventory = rows(&d, "accounts")
        .iter()
        .find(|a| a["name"] == "Inventory")
        .unwrap()["id"]
        .clone();
    let equity = rows(&d, "accounts")
        .iter()
        .find(|a| a["name"] == "Opening equity")
        .unwrap()["id"]
        .clone();
    assert!(apply(&mut d,"journalAdjustments",&json!({"date":"2020-01-01","debitAccountId":inventory,"creditAccountId":equity,"amount":100,"reason":"Bypass"}),"tester").is_err());
}
#[test]
fn paid_customer_returns_create_credit_then_refund_without_double_settlement() {
    let (mut d, _, _, batch) = fixture();
    let customer = add(&mut d, "customers", json!({"name":"Buyer","contact":"123"}));
    let harvest = add(
        &mut d,
        "harvests",
        json!({"batchId":batch,"date":"2026-12-02","count":100,"weight":20}),
    );
    let sale = add(
        &mut d,
        "sales",
        json!({"customerId":customer["id"],"harvestId":harvest["id"],"date":"2026-12-02","weight":20,"unitPrice":100,"reference":"CREDIT-SALE"}),
    );
    add(
        &mut d,
        "receipts",
        json!({"saleId":sale["id"],"date":"2026-12-02","amount":2000}),
    );
    let credit = add(
        &mut d,
        "customerCreditNotes",
        json!({"saleId":sale["id"],"date":"2026-12-03","type":"Return","weight":5,"disposition":"Restock","inspectionReference":"QC-1","reason":"Accepted return","reference":"CN-1"}),
    );
    assert_eq!(
        document_balance(&d, "sales", sale["id"].as_str().unwrap()).unwrap(),
        -50000
    );
    assert_eq!(
        finance::returned_weight(&d, harvest["id"].as_str().unwrap()),
        5.0
    );
    add(
        &mut d,
        "customerRefunds",
        json!({"creditNoteId":credit["id"],"date":"2026-12-03","amount":500,"reference":"REFUND-1"}),
    );
    assert_eq!(
        document_balance(&d, "sales", sale["id"].as_str().unwrap()).unwrap(),
        0
    );
    assert!(apply(&mut d,"customerRefunds",&json!({"creditNoteId":credit["id"],"date":"2026-12-03","amount":1,"reference":"REFUND-OVER"}),"tester").is_err());
    assert!(reverse_financial(
        &mut d,
        "customerCreditNotes",
        credit["id"].as_str().unwrap(),
        "2026-12-04",
        "Wrong credit",
        "tester"
    )
    .is_err());
}
#[test]
fn supplier_returns_preserve_stock_value_and_clear_refund_credit() {
    let (mut d, _, item, _) = fixture();
    let supplier = add(
        &mut d,
        "suppliers",
        json!({"name":"Supplier","contact":"123"}),
    );
    let purchase = add(
        &mut d,
        "purchases",
        json!({"supplierId":supplier["id"],"itemId":item,"date":"2026-12-02","quantity":10,"unitCost":60,"reference":"RETURN-BILL"}),
    );
    add(
        &mut d,
        "payments",
        json!({"purchaseId":purchase["id"],"date":"2026-12-02","amount":600}),
    );
    let note = add(
        &mut d,
        "supplierDebitNotes",
        json!({"purchaseId":purchase["id"],"date":"2026-12-03","type":"Return","quantity":5,"reason":"Damaged bags","reference":"DN-1"}),
    );
    assert_eq!(
        document_balance(&d, "purchases", purchase["id"].as_str().unwrap()).unwrap(),
        -30000
    );
    add(
        &mut d,
        "supplierRefunds",
        json!({"debitNoteId":note["id"],"date":"2026-12-04","amount":300,"reference":"SR-1"}),
    );
    assert_eq!(
        document_balance(&d, "purchases", purchase["id"].as_str().unwrap()).unwrap(),
        0
    );
    assert_eq!(
        rows(&d, "journal")
            .iter()
            .map(|j| j["debitPaise"].as_i64().unwrap() - j["creditPaise"].as_i64().unwrap())
            .sum::<i64>(),
        0
    );
}
#[test]
fn accrued_payroll_settles_components_without_duplicate_expense() {
    let mut d = doc();
    let e = add(
        &mut d,
        "employees",
        json!({"name":"Payroll Employee","jobTitle":"Operator","contact":"internal","dailyRate":100}),
    );
    let payload = json!({"date":"2020-01-31","employeeId":e["id"],"periodStart":"2020-01-01","periodEnd":"2020-01-31","basic":1000,"allowance":100,"deduction":100,"employerContribution":50,"deductionReference":"Reviewed payroll calculation","note":"January accrual"});
    let run = add(&mut d, "payrollRuns", payload.clone());
    assert_eq!(run["netPaise"], 100000);
    assert_eq!(run["amountPaise"], 115000);
    assert!(apply(&mut d, "payrollRuns", &payload, "tester").is_err());
    assert!(apply(&mut d,"payroll",&json!({"date":"2020-01-31","employeeId":e["id"],"periodStart":"2020-01-01","periodEnd":"2020-01-31","amount":1000,"note":"Duplicate"}),"tester").is_err());
    let payment = add(
        &mut d,
        "payrollSettlements",
        json!({"date":"2020-02-01","runId":run["id"],"amount":600,"reference":"NET-1"}),
    );
    let before = d.clone();
    assert!(apply(
        &mut d,
        "payrollSettlements",
        &json!({"date":"2020-02-01","runId":run["id"],"amount":401,"reference":"NET-2"}),
        "tester"
    )
    .is_err());
    assert_eq!(d, before);
    assert!(reverse_financial(
        &mut d,
        "payrollRuns",
        run["id"].as_str().unwrap(),
        "2020-02-01",
        "Correction",
        "tester"
    )
    .is_err());
    add(
        &mut d,
        "payrollSettlements",
        json!({"date":"2020-02-01","runId":run["id"],"amount":400,"reference":"NET-2"}),
    );
    add(
        &mut d,
        "payrollRemittances",
        json!({"date":"2020-02-01","runId":run["id"],"component":"Employee deductions","amount":100,"reference":"DED-1"}),
    );
    add(
        &mut d,
        "payrollRemittances",
        json!({"date":"2020-02-01","runId":run["id"],"component":"Employer contributions","amount":50,"reference":"EMP-1"}),
    );
    for account in [
        "Wages payable",
        "Payroll deductions payable",
        "Employer contributions payable",
    ] {
        let balance = rows(&d, "journal")
            .iter()
            .filter(|j| j["account"] == account)
            .map(|j| j["debitPaise"].as_i64().unwrap() - j["creditPaise"].as_i64().unwrap())
            .sum::<i64>();
        assert_eq!(balance, 0);
    }
    let expense = rows(&d, "journal")
        .iter()
        .filter(|j| j["account"] == "Wages expense")
        .map(|j| j["debitPaise"].as_i64().unwrap())
        .sum::<i64>();
    assert_eq!(expense, 110000);
    reverse_financial(
        &mut d,
        "payrollSettlements",
        payment["id"].as_str().unwrap(),
        "2020-02-01",
        "Bank rejected payment",
        "tester",
    )
    .unwrap();
    let balance = rows(&d, "journal")
        .iter()
        .map(|j| j["debitPaise"].as_i64().unwrap() - j["creditPaise"].as_i64().unwrap())
        .sum::<i64>();
    assert_eq!(balance, 0);
}
#[test]
fn invalid_payroll_deductions_leave_no_accrual() {
    let mut d = doc();
    let e = add(
        &mut d,
        "employees",
        json!({"name":"Employee","jobTitle":"Operator","contact":"internal","dailyRate":100}),
    );
    let before = d.clone();
    assert!(apply(&mut d,"payrollRuns",&json!({"date":"2020-01-31","employeeId":e["id"],"periodStart":"2020-01-01","periodEnd":"2020-01-31","basic":100,"allowance":0,"deduction":101,"employerContribution":0,"deductionReference":"Policy","note":"Invalid"}),"tester").is_err());
    assert_eq!(d, before);
}
#[test]
fn partial_water_measurements_preserve_unknowns_and_validate_bounds() {
    let (mut d, pond, _, _) = fixture();
    let r = add(
        &mut d,
        "readings",
        json!({"pondId":pond,"date":"2020-01-01","temperature":22.5,"turbidity":0,"orp":-50}),
    );
    assert_eq!(r["turbidity"], 0.);
    assert!(r["oxygen"].is_null());
    assert_eq!(r["orp"], -50.);
    let before = d.clone();
    for payload in [
        json!({"pondId":pond,"date":"2020-01-01"}),
        json!({"pondId":pond,"date":"2020-01-01","turbidity":-1}),
        json!({"pondId":pond,"date":"2020-01-01","ph":15}),
        json!({"pondId":pond,"date":"2020-01-01","temperature":20,"measuredAt":"2020-01-02T00:00:00Z"}),
    ] {
        assert!(apply(&mut d, "readings", &payload, "tester").is_err());
        assert_eq!(d, before);
    }
    assert!(apply(&mut d,"monitoringProfiles",&json!({"date":"2020-01-01","pondId":pond,"staleMinutes":60,"temperatureMin":30,"temperatureMax":20,"reason":"Invalid range"}),"tester").is_err());
    assert_eq!(d, before);
    add(
        &mut d,
        "monitoringProfiles",
        json!({"date":"2020-01-01","pondId":pond,"staleMinutes":60,"turbidityMax":20,"reason":"Reviewed pond targets"}),
    );
}
#[test]
fn fish_estimates_do_not_change_stock_and_require_valid_provenance() {
    let (mut d, pond, _, batch) = fixture();
    let before = live_count(&d, &batch);
    let payload = json!({"date":"2026-12-01","pondId":pond,"batchId":batch,"method":"Camera estimate","estimatedCount":25,"confidence":80,"depth":1.5,"zone":"North camera","appetite":"Not assessed","behaviour":"Normal","signs":"No visible lesion in this sample","evidenceReference":"frame-001"});
    let r = add(&mut d, "fishObservations", payload.clone());
    assert_eq!(r["estimatedCount"], 25.);
    assert_eq!(live_count(&d, &batch), before);
    let mut invalid = payload.clone();
    invalid["confidence"] = json!(101);
    assert!(apply(&mut d, "fishObservations", &invalid, "tester").is_err());
    invalid = payload;
    invalid["confidence"] = Value::Null;
    assert!(apply(&mut d, "fishObservations", &invalid, "tester").is_err());
    let other = add(
        &mut d,
        "ponds",
        json!({"name":"Other pond","species":"Rohu","area":1,"oxygenMin":5}),
    );
    invalid["confidence"] = json!(80);
    invalid["pondId"] = other["id"].clone();
    assert!(apply(&mut d, "fishObservations", &invalid, "tester").is_err());
}
#[test]
fn harvest_plans_cap_expected_output_to_remaining_live_fish() {
    let (mut d, _, _, batch) = fixture();
    let p = add(
        &mut d,
        "speciesPlans",
        json!({"date":"2026-12-01","batchId":batch,"seedSource":"Demo hatchery lot","stage":"Grow-out","targetDate":"2027-03-01","targetWeight":1000,"downsideWeight":700,"expectedSurvival":90,"downsideSurvival":80,"saleBasis":"Per kg","expectedPrice":200,"downsidePrice":150,"budget":50000,"marketNotes":"Illustrative buyer assumptions"}),
    );
    let before = harvest_outlooks(&d).unwrap();
    assert_eq!(before[0]["expectedKg"], 900.);
    assert_eq!(before[0]["downsideKg"], 560.);
    add(
        &mut d,
        "harvests",
        json!({"date":"2026-12-02","batchId":batch,"count":100,"weight":80}),
    );
    add(
        &mut d,
        "mortality",
        json!({"date":"2026-12-03","batchId":batch,"count":200,"reason":"Test known losses"}),
    );
    let result = harvest_outlooks(&d).unwrap();
    assert_eq!(result[0]["expectedCount"], 700.);
    assert_eq!(result[0]["survivalCapApplied"], true);
    assert_eq!(result[0]["expectedKg"], 700.);
    assert_eq!(result[0]["downsideKg"], 490.);
    assert_eq!(result[0]["harvestedKg"], 80.);
    assert_eq!(result[0]["expectedGrossPaise"], 14000000);
    assert!(result[0]["plannedMarginPaise"].is_null());
    assert_eq!(result[0]["planId"], p["id"]);
}
#[test]
fn invalid_fish_plan_assumptions_are_atomic() {
    let (mut d, _, _, batch) = fixture();
    let before = d.clone();
    let base = json!({"date":"2026-12-01","batchId":batch,"seedSource":"Demo hatchery","stage":"Fingerlings","targetDate":"2027-01-01","targetWeight":80,"downsideWeight":50,"expectedSurvival":90,"downsideSurvival":80,"saleBasis":"Per fish","expectedPrice":4,"downsidePrice":3,"marketNotes":"Fingerling buyer"});
    for (key, value) in [
        ("downsideSurvival", json!(95)),
        ("downsideWeight", json!(100)),
        ("downsidePrice", json!(5)),
        ("targetDate", json!("2026-11-01")),
    ] {
        let mut bad = base.clone();
        bad[key] = value;
        assert!(apply(&mut d, "speciesPlans", &bad, "tester").is_err());
        assert_eq!(d, before);
    }
    add(&mut d, "speciesPlans", base);
    assert_eq!(
        harvest_outlooks(&d).unwrap()[0]["expectedGrossPaise"],
        360000
    );
}


#[test]
fn procurement_three_way_receipt_invoice_and_reversal_are_independent() {
    let (mut d, _, item, _) = fixture();
    let supplier=add(&mut d,"suppliers",json!({"name":"Three way supplier","contact":"9000000000","address":"Bhopal"}));
    let req=add(&mut d,"purchaseRequisitions",json!({"date":"2026-12-01","itemId":item,"quantity":20,"requiredDate":"2026-12-05","reference":"REQ-1","reason":"Feed replenishment"}));
    let order=add(&mut d,"purchaseOrders",json!({"date":"2026-12-01","supplierId":supplier["id"],"itemId":item,"quantity":20,"unitCost":50,"deliveryDate":"2026-12-05","reference":"PO-3WAY","requisitionId":req["id"]}));
    let grn=add(&mut d,"goodsReceipts",json!({"date":"2026-12-02","purchaseOrderId":order["id"],"quantity":12,"reference":"GRN-1"}));
    assert_eq!(d["inventory"][0]["quantity"],json!(112.0));
    let bill=json!({"date":"2026-12-03","dueDate":"2026-12-10","purchaseOrderId":order["id"],"goodsReceiptId":grn["id"],"supplierId":supplier["id"],"itemId":item,"quantity":8,"unitCost":50,"reference":"BILL-1"});
    let posted=add(&mut d,"purchases",bill.clone());
    assert_eq!(d["inventory"][0]["quantity"],json!(112.0),"invoice must not receive stock twice");
    let mut bad=bill.clone();bad["reference"]=json!("BILL-2");bad["quantity"]=json!(5);
    let before=d.clone();assert!(apply(&mut d,"purchases",&bad,"tester").is_err());assert_eq!(d,before);
    assert!(reverse_financial(&mut d,"goodsReceipts",grn["id"].as_str().unwrap(),"2026-12-04","test","tester").is_err());
    reverse_financial(&mut d,"purchases",posted["id"].as_str().unwrap(),"2026-12-04","test","tester").unwrap();
    assert_eq!(d["inventory"][0]["quantity"],json!(112.0));
    reverse_financial(&mut d,"goodsReceipts",grn["id"].as_str().unwrap(),"2026-12-04","test","tester").unwrap();
    assert_eq!(d["inventory"][0]["quantity"],json!(100.0));
    assert_eq!(rows(&d,"journal").iter().map(|r|r["debitPaise"].as_i64().unwrap()-r["creditPaise"].as_i64().unwrap()).sum::<i64>(),0);
}

#[test]
fn procurement_receipts_reject_overdelivery_and_requisition_overcommitment() {
    let (mut d,_,item,_)=fixture();
    let supplier=add(&mut d,"suppliers",json!({"name":"Supplier bounds","contact":"9000000000","address":"Bhopal"}));
    let req=add(&mut d,"purchaseRequisitions",json!({"date":"2026-12-01","itemId":item,"quantity":10,"requiredDate":"2026-12-05","reference":"REQ-B","reason":"Stock"}));
    let order=json!({"date":"2026-12-01","supplierId":supplier["id"],"itemId":item,"quantity":10,"unitCost":50,"deliveryDate":"2026-12-05","reference":"PO-B","requisitionId":req["id"]});
    let po=add(&mut d,"purchaseOrders",order.clone());
    let mut other=order;other["reference"]=json!("PO-C");let before=d.clone();assert!(apply(&mut d,"purchaseOrders",&other,"tester").is_err());assert_eq!(d,before);
    let payload=json!({"date":"2026-12-02","purchaseOrderId":po["id"],"quantity":11,"reference":"GRN-B"});
    assert!(apply(&mut d,"goodsReceipts",&payload,"tester").is_err());assert_eq!(d,before);
}



#[test]
fn fulfilment_reservations_protect_stock_and_dispatch_delivery_are_bounded() {
    let (mut d,_,_,batch)=fixture();
    let customer=add(&mut d,"customers",json!({"name":"Buyer logistics","contact":"123"}));
    let harvest=add(&mut d,"harvests",json!({"date":"2026-12-02","batchId":batch,"count":100,"weight":40}));
    let order=add(&mut d,"salesOrders",json!({"date":"2026-12-02","customerId":customer["id"],"species":"Rohu","weight":30,"unitPrice":100,"deliveryDate":"2026-12-05","reference":"SO-LOG"}));
    let reservation=add(&mut d,"salesReservations",json!({"date":"2026-12-02","salesOrderId":order["id"],"harvestId":harvest["id"],"weight":30,"reference":"RES-1"}));
    let other=add(&mut d,"salesOrders",json!({"date":"2026-12-02","customerId":customer["id"],"species":"Rohu","weight":30,"unitPrice":100,"deliveryDate":"2026-12-05","reference":"SO-OTHER"}));
    let invoice=json!({"date":"2026-12-03","customerId":customer["id"],"harvestId":harvest["id"],"salesOrderId":order["id"],"weight":20,"unitPrice":100,"reference":"INV-LOG"});
    let mut steal=invoice.clone();steal["salesOrderId"]=other["id"].clone();let before=d.clone();assert!(apply(&mut d,"sales",&steal,"tester").is_err());assert_eq!(d,before);
    let sale=add(&mut d,"sales",invoice);
    assert!(reverse_financial(&mut d,"salesReservations",reservation["id"].as_str().unwrap(),"2026-12-04","test","tester").is_err());
    let mut held=d.clone();
    add(&mut held,"catchControls",json!({"harvestId":harvest["id"],"actorId":1,
        "status":"Held","note":"Inspect shipment"}));
    let shipment=json!({"date":"2026-12-03","saleId":sale["id"],"weight":12,
        "reference":"HOLD-DSP","vehicle":"MP-DEMO","destination":"Buyer gate"});
    let allocation=json!({"date":"2026-12-03","salesOrderId":order["id"],
        "harvestId":harvest["id"],"weight":1,"reference":"HOLD-RES"});
    for (kind,request) in [("dispatches",shipment),("salesReservations",allocation)] {
        assert!(apply(&mut held,kind,&request,"tester").unwrap_err().contains("on hold"));
    }
    let dispatch=add(&mut d,"dispatches",json!({"date":"2026-12-03","saleId":sale["id"],"weight":12,"reference":"DSP-1","vehicle":"MP-DEMO","destination":"Buyer gate"}));
    let payload=json!({"date":"2026-12-04","dispatchId":dispatch["id"],"weight":10,"reference":"POD-1","receivedBy":"Demo recipient"});
    add(&mut d,"deliveries",payload.clone());
    let mut over=payload;over["reference"]=json!("POD-2");over["weight"]=json!(3);let before=d.clone();assert!(apply(&mut d,"deliveries",&over,"tester").is_err());assert_eq!(d,before);
    assert!(reverse_financial(&mut d,"dispatches",dispatch["id"].as_str().unwrap(),"2026-12-04","test","tester").is_err());
    assert!(reverse_financial(&mut d,"sales",sale["id"].as_str().unwrap(),"2026-12-04","test","tester").is_err());
}


#[test]
fn procurement_partial_invoices_clear_exact_receipt_value_without_rounding_drift() {
    let(mut d,_,item,_)=fixture();
    let supplier=add(&mut d,"suppliers",json!({"name":"Rounding vendor","contact":"123"}));
    let order=add(&mut d,"purchaseOrders",json!({"date":"2026-12-01","supplierId":supplier["id"],"itemId":item,"quantity":3,"unitCost":0.01,"deliveryDate":"2026-12-05","reference":"PO-ROUND"}));
    let grn=add(&mut d,"goodsReceipts",json!({"date":"2026-12-02","purchaseOrderId":order["id"],"quantity":3,"reference":"GRN-ROUND"}));
    for (qty,reference) in [(1.5,"INV-ROUND-1"),(1.5,"INV-ROUND-2")] {
      add(&mut d,"purchases",json!({"date":"2026-12-03","goodsReceiptId":grn["id"],"purchaseOrderId":order["id"],"supplierId":supplier["id"],"itemId":item,"quantity":qty,"unitCost":0.01,"reference":reference}));
    }
    let residual:i64=rows(&d,"journal").iter().filter(|r|r["account"]=="Goods received not invoiced").map(|r|r["debitPaise"].as_i64().unwrap()-r["creditPaise"].as_i64().unwrap()).sum();
    assert_eq!(residual,0,"all invoiced receipt value must clear exactly");
}


#[test]
fn scoped_cost_budgets_enforce_all_applicable_limits_and_preserve_stock_on_failure() {
    let (mut d,_,item,batch)=fixture();
    let centre=add(&mut d,"costCentres",json!({"date":"2026-12-01","code":"GROW","name":"Grow-out","description":"Food fish production","status":"Active"}));
    let project=add(&mut d,"projects",json!({"date":"2026-12-01","code":"ROHU26","name":"Rohu December cycle","costCentreId":centre["id"],"description":"Cycle costs","status":"Active"}));
    let budget=add(&mut d,"budgets",json!({"date":"2026-12-01","category":"All costs","amount":100,"description":"Centre ceiling","costCentreId":centre["id"]}));
    add(&mut d,"budgets",json!({"date":"2026-12-01","category":"Feed","amount":70,"description":"Project feed ceiling","projectId":project["id"]}));
    add(&mut d,"feed",json!({"date":"2026-12-02","batchId":batch,"itemId":item,"quantity":1,"projectId":project["id"]}));
    assert_eq!(d["feed"][0]["costCentreId"],centre["id"]);
    add(&mut d,"expenses",json!({"date":"2026-12-02","category":"Fuel","amount":20,"description":"Generator","projectId":project["id"]}));
    let before=d.clone();
    assert!(apply(&mut d,"feed",&json!({"date":"2026-12-03","batchId":batch,"itemId":item,"quantity":1,"projectId":project["id"]}),"tester").is_err());assert_eq!(d,before);
    assert!(apply(&mut d,"expenses",&json!({"date":"2026-12-03","category":"Fuel","amount":31,"description":"Over limit","projectId":project["id"]}),"tester").is_err());assert_eq!(d,before);
    assert!(apply(&mut d,"budgetAmendments",&json!({"date":"2026-12-03","budgetId":budget["id"],"amount":69,"reason":"Below actual costs"}),"tester").is_err());assert_eq!(d,before);
    let foreign=json!({"date":"2026-12-03","category":"Fuel","amount":1,"description":"Invalid farm project","projectId":"foreign-project"});
    assert!(apply(&mut d,"expenses",&foreign,"tester").is_err());assert_eq!(d,before);
}


#[test]
fn payroll_rule_calculation_applies_caps_and_preserves_exact_component_totals() {
    let mut d=doc();
    let employee=add(&mut d,"employees",json!({"name":"Rules employee","jobTitle":"Technician","contact":"123","dailyRate":100}));
    let set=add(&mut d,"payrollRuleSets",json!({"date":"2020-01-01","name":"Approved demonstration schedule","effectiveFrom":"2020-01-01","effectiveTo":"2020-12-31","reference":"DEMO configuration, not statutory advice","rounding":"Paise"}));
    for (code,component,basis,rate,fixed,cap,method) in [("D1","Employee deduction","Basic",10.,0.,800.,"Percent"),("D2","Employee deduction","Gross",2.,0.,0.,"Percent"),("E1","Employer contribution","Basic",5.,0.,800.,"Percent"),("D3","Employee deduction","Gross",0.,10.,0.,"Fixed")] {
        add(&mut d,"payrollRules",json!({"date":"2020-01-01","ruleSetId":set["id"],"code":code,"name":code,"component":component,"basis":basis,"method":method,"rate":rate,"fixedAmount":fixed,"baseCeiling":cap,"lower":0,"upper":null,"sequence":1,"rounding":"Paise","reference":"Reviewed demonstration rule"}));
    }
    let run=add(&mut d,"payrollRuns",json!({"date":"2020-01-31","employeeId":employee["id"],"periodStart":"2020-01-01","periodEnd":"2020-01-31","basic":1000,"allowance":200,"deduction":0,"employerContribution":0,"ruleSetId":set["id"],"deductionReference":"Reviewed rule set","note":"Rule-calculated pay"}));
    assert_eq!(run["grossPaise"],120000);assert_eq!(run["deductionPaise"],11400);assert_eq!(run["netPaise"],108600);assert_eq!(run["employerContributionPaise"],4000);
    assert_eq!(run["calculationSnapshot"]["components"].as_array().unwrap().len(),4);
    assert_eq!(rows(&d,"journal").iter().map(|j|j["debitPaise"].as_i64().unwrap()-j["creditPaise"].as_i64().unwrap()).sum::<i64>(),0);
}

#[test]
fn annual_payroll_schedule_supports_slabs_adjustments_and_remaining_period_withholding() {
    let mut d=doc();let employee=add(&mut d,"employees",json!({"name":"Annual schedule employee","jobTitle":"Accounts","contact":"123","dailyRate":100}));
    let set=add(&mut d,"payrollRuleSets",json!({"date":"2020-01-01","name":"Annual DEMO schedule","effectiveFrom":"2020-01-01","effectiveTo":"2020-12-31","reference":"DEMO reviewed schedule","rounding":"Paise"}));
    for (code,method,lower,upper,rate,sequence) in [("ANNUAL","Annual slab",0.,Some(12000.),0.,0),("ANNUAL","Annual slab",12000.,None,10.,0),("CESS-DEMO","Annual tax percent",0.,None,4.,10)] {
        add(&mut d,"payrollRules",json!({"date":"2020-01-01","ruleSetId":set["id"],"code":code,"name":code,"component":"Employee deduction","basis":"Annual projection","method":method,"rate":rate,"fixedAmount":0,"baseCeiling":0,"lower":lower,"upper":upper,"sequence":sequence,"rounding":"Paise","reference":"Demonstration policy"}));
    }
    let run=add(&mut d,"payrollRuns",json!({"date":"2020-01-31","employeeId":employee["id"],"periodStart":"2020-01-01","periodEnd":"2020-01-31","basic":1000,"allowance":0,"deduction":0,"employerContribution":0,"ruleSetId":set["id"],"taxableAnnualPay":24000,"taxAlreadyWithheld":248,"remainingTaxPeriods":10,"deductionReference":"Reviewed annual projection","note":"Annual scheduled withholding"}));
    assert_eq!(run["calculationSnapshot"]["annualTaxPaise"],124800);assert_eq!(run["deductionPaise"],10000);assert_eq!(run["netPaise"],90000);
}
#[test]
fn biological_costing_reclassifies_once_and_reverses_in_dependency_order(){
 let (mut d,_,_,batch)=fixture();let expense=add(&mut d,"expenses",json!({"date":"2026-12-02","category":"Electricity","description":"Pond aeration","amount":1000}));let policy=add(&mut d,"biologicalPolicies",json!({"date":"2026-12-01","name":"Demo reviewed actual costs","effectiveFrom":"2026-12-01","effectiveTo":"2026-12-31","basis":"Reviewed actual cost","reference":"Demo policy"}));
 let allocation=json!({"date":"2026-12-03","policyId":policy["id"],"batchId":batch,"sourceKind":"expenses","sourceId":expense["id"],"amount":1000,"reason":"Aeration allocated to batch"});let cap=add(&mut d,"batchCostAllocations",allocation.clone());let before=d.clone();assert!(apply(&mut d,"batchCostAllocations",&allocation,"tester").is_err());assert_eq!(d,before);
 let harvest=add(&mut d,"harvests",json!({"date":"2026-12-04","batchId":batch,"count":100,"weight":100}));let transfer=add(&mut d,"harvestCostTransfers",json!({"date":"2026-12-04","harvestId":harvest["id"],"amount":800,"reason":"Reviewed harvest share"}));
 let customer=add(&mut d,"customers",json!({"name":"Fish buyer","contact":"Demo"}));let sale=add(&mut d,"sales",json!({"date":"2026-12-05","harvestId":harvest["id"],"customerId":customer["id"],"weight":50,"unitPrice":100,"reference":"BIO-1"}));
 let release=json!({"date":"2026-12-05","saleId":sale["id"],"amount":401,"reason":"Weight share"});assert!(apply(&mut d,"saleCostReleases",&release,"tester").is_err());let mut release=release;release["amount"]=json!(400);let cost=add(&mut d,"saleCostReleases",release);
 assert!(reverse_financial(&mut d,"sales",sale["id"].as_str().unwrap(),"2026-12-06","test","tester").is_err());assert!(reverse_financial(&mut d,"batchCostAllocations",cap["id"].as_str().unwrap(),"2026-12-06","test","tester").is_err());assert!(biological::return_check(&d,sale["id"].as_str().unwrap()).is_err());
 for (kind,row) in [("saleCostReleases",cost),("harvestCostTransfers",transfer),("batchCostAllocations",cap)]{reverse_financial(&mut d,kind,row["id"].as_str().unwrap(),"2026-12-06","Reviewed correction","tester").unwrap();}
 let bal=|account:&str|rows(&d,"journal").iter().filter(|r|r["account"]==account).map(|r|r["debitPaise"].as_i64().unwrap()-r["creditPaise"].as_i64().unwrap()).sum::<i64>();assert_eq!(bal("Biological work in progress"),0);assert_eq!(bal("Harvest inventory"),0);assert_eq!(bal("Fish cost of sales"),0);assert_eq!(bal("Electricity expense"),100000);
}
#[test]
fn invoice_tax_supplements_reconcile_payables_and_block_unsafe_reversals(){
 let (mut d,_,item,_)=fixture();let supplier=add(&mut d,"suppliers",json!({"name":"Supplier","contact":"Demo"}));let purchase=add(&mut d,"purchases",json!({"date":"2026-12-02","supplierId":supplier["id"],"itemId":item,"quantity":10,"unitCost":100,"reference":"TAX-P1"}));
 let entity=add(&mut d,"legalEntities",json!({"date":"2026-12-01","name":"Demo only","legalName":"Demo Fisheries","address":"Bhopal","stateCode":"23","registration":"DEMO-NOT-REGISTERED","reference":"Illustration"}));
 let mut rule=json!({"date":"2026-12-01","entityId":entity["id"],"name":"Illustrative input rate","treatment":"Recoverable input tax","component":"DEMO-INPUT","rate":10,"effectiveFrom":"2026-12-01","effectiveTo":"2026-12-31","reference":"Demo rate, not statutory advice"});let input=add(&mut d,"taxRules",rule.clone());let assessment=json!({"date":"2026-12-02","taxRuleId":input["id"],"sourceKind":"purchases","sourceId":purchase["id"],"taxableBase":1000,"reference":"DEMO-INPUT-1"});let tax=add(&mut d,"invoiceTaxes",assessment.clone());assert_eq!(tax["amountPaise"],10000);assert_eq!(finance::outstanding(&d,"purchases",purchase["id"].as_str().unwrap()).unwrap(),110000);assert!(apply(&mut d,"invoiceTaxes",&assessment,"tester").is_err());
 rule["name"]=json!("Illustrative withholding");rule["treatment"]=json!("Supplier withholding");rule["component"]=json!("DEMO-WITHHOLD");rule["rate"]=json!(2);let withholding=add(&mut d,"taxRules",rule);let wh=add(&mut d,"invoiceTaxes",json!({"date":"2026-12-02","taxRuleId":withholding["id"],"sourceKind":"purchases","sourceId":purchase["id"],"taxableBase":1000,"reference":"DEMO-WH-1"}));assert_eq!(finance::outstanding(&d,"purchases",purchase["id"].as_str().unwrap()).unwrap(),108000);
 let payment=add(&mut d,"payments",json!({"date":"2026-12-03","purchaseId":purchase["id"],"amount":1080}));assert_eq!(finance::outstanding(&d,"purchases",purchase["id"].as_str().unwrap()).unwrap(),0);assert!(reverse_financial(&mut d,"invoiceTaxes",tax["id"].as_str().unwrap(),"2026-12-04","test","tester").is_err());assert!(tax::adjustment_check(&d,"purchases",purchase["id"].as_str().unwrap()).is_err());
 let remit=add(&mut d,"taxRemittances",json!({"date":"2026-12-03","assessmentId":wh["id"],"amount":20,"reference":"Demo challan"}));assert!(reverse_financial(&mut d,"invoiceTaxes",wh["id"].as_str().unwrap(),"2026-12-04","test","tester").is_err());
 for (k,r) in [("taxRemittances",remit),("payments",payment),("invoiceTaxes",wh),("invoiceTaxes",tax)]{reverse_financial(&mut d,k,r["id"].as_str().unwrap(),"2026-12-04","Reviewed correction","tester").unwrap();}assert_eq!(finance::outstanding(&d,"purchases",purchase["id"].as_str().unwrap()).unwrap(),100000);
}

#[test]
fn layout_slots_are_unique_and_small_cages_retain_their_type() {
    let mut d = doc();
    let mut input = json!({"name":"East","species":"Rohu","unitType":"Square cage",
        "layoutSlot":"a1","area":0.0036,"oxygenMin":5});
    let unit = add(&mut d,"ponds",input.clone());
    assert_eq!(unit["layoutSlot"],"A1");
    input["name"]=json!("West");
    assert!(apply(&mut d,"ponds",&input,"tester").is_err());
    input["layoutSlot"]=json!("A0");
    assert!(apply(&mut d,"ponds",&input,"tester").is_err());
    input["layoutSlot"]=json!("B3");
    input["unitType"]=json!("Boat");
    assert!(apply(&mut d,"ponds",&input,"tester").is_err());
    input.as_object_mut().unwrap().remove("unitType");
    update_master(&mut d,"ponds",unit["id"].as_str().unwrap(),&input,"tester").unwrap();
    assert_eq!(d["ponds"][0]["unitType"],"Square cage");
    assert_eq!(d["ponds"][0]["layoutSlot"],"B3");
}

#[test]
fn incident_history_requires_current_predecessor() {
    let (mut d,pond,_,_)=fixture();
    let mut v=json!({"pondId":pond,"date":"2026-12-01","metric":"temperature","owner":"Shift lead",
        "status":"Resolved","note":"Recheck probe","responseMinutes":30});
    assert!(apply(&mut d,"alertEvents",&v,"tester").is_err());
    v["status"]=json!("Acknowledged");
    let first=add(&mut d,"alertEvents",v.clone());
    v["status"]=json!("Escalated");
    assert!(apply(&mut d,"alertEvents",&v,"tester").is_err());
    v["previousId"]=first["id"].clone();
    let second=add(&mut d,"alertEvents",v.clone());
    v["status"]=json!("Resolved");
    v["previousId"]=second["id"].clone();
    add(&mut d,"alertEvents",v);
    assert_eq!(rows(&d,"alertEvents").len(),3);
}

#[test]
fn shift_corrections_require_independent_review_and_completion() {
    let (mut d,pond,_,_)=fixture();
    let mut form=json!({"date":"2020-01-02","pondId":pond,"shift":"Morning","actorId":7,
        "fishCheck":"Checked","equipmentCheck":"Not checked","waterCheck":"Checked","note":"Check net"});
    assert!(apply(&mut d,"fieldRounds",&form,"worker").is_err());
    form["barrierCheck"]=json!("Issue");
    let round=apply(&mut d,"fieldRounds",&form,"worker").unwrap();
    assert_eq!(round["flagged"],true);
    let mut review=json!({"roundId":round["id"],"note":"Repair net","actorId":7,
        "status":"Correction required","owner":"Crew","dueDate":"2020-01-03"});
    assert!(apply(&mut d,"roundReviews",&review,"worker").is_err());
    review["actorId"]=json!(9);
    let first=add(&mut d,"roundReviews",review.clone());
    assert!(apply(&mut d,"roundReviews",&review,"tester").is_err());
    assert_eq!(rows(&d,"tasks").len(),1);
    review["previousId"]=first["id"].clone();
    review["status"]=json!("Verified");
    assert!(apply(&mut d,"roundReviews",&review,"tester").is_err());
    let task=first["taskId"].as_str().unwrap();
    set_status(&mut d,"tasks",task,&json!({"status":"Completed"}),"worker").unwrap();
    add(&mut d,"roundReviews",review);
    assert!(set_status(&mut d,"tasks",task,&json!({"status":"Pending"}),"worker").is_err());
}

#[test]
fn inventory_count_requires_current_stock_and_exact_variance() {
    let (mut d,_,item,_)=fixture();
    let mut form=json!({"itemId":item,"book":99,"counted":96,"note":"Physical count"});
    assert!(apply(&mut d,"stockCounts",&form,"worker").is_err());
    form["book"]=json!(100);
    let count=add(&mut d,"stockCounts",form);
    let mut adjustment=json!({"date":"2026-12-02","itemId":item,"countId":count["id"],
        "direction":"Decrease","quantity":3,"reason":"Damaged"});
    assert!(apply(&mut d,"stockAdjustments",&adjustment,"worker").is_err());
    adjustment["quantity"]=json!(4);
    add(&mut d,"stockAdjustments",adjustment.clone());
    assert!(apply(&mut d,"stockAdjustments",&adjustment,"worker").is_err());
    assert_eq!(find(&d,"inventory",&item).unwrap()["quantity"],96.0);
}

#[test]
fn catch_hold_blocks_sale_and_requires_another_reviewer() {
    let (mut d,_,_,batch)=fixture();
    let catch=add(&mut d,"harvests",json!({"batchId":batch,"date":"2026-12-02","count":10,"weight":5}));
    let mut form=json!({"harvestId":catch["id"],"actorId":1,"note":"Quality check","status":"Held"});
    let hold=add(&mut d,"catchControls",form.clone());
    assert!(apply(&mut d,"sales",&form,"worker").unwrap_err().contains("on hold"));
    form["status"]=json!("Released");
    form["previousId"]=hold["id"].clone();
    assert!(apply(&mut d,"catchControls",&form,"worker").is_err());
    form["actorId"]=json!(2);
    add(&mut d,"catchControls",form.clone());
    assert!(ensure_saleable(&d,&catch["id"]).is_ok());
    assert!(apply(&mut d,"catchControls",&form,"reviewer").is_err());
}

#[test]
fn isolation_blocks_catch_until_independent_clearance() {
    let (mut d,p,_,b)=fixture();
    let payload=json!({"batchId":b,"date":"2026-12-02","weight":1,"count":1});
    let old=add(&mut d,"harvests",payload.clone());
    let mut step=json!({"pondId":p,"action":"Isolate","note":"Review","owner":"Team","dueDate":"2026-12-02","actorId":1});
    let first=add(&mut d,"healthEvents",step.clone());
    assert!(apply(&mut d,"harvests",&payload,"tester").is_err());
    assert!(ensure_saleable(&d,&old["id"]).is_err());
    step["previousId"]=first["id"].clone();
    step["action"]=json!("Clear");
    step["actorId"]=json!(2);
    assert!(apply(&mut d,"healthEvents",&step,"tester").is_err());
    step["action"]=json!("Recheck");
    let check=add(&mut d,"healthEvents",step.clone());
    step["previousId"]=check["id"].clone();
    step["action"]=json!("Clear");
    assert!(apply(&mut d,"healthEvents",&step,"tester").is_err());
    step["actorId"]=json!(3);
    add(&mut d,"healthEvents",step);
    add(&mut d,"harvests",payload);
    assert!(ensure_saleable(&d,&old["id"]).is_ok());
}
#[test]
fn recurring_service_is_atomic_and_cannot_be_completed_twice(){
    let mut d=doc();
    let asset=add(&mut d,"assets",json!({"name":"Pump","category":"Pump","serial":"P1","amount":50,"date":"2020-01-01"}));
    let job=add(&mut d,"maintenance",json!({"assetId":asset["id"],"name":"Grease","owner":"Team","dueDate":"2020-01-02","intervalDays":30}));
    assert!(set_status(&mut d,"maintenance",job["id"].as_str().unwrap(),&json!({"status":"Completed"}),"tester").is_err());
    let mut event=json!({"jobId":job["id"],"action":"Complete","parts":"Seal","note":"Done","downtimeMinutes":12,"issueId":"missing"});
    assert!(apply(&mut d,"serviceEvents",&event,"tester").is_err());
    event["issueId"]=Value::Null;
    let result=add(&mut d,"serviceEvents",event.clone());
    assert_eq!(result["nextDue"],(Utc::now().date_naive()+chrono::Duration::days(30)).to_string());
    assert!(apply(&mut d,"serviceEvents",&event,"tester").is_err());
    assert_eq!(rows(&d,"maintenance").len(),2);
}

#[test]
fn contract_chain_is_scoped_and_cannot_fork(){
    let mut d=doc();
    let a=add(&mut d,"suppliers",json!({"name":"A","contact":"Team A"}));
    let b=add(&mut d,"suppliers",json!({"name":"B","contact":"Team B"}));
    let mut form=json!({"partyId":a["id"],"action":"Contract","reference":"C-1","owner":"QA",
        "start":"2026-01-01","end":"2026-12-31","reminder":"2026-12-01","note":"Test"});
    let contract=add(&mut d,"supplierActivity",form.clone());
    assert!(apply(&mut d,"supplierActivity",&form,"tester").is_err());
    form["action"]=json!("Renew");
    form["previousId"]=contract["id"].clone();
    assert!(apply(&mut d,"supplierActivity",&form,"tester").is_err());
    form["end"]=json!("2027-12-31");
    form["partyId"]=b["id"].clone();
    assert!(apply(&mut d,"supplierActivity",&form,"tester").is_err());
    form["partyId"]=a["id"].clone();
    add(&mut d,"supplierActivity",form.clone());
    assert!(apply(&mut d,"supplierActivity",&form,"tester").is_err());
}
