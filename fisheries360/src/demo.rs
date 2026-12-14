//! Explicit, repeat-safe local demo import. Never runs during ordinary startup.
use crate::*;
use chrono::{Datelike, NaiveDate};
const MAKER: &str = "[DEMO] Dataset generator";
const CHECKER: &str = "[DEMO] Simulated reviewer";
const LAKEVIEW: &str = "Bhopal Lakeview Aquafarm · DEMO";

// Explicit operator action only. Never add usable logins during regular demo imports.
pub fn seed_viewer(c: &mut Connection, password: &str) -> ApiResult<()> {
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(internal)?;
    let farm: i64 = tx.query_row(
        "SELECT f.id FROM farms f JOIN demo_seed_farms d ON d.farm_id=f.id WHERE f.name=?1",
        [LAKEVIEW], |row| row.get(0),
    ).optional().map_err(internal)?.ok_or_else(|| invalid("Seed the Lakeview demo first."))?;
    let user = auth::create(&tx, &json!({
        "name":"demo.viewer", "password":password, "farms":[farm], "role":"viewer"
    }), false)?;
    let maker = actor(&tx, MAKER, "manager")?;
    enterprise::event(&tx, &maker, Some(farm), "user.created", &user.id.to_string(),
        json!({"source":"demo-viewer-cli","role":"viewer","farms":[farm]}))?;
    tx.commit().map_err(internal)
}
pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS demo_seed_farms(farm_id INTEGER PRIMARY KEY REFERENCES farms(id),version INTEGER NOT NULL,seeded_at TEXT NOT NULL,scenario_date TEXT NOT NULL);").map_err(internal)
}
fn on(day: NaiveDate, offset: i64) -> String {
    (day + chrono::Duration::days(offset)).to_string()
}
fn add(d: &mut Value, k: &str, v: Value) -> ApiResult<Value> {
    domain::apply(d, k, &v, MAKER).map_err(|e| invalid(format!("Demo {k}: {e}")))
}
fn actor(c: &Connection, name: &str, role: &str) -> ApiResult<auth::User> {
    let existing: Option<(i64, bool)> = c
        .query_row("SELECT id,disabled FROM users WHERE name=?1", [name], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()
        .map_err(internal)?;
    let uid = if let Some((id, disabled)) = existing {
        if !disabled {
            return Err(invalid(
                "Demo actor name is already used by a login-enabled account.",
            ));
        }
        id
    } else {
        c.execute("INSERT INTO users(name,password_hash,role,farms,disabled)VALUES(?1,'NO-LOGIN-DEMO-ACTOR',?2,'[]',1)",params![name,role]).map_err(internal)?;
        c.last_insert_rowid()
    };
    Ok(auth::User {
        id: uid,
        name: name.into(),
        role: role.into(),
        farms: vec![],
    })
}
struct Import<'a> {
    c: &'a Connection,
    farm: i64,
    maker: auth::User,
    checker: auth::User,
    sequence: usize,
}
impl Import<'_> {
    fn draft(&mut self, k: &str, v: Value) -> ApiResult<Value> {
        self.sequence += 1;
        workflow::create(
            self.c,
            &self.maker,
            self.farm,
            &json!({"kind":k,"payload":v,"idempotencyKey":format!("demo-v1-{}-{}",self.farm,self.sequence)}),
        )
    }
    fn change(&self, doc: &Value, action: &str) -> ApiResult<Value> {
        workflow::change(
            self.c,
            if ["approve", "reject"].contains(&action) {
                &self.checker
            } else {
                &self.maker
            },
            self.farm,
            doc["id"].as_str().unwrap(),
            action,
            &json!({"expectedVersion":doc["version"],"reason":"SIMULATED demo workflow; no real human approval."}),
        )
    }
    fn post(&mut self, k: &str, v: Value) -> ApiResult<Value> {
        eprintln!("Demo import: farm {} / {}", self.farm, k);
        let result = (|| {
            let mut document = self.draft(k, v)?;
            for action in ["submit", "approve", "post"] {
                document = self.change(&document, action)?;
            }
            let d = read(self.c, self.farm)?;
            domain::find(
                &d,
                if k == "reversal" { "reversals" } else { k },
                document["recordId"].as_str().unwrap(),
            )
            .map_err(invalid)
        })();
        result.map_err(|e: ApiError| ApiError(e.0, format!("Demo {k}: {}", e.1)))
    }
}
pub fn seed(c: &mut Connection, day: NaiveDate) -> ApiResult<Value> {
    let tx = c
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(internal)?;
    let admin_exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE role='admin' AND disabled=0)",
            [],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if !admin_exists {
        return Err(invalid(
            "Create the first administrator before importing demonstration data.",
        ));
    }
    let maker = actor(&tx, MAKER, "manager")?;
    let checker = actor(&tx, CHECKER, "approver")?;
    let mut report = vec![];
    for (index, name) in [
        LAKEVIEW,
        "Bhopal Nursery & Hatchery · DEMO",
    ]
    .iter()
    .enumerate()
    {
        let existing:Option<(i64,bool)>=tx.query_row("SELECT id,EXISTS(SELECT 1 FROM demo_seed_farms s WHERE s.farm_id=farms.id) FROM farms WHERE name=?1",[name],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;
        if let Some((farm, true)) = existing {
            extend_fish_demo(&tx, farm, day)?;
            extend_enterprise_demo(&tx,farm,day)?;
            report.push(json!({"id":farm,"name":name,"alreadySeeded":true}));
            continue;
        }
        if existing.is_some() {
            return Err(invalid(
                "A non-demo farm already uses a demo scenario name; no records changed.",
            ));
        }
        tx.execute("INSERT INTO farms(name,location)VALUES(?1,'Bhopal, Madhya Pradesh · fictional demonstration site')",[name]).map_err(internal)?;
        let farm = tx.last_insert_rowid();
        let mut d = domain::normalize(json!({}));
        domain::ensure_masters(&mut d);
        tx.execute(
            "INSERT INTO farm_records(farm_id,document)VALUES(?1,?2)",
            params![farm, d.to_string()],
        )
        .map_err(internal)?;
        storage::save(&tx, farm, &d)?;
        let mut m = maker.clone();
        m.farms = vec![farm];
        let mut r = checker.clone();
        r.farms = vec![farm];
        let mut import = Import {
            c: &tx,
            farm,
            maker: m,
            checker: r,
            sequence: 0,
        };
        scenario(&mut import, index, day)?;
        extend_fish_demo(&tx, farm, day)?;
        extend_enterprise_demo(&tx,farm,day)?;
        tx.execute("INSERT INTO demo_seed_farms(farm_id,version,seeded_at,scenario_date)VALUES(?1,1,?2,?3)",params![farm,domain::now(),day.to_string()]).map_err(internal)?;
        enterprise::event(
            &tx,
            &import.maker,
            Some(farm),
            "demo.imported",
            &farm.to_string(),
            json!({"simulated":true,"scenarioDate":day.to_string(),"version":1}),
        )?;
        let d = read(&tx, farm)?;
        let counts = domain::COLLECTIONS
            .iter()
            .map(|k| (k.to_string(), json!(domain::rows(&d, k).len())))
            .collect::<serde_json::Map<_, _>>();
        report.push(json!({"id":farm,"name":name,"counts":counts}));
    }
    // Disabled system actors demonstrate roles without introducing usable credentials.
    let farms: Vec<i64> = {
        let mut q = tx
            .prepare("SELECT farm_id FROM demo_seed_farms ORDER BY farm_id")
            .map_err(internal)?;
        let rows = q.query_map([], |r| r.get(0)).map_err(internal)?;
        rows.collect::<Result<_, _>>().map_err(internal)?
    };
    for user in [&maker, &checker] {
        tx.execute(
            "UPDATE users SET farms=?1 WHERE id=?2",
            params![json!(farms).to_string(), user.id],
        )
        .map_err(internal)?;
    }
    policy::save_role(
        &tx,
        "demo-water-technician",
        &json!(["production.read", "production.create", "devices.read"]),
    )?;
    for farm in &farms {
        tx.execute(
            "INSERT OR IGNORE INTO farm_roles(user_id,farm_id,role_name)VALUES(?1,?2,'manager')",
            params![maker.id, farm],
        )
        .map_err(internal)?;
    }
    tx.commit().map_err(internal)?;
    Ok(json!({"demoFarms":report}))
}

fn scenario(i: &mut Import<'_>, index: usize, day: NaiveDate) -> ApiResult<()> {
    let start = on(day, -105);
    let month = day.with_day(1).unwrap().to_string();
    let previous_end = day.with_day(1).unwrap().pred_opt().unwrap();
    let previous_start = previous_end.with_day(1).unwrap();
    let mut d = read(i.c, i.farm)?;
    let nursery = index == 1;
    let mut ponds = vec![];
    let mut devices = vec![];
    let species = ["Rohu", "Catla", "Tilapia"];
    for (n, species) in species.iter().enumerate() {
        let p = add(
            &mut d,
            "ponds",
            json!({"name":format!("{} {}-0{}",if nursery{"Nursery"}else{"Grow-out"},["North","East","South"][n],n+1),"species":species,"area":if nursery{0.35}else{1.2+n as f64*0.25},"oxygenMin":5.}),
        )?;
        for (protocol, label) in [
            ("HTTP gateway", "Water station"),
            ("Camera gateway", "Camera sector"),
            ("Sonar gateway", "Sonar survey"),
        ] {
            let device = add(
                &mut d,
                "devices",
                json!({"name":format!("{} {} · DEMO",label,n+1),"pondId":p["id"],"protocol":protocol}),
            )?;
            if protocol == "HTTP gateway" {
                devices.push(device.clone());
            }
            add(
                &mut d,
                "calibrations",
                json!({"date":on(day,-20),"deviceId":device["id"],"metric":if protocol=="HTTP gateway"{"turbidity"}else{"fishCount"},"nextDue":on(day,if n==1{-1}else{10}),"reference":format!("DEMO-CAL-{index}-{n}-{protocol}"),"method":"Simulated calibration certificate; not a physical sensor check"}),
            )?;
        }
        add(
            &mut d,
            "monitoringProfiles",
            json!({"date":on(day,-14),"pondId":p["id"],"staleMinutes":120,"oxygenMin":5.,"temperatureMin":18.,"temperatureMax":32.,"phMin":6.5,"phMax":8.5,"turbidityMax":40.,"reason":"DEMO illustrative thresholds only; not approved husbandry targets"}),
        )?;
        ponds.push(p);
    }
    let feed = add(
        &mut d,
        "inventory",
        json!({"name":"Floating fish feed 28% · DEMO","category":"Feed","unit":"kg","quantity":0,"minimum":1000,"unitCost":0}),
    )?;
    let treatment = add(
        &mut d,
        "inventory",
        json!({"name":"Water-care consumable · DEMO","category":"Treatment","unit":"kg","quantity":0,"minimum":10,"unitCost":0}),
    )?;
    let kits = add(
        &mut d,
        "inventory",
        json!({"name":"Water analysis kits · DEMO","category":"Consumables","unit":"kits","quantity":0,"minimum":8,"unitCost":0}),
    )?;
    let supplier = add(
        &mut d,
        "suppliers",
        json!({"name":"Narmada Feed Supply · DEMO","contact":"orders@feed-supplier.example · fictional contact"}),
    )?;
    let supplier2 = add(
        &mut d,
        "suppliers",
        json!({"name":"Central Aqua Equipment · DEMO","contact":"service@aqua-equipment.example · fictional contact"}),
    )?;
    let mut customers = vec![];
    for name in [
        "Bhopal Fresh Fish Market",
        "Lake City Food Services",
        "Central India Fish Traders",
    ] {
        customers.push(add(&mut d,"customers",json!({"name":format!("{name} · DEMO"),"contact":"purchasing@fish-buyer.example · fictional contact"}))?);
    }
    let mut employees = vec![];
    for (name, job, rate) in [
        ("Aarav Sharma", "Farm supervisor", 850),
        ("Meera Patel", "Water-quality technician", 750),
        ("Imran Khan", "Feeding and harvest operator", 650),
        ("Kavita Singh", "Accounts coordinator", 700),
    ] {
        employees.push(add(&mut d,"employees",json!({"name":format!("{name} · DEMO"),"jobTitle":job,"contact":"staff@demo.example · fictional employee","dailyRate":rate}))?);
    }
    add(
        &mut d,
        "weatherSettings",
        json!({"date":day.to_string(),"locationName":"Bhopal city estimate · DEMO site","latitude":23.25469,"longitude":77.40289,"provider":"Open-Meteo non-commercial"}),
    )?;
    storage::save(i.c, i.farm, &d)?;
    let bank=i.post("bankAccounts",json!({"date":start,"name":"Operating bank · DEMO","bankName":"Example Bank (fictional)","lastFour":"4821","statementOpening":0}))?;
    let capital=i.post("funds",json!({"date":start,"description":"DEMO opening operating capital","amount":if nursery{900000}else{1800000},"bankAccountId":bank["id"]}))?;
    let mut purchases = vec![];
    for (n, item, qty, price, supplier) in [
        (0, &feed, 2600., 34., &supplier),
        (1, &treatment, 80., 180., &supplier2),
        (2, &kits, 30., 250., &supplier2),
    ] {
        let po=i.post("purchaseOrders",json!({"date":on(day,-40),"deliveryDate":on(day,-38),"supplierId":supplier["id"],"itemId":item["id"],"quantity":qty,"unitCost":price,"reference":format!("DEMO-PO-{index}-{n}")}))?;
        let bill=i.post("purchases",json!({"date":on(day,-38),"dueDate":on(day,-8),"purchaseOrderId":po["id"],"supplierId":supplier["id"],"itemId":item["id"],"quantity":qty,"unitCost":price,"reference":format!("DEMO-BILL-{index}-{n}")}))?;
        i.post("payments",json!({"date":on(day,-35),"purchaseId":bill["id"],"amount":qty*price*if n==0{0.65}else{1.},"bankAccountId":bank["id"]}))?;
        purchases.push(bill);
    }
    let mut assets = vec![];
    for (n, name, cost) in [
        (0, "Paddlewheel aerator", 48000),
        (1, "Water recirculation pump", 32500),
        (2, "Water quality station", 56000),
    ] {
        let asset=i.post("assets",json!({"date":start,"name":format!("{name} · DEMO"),"category":"Aquaculture equipment","serial":format!("DEMO-{index}-EQ-{n:03}"),"amount":cost,"bankAccountId":bank["id"]}))?;
        let schedule = i.post(
            "depreciationSchedules",
            json!({"date":start,"assetId":asset["id"],"lifeMonths":60,"salvage":cost as f64*0.1}),
        )?;
        let mut end = NaiveDate::parse_from_str(&start, "%Y-%m-%d")
            .unwrap()
            .with_day(1)
            .unwrap()
            .checked_add_months(chrono::Months::new(1))
            .unwrap()
            .pred_opt()
            .unwrap();
        while end <= previous_end {
            i.post(
                "depreciationEntries",
                json!({"date":end.to_string(),"scheduleId":schedule["id"]}),
            )?;
            end = (end + chrono::Duration::days(1))
                .checked_add_months(chrono::Months::new(1))
                .unwrap()
                .pred_opt()
                .unwrap();
        }
        assets.push(asset);
    }
    for (category, limit) in [
        ("Electricity", 18000),
        ("Fuel", 12000),
        ("Repairs", 15000),
        ("Transport", 10000),
        ("Other", 8000),
    ] {
        i.post("budgets",json!({"date":month,"month":&month[..7],"category":category,"amount":limit,"description":"DEMO approved operating budget"}))?;
    }
    operational(
        i, day, nursery, &ponds, &devices, &feed, &treatment, &assets, &employees,
    )?;
    let d = read(i.c, i.farm)?;
    let harvest = domain::rows(&d, "harvests")[0].clone();
    let mut sales = vec![];
    for (n, customer, weight, price) in [
        (0, &customers[0], if nursery { 60. } else { 600. }, 175.),
        (1, &customers[1], if nursery { 40. } else { 350. }, 185.),
    ] {
        let order=i.post("salesOrders",json!({"date":on(day,-5),"deliveryDate":on(day,-3),"customerId":customer["id"],"species":"Rohu","weight":weight+100.,"unitPrice":price,"reference":format!("DEMO-SO-{index}-{n}")}))?;
        let sale=i.post("sales",json!({"date":on(day,-3),"dueDate":on(day,if n==0{-1}else{7}),"salesOrderId":order["id"],"harvestId":harvest["id"],"customerId":customer["id"],"weight":weight,"unitPrice":price,"reference":format!("DEMO-INV-{index}-{n}")}))?;
        i.post("receipts",json!({"date":on(day,-2),"saleId":sale["id"],"amount":weight*price*if n==0{1.}else{0.4},"bankAccountId":bank["id"]}))?;
        sales.push(sale);
    }
    let credit=i.post("customerCreditNotes",json!({"date":on(day,-1),"saleId":sales[0]["id"],"type":"Return","weight":if nursery{2.}else{12.},"amount":0,"disposition":"Quarantine","reference":format!("DEMO-CN-{index}"),"reason":"DEMO delivery quality return; quarantined, not saleable"}))?;
    i.post("customerRefunds",json!({"date":day.to_string(),"creditNoteId":credit["id"],"amount":credit["amountPaise"].as_i64().unwrap() as f64/100.,"reference":format!("DEMO-REFUND-{index}"),"bankAccountId":bank["id"]}))?;
    let debit=i.post("supplierDebitNotes",json!({"date":on(day,-4),"purchaseId":purchases[1]["id"],"type":"Return","quantity":5.,"amount":0,"reference":format!("DEMO-DN-{index}"),"reason":"DEMO damaged sealed stock returned to supplier"}))?;
    i.post("supplierRefunds",json!({"date":on(day,-2),"debitNoteId":debit["id"],"amount":900.,"reference":format!("DEMO-SUP-REFUND-{index}"),"bankAccountId":bank["id"]}))?;
    for (category, amount) in [
        ("Electricity", 4200),
        ("Fuel", 1650),
        ("Transport", 2100),
        ("Repairs", 1200),
    ] {
        i.post("expenses",json!({"date":day.to_string(),"category":category,"description":format!("DEMO {category} operating payment"),"amount":amount,"bankAccountId":bank["id"]}))?;
    }
    for (n, employee) in employees.iter().take(3).enumerate() {
        let run=i.post("payrollRuns",json!({"date":previous_end.to_string(),"employeeId":employee["id"],"periodStart":previous_start.to_string(),"periodEnd":previous_end.to_string(),"basic":17000-n*1500,"allowance":1200,"deduction":500,"employerContribution":650,"deductionReference":"DEMO reviewed wage sheet; illustrative amounts, not statutory rates","note":"DEMO monthly wage accrual"}))?;
        i.post("payrollSettlements",json!({"date":day.to_string(),"runId":run["id"],"amount":if n==2{8000.}else{run["netPaise"].as_i64().unwrap()as f64/100.},"reference":format!("DEMO-WAGE-{index}-{n}"),"bankAccountId":bank["id"]}))?;
        if n == 0 {
            for (component, amount) in [
                ("Employee deductions", 500),
                ("Employer contributions", 650),
            ] {
                i.post("payrollRemittances",json!({"date":day.to_string(),"runId":run["id"],"component":component,"amount":amount,"reference":format!("DEMO-REMIT-{index}-{component}"),"bankAccountId":bank["id"]}))?;
            }
        }
    }
    i.post("payroll",json!({"date":day.to_string(),"employeeId":employees[3]["id"],"periodStart":previous_start.to_string(),"periodEnd":previous_end.to_string(),"amount":12500,"note":"DEMO part-time accounts wage","bankAccountId":bank["id"]}))?;
    let custom = i.post(
        "accounts",
        json!({"date":month,"code":"DEMO-6100","name":"Demo training expense","class":"Expense"}),
    )?;
    let cash = domain::rows(&read(i.c, i.farm)?, "accounts")
        .iter()
        .find(|a| a["name"] == bank["ledgerAccount"])
        .unwrap()
        .clone();
    i.post("journalAdjustments",json!({"date":day.to_string(),"debitAccountId":custom["id"],"creditAccountId":cash["id"],"amount":1500,"reason":"DEMO staff training payment"}))?;
    let imported=i.post("bankStatementImports",json!({"date":day.to_string(),"bankAccountId":bank["id"],"reference":format!("DEMO-STMT-{index}"),"lines":[{"date":start,"direction":"Credit","amount":capital["amountPaise"].as_i64().unwrap()as f64/100.,"reference":"DEMO-OPENING-CAPITAL"},{"date":day.to_string(),"direction":"Debit","amount":1500,"reference":"DEMO-TRAINING"},{"date":day.to_string(),"direction":"Debit","amount":250,"reference":"DEMO-UNMATCHED-FEE"},{"date":day.to_string(),"direction":"Debit","amount":250,"reference":"DEMO-DUPLICATE-VOID"}]}))?;
    let _ = imported;
    let d = read(i.c, i.farm)?;
    let statement = domain::rows(&d, "bankStatements")
        .iter()
        .find(|s| s["reference"] == "DEMO-OPENING-CAPITAL")
        .unwrap();
    let book = domain::rows(&d, "journal")
        .iter()
        .find(|j| j["sourceId"] == capital["id"] && j["account"] == bank["ledgerAccount"])
        .unwrap();
    i.post("bankReconciliations",json!({"date":day.to_string(),"bankAccountId":bank["id"],"statementId":statement["id"],"journalLineId":book["id"],"reason":"DEMO matched opening capital"}))?;
    i.post("stockAdjustments",json!({"date":day.to_string(),"itemId":kits["id"],"direction":"Decrease","quantity":2,"unitCost":0,"reason":"DEMO physical count: two expired kits removed"}))?;
    let temporary=i.post("accounts",json!({"date":month,"code":"DEMO-1990","name":"Demo unused clearing account","class":"Asset"}))?;
    i.post("accountStatuses",json!({"date":day.to_string(),"accountId":temporary["id"],"status":"Inactive","reason":"DEMO unused zero-balance account retired"}))?;
    let snapshot = read(i.c, i.farm)?;
    let budget = domain::rows(&snapshot, "budgets")
        .iter()
        .find(|r| r["category"] == "Other")
        .unwrap();
    i.post("budgetAmendments",json!({"date":day.to_string(),"budgetId":budget["id"],"amount":10000,"reason":"DEMO additional lab and training allocation"}))?;
    let duplicate = domain::rows(&snapshot, "bankStatements")
        .iter()
        .find(|r| r["reference"] == "DEMO-DUPLICATE-VOID")
        .unwrap();
    i.post("bankStatementVoids",json!({"date":day.to_string(),"statementId":duplicate["id"],"reason":"DEMO duplicate imported line voided"}))?;
    let expense=i.post("expenses",json!({"date":day.to_string(),"category":"Other","description":"DEMO duplicate courier payment example","amount":300,"bankAccountId":bank["id"]}))?;
    i.post("reversal",json!({"date":day.to_string(),"documentId":expense["documentId"],"reason":"DEMO correction of duplicate courier payment"}))?;
    let closed_month = day
        .with_day(1)
        .unwrap()
        .checked_sub_months(chrono::Months::new(2))
        .unwrap()
        .format("%Y-%m")
        .to_string();
    i.c.execute("INSERT INTO fiscal_periods(farm_id,month,closed,actor,reason,changed_at)VALUES(?1,?2,1,?3,'DEMO completed monthly review; simulated close',?4)",params![i.farm,closed_month,MAKER,domain::now()]).map_err(internal)?;
    enterprise::event(
        i.c,
        &i.maker,
        Some(i.farm),
        "demo.period_closed",
        &closed_month,
        json!({"simulated":true}),
    )?;
    // Populate the approval inbox with honest simulated lifecycle examples.
    for status in ["Draft", "Submitted", "Approved", "Rejected", "Cancelled"] {
        let mut doc=i.draft("expenses",json!({"date":day.to_string(),"category":"Other","description":format!("DEMO {status} example: water-lab courier"),"amount":450,"bankAccountId":bank["id"]}))?;
        if status != "Draft" {
            doc = i.change(&doc, "submit")?;
        }
        match status {
            "Approved" => {
                i.change(&doc, "approve")?;
            }
            "Rejected" => {
                i.change(&doc, "reject")?;
            }
            "Cancelled" => {
                i.change(&doc, "cancel")?;
            }
            _ => {}
        }
    }
    let mut d = read(i.c, i.farm)?;
    for k in domain::COLLECTIONS {
        for r in d[*k].as_array_mut().unwrap() {
            r["demo"] = json!(true);
            if ["readings", "fishObservations", "weatherReadings"].contains(k) {
                r["source"] = json!("DEMO simulation — not a live measurement");
            }
        }
    }
    storage::save(i.c, i.farm, &d)?;
    Ok(())
}

fn operational(
    i: &Import<'_>,
    day: NaiveDate,
    nursery: bool,
    ponds: &[Value],
    devices: &[Value],
    feed: &Value,
    treatment: &Value,
    assets: &[Value],
    employees: &[Value],
) -> ApiResult<()> {
    let mut d = read(i.c, i.farm)?;
    for (n, p) in ponds.iter().enumerate() {
        let b = add(
            &mut d,
            "batches",
            json!({"date":on(day,-105),"name":format!("{} winter cycle · DEMO",p["species"].as_str().unwrap()),"pondId":p["id"],"species":p["species"],"stock":if nursery{35000}else{12000+n*2000},"initialWeight":if nursery{4.}else{80.}}),
        )?;
        // Keep all production events chronological, including the partial harvest.
        for offset in -28..=0 {
            let date = on(day, offset);
            if [-28, -14, 0].contains(&offset) {
                add(
                    &mut d,
                    "samples",
                    json!({"date":date,"batchId":b["id"],"sampleCount":60,"averageWeight":if nursery{25.+(offset+28)as f64*0.75}else{450.+(offset+28)as f64*8.2+n as f64*15.}}),
                )?;
            }
            if [-21, -7].contains(&offset) {
                add(
                    &mut d,
                    "mortality",
                    json!({"date":date,"batchId":b["id"],"count":12+n*4,"reason":"DEMO routine mortality record; fictional scenario"}),
                )?;
            }
            add(
                &mut d,
                "feed",
                json!({"date":date,"batchId":b["id"],"itemId":feed["id"],"quantity":if nursery{3.5+n as f64}else{18.+n as f64*3.}}),
            )?;
            if n == 1 && offset == -10 {
                add(
                    &mut d,
                    "treatments",
                    json!({"date":date,"batchId":b["id"],"itemId":treatment["id"],"quantity":0.5,"withdrawalDate":on(day,-3),"reason":"DEMO supervised water-care entry; no treatment recommendation"}),
                )?;
            }
            if n == 0 && offset == -4 {
                add(
                    &mut d,
                    "harvests",
                    json!({"date":date,"batchId":b["id"],"count":if nursery{2500}else{2000},"weight":if nursery{125.}else{1400.}}),
                )?;
            }
        }
        let now = chrono::Utc::now() - chrono::Duration::minutes(5);
        for step in (0..=168).rev() {
            let at = now - chrono::Duration::hours(step * 2);
            let phase = step as f64 * 0.5;
            let muddy = n == 1 && step < 6;
            let mut r = add(
                &mut d,
                "readings",
                json!({"date":at.format("%Y-%m-%d").to_string(),"measuredAt":at.to_rfc3339(),"pondId":p["id"],"temperature":22.5+phase.sin()*1.8+n as f64*0.3,"oxygen":if n==1&&step==0{4.3}else{6.+phase.cos()*0.5},"ph":7.4+phase.sin()*0.15,"turbidity":if muddy{48.+(6-step)as f64*2.}else{18.+phase.sin()*3.},"secchiDepth":if muddy{24.}else{45.+phase.cos()*3.},"ammonia":0.12,"nitrite":0.04,"nitrate":8.,"salinity":0.2,"conductivity":420.,"tds":260.,"alkalinity":110.,"hardness":140.,"orp":180.,"waterLevel":1.65,"flowRate":38.,"note":"DEMO generated trajectory; not sensor or lab data. Ammonia values are illustrative only."}),
            )?;
            r["deviceId"] = devices[n]["id"].clone();
            *d["readings"].as_array_mut().unwrap().last_mut().unwrap() = r;
        }
        let camera = domain::rows(&d, "devices")
            .iter()
            .find(|x| x["pondId"] == p["id"] && x["protocol"] == "Camera gateway")
            .unwrap()["id"]
            .clone();
        let sonar = domain::rows(&d, "devices")
            .iter()
            .find(|x| x["pondId"] == p["id"] && x["protocol"] == "Sonar gateway")
            .unwrap()["id"]
            .clone();
        for offset in -6..=0 {
            let method = if offset % 2 == 0 {
                "Camera estimate"
            } else {
                "Sonar estimate"
            };
            let mut r = add(
                &mut d,
                "fishObservations",
                json!({"date":on(day,offset),"pondId":p["id"],"batchId":b["id"],"method":method,"estimatedCount":34+n*7+(-offset)as usize,"confidence":82+n*3,"depth":0.8+n as f64*0.2,"zone":format!("{} sector / sample field of view",["North","Inlet","South"][n]),"appetite":if n==1&&offset==0{"Reduced"}else{"Normal"},"behaviour":if n==1&&offset==0{"Surface gasping"}else{"Normal"},"signs":"DEMO fictional observation; not a camera inference or diagnosis","evidenceReference":format!("DEMO-FRAME-{n}-{}",-offset)}),
            )?;
            r["deviceId"] = if method == "Camera estimate" {
                camera.clone()
            } else {
                sonar.clone()
            };
            r["measuredAt"] = json!(if offset == 0 {
                now.to_rfc3339()
            } else {
                format!("{}T06:00:00+00:00", on(day, offset))
            });
            *d["fishObservations"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap() = r;
        }
        for (offset, activity, finding, action) in [
            (
                -9,
                "Filter cleaning",
                "DEMO inlet screen inspection",
                "DEMO screen rinsed and flow checked",
            ),
            (
                -3,
                "Water exchange",
                "DEMO elevated suspended solids scenario",
                "DEMO partial water exchange recorded",
            ),
        ] {
            add(
                &mut d,
                "waterActions",
                json!({"date":on(day,offset),"pondId":p["id"],"activity":activity,"exchangePercent":if activity=="Water exchange"{12.}else{0.},"finding":finding,"actionTaken":action,"followUpDate":on(day,2)}),
            )?;
        }
        for (j, name) in [
            "Morning water-quality check",
            "Inspect inlet screen",
            "Weekly growth sample",
        ]
        .iter()
        .enumerate()
        {
            let task = add(
                &mut d,
                "tasks",
                json!({"pondId":p["id"],"name":format!("{name} · DEMO"),"dueDate":on(day,j as i64-1),"owner":employees[n]["name"]}),
            )?;
            if j == 0 {
                domain::set_status(
                    &mut d,
                    "tasks",
                    task["id"].as_str().unwrap(),
                    &json!({"status":"Completed"}),
                    MAKER,
                )
                .map_err(invalid)?;
            }
        }
    }
    for offset in -6..=0 {
        add(
            &mut d,
            "weatherReadings",
            json!({"date":on(day,offset),"airTemperature":24.+(offset as f64).sin(),"humidity":58.,"rainfall":if offset== -3{3.2}else{0.},"windSpeed":9.5,"pressure":1014.,"note":"DEMO on-site weather sample; fictional daily observation, not an actual station"}),
        )?;
        for (n, e) in employees.iter().enumerate() {
            add(
                &mut d,
                "attendance",
                json!({"date":on(day,offset),"employeeId":e["id"],"status":if n==2&&offset== -2{"Leave"}else{"Present"}}),
            )?;
        }
    }
    for (n, asset) in assets.iter().enumerate() {
        let task = add(
            &mut d,
            "maintenance",
            json!({"assetId":asset["id"],"name":"DEMO monthly inspection and service","dueDate":on(day,n as i64-1),"owner":employees[0]["name"]}),
        )?;
        if n == 0 {
            domain::set_status(
                &mut d,
                "maintenance",
                task["id"].as_str().unwrap(),
                &json!({"status":"Completed"}),
                MAKER,
            )
            .map_err(invalid)?;
        }
    }
    storage::save(i.c, i.farm, &d)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_import_is_linked_balanced_repeat_safe_and_preserves_existing_farm() {
        let db = crate::server_tests::TestDb::new();
        let mut c = connection(&db.path).unwrap();
        auth::create(
            &c,
            &json!({"name":"Demo test administrator","password":"test-only-password-123"}),
            true,
        )
        .unwrap();
        let before = read(&c, 1).unwrap();
        let report = seed(&mut c, chrono::Utc::now().date_naive()).unwrap();
        assert_eq!(report["demoFarms"].as_array().unwrap().len(), 2);
        assert_eq!(before, read(&c, 1).unwrap());
        let count: i64 = c
            .query_row("SELECT COUNT(*) FROM erp_records", [], |r| r.get(0))
            .unwrap();
        for row in report["demoFarms"].as_array().unwrap() {
            let farm = row["id"].as_i64().unwrap();
            let d = read(&c, farm).unwrap();
            assert_eq!(d["demo"], true);
            assert_eq!(domain::rows(&d, "ponds").len(), 3);
            assert_eq!(domain::rows(&d, "batches").len(), 3);
            assert_eq!(domain::rows(&d,"deviceProfiles").len(),9);
            assert_eq!(domain::rows(&d,"sensorMappings").len(),12);
            assert_eq!(domain::rows(&d,"costCentres").len(),1);
            assert_eq!(domain::rows(&d,"payrollRules").len(),2);
            assert_eq!(domain::rows(&d,"batchCostAllocations").len(),1);
            assert_eq!(domain::rows(&d,"taxRules").len(),1);
            assert!(domain::rows(&d, "readings").len() > 500);
            assert_eq!(domain::rows(&d, "fishObservations").len(), 21);
            assert_eq!(domain::rows(&d, "sales").len(), 2);
            assert_eq!(domain::rows(&d, "payrollRuns").len(), 3);
            assert!(domain::rows(&d, "inventory")
                .iter()
                .all(|r| r["quantity"].as_f64().unwrap() >= 0.));
            assert_eq!(
                domain::rows(&d, "journal")
                    .iter()
                    .map(|r| r["debitPaise"].as_i64().unwrap() - r["creditPaise"].as_i64().unwrap())
                    .sum::<i64>(),
                0
            );
            assert!(domain::rows(&d, "readings")
                .iter()
                .all(|r| r["demo"] == true && r["source"].as_str().unwrap().contains("DEMO")));
            let invalid:i64=c.query_row("SELECT COUNT(*) FROM approval_documents WHERE farm_id=?1 AND status='Posted' AND (reviewer_id IS NULL OR reviewer_id=maker_id)",[farm],|r|r.get(0)).unwrap();
            assert_eq!(invalid, 0);
            for status in [
                "Draft",
                "Submitted",
                "Approved",
                "Rejected",
                "Cancelled",
                "Posted",
            ] {
                let n: i64 = c
                    .query_row(
                        "SELECT COUNT(*) FROM approval_documents WHERE farm_id=?1 AND status=?2",
                        params![farm, status],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert!(n > 0, "Missing demo document state {status}");
            }
        }
        seed(&mut c, chrono::Utc::now().date_naive()).unwrap();
        assert_eq!(
            count,
            c.query_row("SELECT COUNT(*) FROM erp_records", [], |r| r
                .get::<_, i64>(0))
                .unwrap()
        );
        let active: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM users WHERE name IN(?1,?2) AND disabled=0",
                params![MAKER, CHECKER],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(active, 0);
    }
}

fn extend_fish_demo(c: &Connection, farm: i64, day: NaiveDate) -> ApiResult<()> {
    let mut d = read(c, farm)?;
    let mut changed = false;
    if domain::rows(&d, "farmProfiles").is_empty() {
        let name: String = c
            .query_row("SELECT name FROM farms WHERE id=?1", [farm], |r| r.get(0))
            .map_err(internal)?;
        let nursery = name.contains("Nursery");
        let mut profile = add(
            &mut d,
            "farmProfiles",
            json!({"date":day.to_string(),"businessName":name,"farmStory":if nursery{"DEMO: raising young Rohu, Catla and Tilapia for other farms"}else{"DEMO: freshwater fish grown for Bhopal markets and food-service buyers"},"system":if nursery{"Hatchery / nursery"}else{"Earthen ponds"},"waterSource":"Mixed","purpose":if nursery{"Fingerlings"}else{"Food-size fish"},"market":"DEMO local buyers; not actual purchase commitments"}),
        )?;
        profile["demo"] = json!(true);
        *d["farmProfiles"]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap() = profile;
        changed = true;
    }
    let batches = domain::rows(&d, "batches").clone();
    for b in batches {
        if domain::rows(&d, "speciesPlans")
            .iter()
            .any(|p| p["batchId"] == b["id"])
        {
            continue;
        }
        let juvenile = b["initialWeight"].as_f64().unwrap_or(0.) < 10.;
        let mut plan = add(
            &mut d,
            "speciesPlans",
            json!({"date":day.to_string(),"batchId":b["id"],"strain":"DEMO unspecified variety","seedSource":"DEMO regional hatchery seed-lot example","stage":if juvenile{"Fingerlings"}else{"Grow-out"},"targetDate":on(day,if juvenile{28}else{45}),"targetWeight":if juvenile{80.}else{900.},"downsideWeight":if juvenile{55.}else{700.},"expectedSurvival":92.,"downsideSurvival":85.,"saleBasis":if juvenile{"Per fish"}else{"Per kg"},"expectedPrice":if juvenile{4.}else{180.},"downsidePrice":if juvenile{3.}else{150.},"budget":if juvenile{95000.}else{180000.},"marketNotes":"DEMO assumptions only; buyer availability, growth and survival are not guaranteed"}),
        )?;
        plan["demo"] = json!(true);
        *d["speciesPlans"]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap() = plan;
        changed = true;
    }
    for device in domain::rows(&d,"devices").clone() {
        if !domain::rows(&d,"deviceProfiles").iter().any(|r|r["deviceId"]==device["id"]) {
            add(&mut d,"deviceProfiles",json!({"date":day.to_string(),"deviceId":device["id"],"offlineSeconds":300,"description":"DEMO gateway timeout; configure for actual hardware cadence"}))?;
            d["deviceProfiles"].as_array_mut().unwrap().last_mut().unwrap()["demo"]=json!(true);changed=true;
        }
        if device["protocol"]!="HTTP gateway" {continue;}
        for (metric,path,unit) in [("temperature","water.temp_c","Celsius"),("oxygen","water.do_mg_l","mg/L"),("ph","water.ph","pH"),("turbidity","water.ntu","NTU")] {
            if domain::rows(&d,"sensorMappings").iter().any(|r|r["deviceId"]==device["id"]&&r["metric"]==metric) {continue;}
            add(&mut d,"sensorMappings",json!({"date":day.to_string(),"deviceId":device["id"],"metric":metric,"sourceKey":path,"scale":1.,"offset":0.,"sourceUnit":unit}))?;
            d["sensorMappings"].as_array_mut().unwrap().last_mut().unwrap()["demo"]=json!(true);changed=true;
        }
    }
    if changed {
        storage::save(c, farm, &d)?;
    }
    Ok(())
}
fn extend_enterprise_demo(c:&Connection,farm:i64,day:NaiveDate)->ApiResult<()> {
 let mut d=read(c,farm)?;if domain::rows(&d,"costCentres").iter().any(|r|r["code"]=="DEMO-OPS"){return Ok(())}
 let centre=add(&mut d,"costCentres",json!({"date":day.to_string(),"code":"DEMO-OPS","name":"DEMO Pond operations","description":"Illustrative production responsibility centre","status":"Active"}))?;
 let project=add(&mut d,"projects",json!({"date":day.to_string(),"code":"DEMO-CYCLE","name":"DEMO Winter production","costCentreId":centre["id"],"description":"Illustrative multi-species grow-out cycle","status":"Active"}))?;storage::save(c,farm,&d)?;
 let mut maker=actor(c,MAKER,"manager")?;maker.farms=vec![farm];let mut checker=actor(c,CHECKER,"approver")?;checker.farms=vec![farm];let mut i=Import{c,farm,maker,checker,sequence:100000};
 i.post("budgets",json!({"date":day.to_string(),"category":"All costs","costCentreId":centre["id"],"projectId":project["id"],"amount":50000,"description":"DEMO reviewed monthly programme ceiling"}))?;
 let expense=i.post("expenses",json!({"date":day.to_string(),"category":"Other","description":"DEMO pond aeration overhead allocation","costCentreId":centre["id"],"projectId":project["id"],"amount":1000}))?;
 let policy=i.post("biologicalPolicies",json!({"date":day.to_string(),"name":"DEMO actual cost policy","effectiveFrom":on(day,-180),"effectiveTo":on(day,180),"basis":"Reviewed actual cost","reference":"DEMO illustrative accounting policy - not certified"}))?;
 let d=read(c,farm)?;let harvest=domain::rows(&d,"harvests").first().cloned().ok_or_else(||invalid("Demo harvest missing."))?;
 i.post("batchCostAllocations",json!({"date":day.to_string(),"policyId":policy["id"],"batchId":harvest["batchId"],"sourceKind":"expenses","sourceId":expense["id"],"amount":1000,"reason":"DEMO reviewed allocation; no duplicate cash expense"}))?;
 i.post("harvestCostTransfers",json!({"date":day.to_string(),"harvestId":harvest["id"],"amount":800,"reason":"DEMO reviewed harvest cost share; remaining 200 INR stays in WIP"}))?;
 let rules=i.post("payrollRuleSets",json!({"date":day.to_string(),"name":"DEMO illustrative payroll policy","effectiveFrom":day.with_day(1).unwrap().to_string(),"effectiveTo":on(day,90),"rounding":"Paise","reference":"DEMO rate example - not PF/ESI/tax advice"}))?;
 for (code,name,component,rate) in [("DEMO-DED","Illustrative employee deduction","Employee deduction",2.),("DEMO-CON","Illustrative employer benefit","Employer contribution",3.)]{i.post("payrollRules",json!({"date":day.to_string(),"ruleSetId":rules["id"],"code":code,"name":name,"component":component,"method":"Percent","basis":"Basic","rate":rate,"baseCeiling":10000,"lower":0,"upper":null,"reference":"DEMO fictional payroll schedule","rounding":"Paise"}))?;}
 let entity=i.post("legalEntities",json!({"date":day.to_string(),"name":"DEMO entity profile","legalName":"DEMO Bhopal Fisheries - fictional","address":"Bhopal, Madhya Pradesh - demo address","stateCode":"23","registration":"DEMO-NOT-A-VALID-GSTIN","reference":"Fictional entity for demonstration only"}))?;
 i.post("taxRules",json!({"date":day.to_string(),"entityId":entity["id"],"name":"DEMO fictional output percentage","treatment":"Output tax","component":"DEMO-ILLUSTRATION","rate":5,"effectiveFrom":on(day,-180),"effectiveTo":on(day,180),"reference":"DEMO example, not a statement of fish taxability or statutory rate"}))?;
 Ok(())
}
