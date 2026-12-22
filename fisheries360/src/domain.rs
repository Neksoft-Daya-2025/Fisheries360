#[path = "tax.rs"]
mod tax;
#[path = "biological.rs"]
mod biological;
#[path = "management.rs"]
mod management;
#[path = "commerce.rs"]
mod commerce;
#[path = "finance.rs"]
mod finance;
#[path = "harvest.rs"]
mod harvest;
#[path = "monitoring.rs"]
mod monitoring;
#[path = "care.rs"]
mod care;
pub use monitoring::METRICS as WATER_METRICS;
#[path = "payroll_rules.rs"]
mod payroll_rules;
#[path = "payroll.rs"]
mod payroll;
use chrono::{NaiveDate, Utc};
use serde_json::{json, Value};
use uuid::Uuid;
pub type Result<T> = std::result::Result<T, String>;
pub const COLLECTIONS: &[&str] = &[
    "legalEntities","taxRules","invoiceTaxes","taxRemittances","taxReturnReviews",
    "biologicalPolicies","batchCostAllocations","harvestCostTransfers","saleCostReleases",
    "costCentres",
    "projects",
    "sensorMappings",
    "deviceProfiles",
    "farmProfiles",
    "speciesPlans",
    "monitoringProfiles",
    "alertEvents",
    "waterActions",
    "fishObservations",
    "calibrations",
    "weatherSettings",
    "weatherReadings",
    "payrollRuleSets",
    "payrollRules",
    "payrollRuns",
    "payrollSettlements",
    "payrollRemittances",
    "accounts",
    "accountStatuses",
    "journalAdjustments",
    "bankAccounts",
    "bankStatements",
    "bankStatementImports",
    "bankStatementVoids",
    "bankReconciliations",
    "depreciationSchedules",
    "depreciationEntries",
    "customerCreditNotes",
    "supplierDebitNotes",
    "customerRefunds",
    "supplierRefunds",
    "purchaseRequisitions",
    "goodsReceipts",
    "purchaseOrders",
    "salesOrders",
    "salesReservations",
    "dispatches",
    "deliveries",
    "budgets",
    "budgetAmendments",
    "reversals",
    "ponds",
    "inventory",
    "stockAdjustments",
    "feed",
    "stockCounts",
    "catchControls",
    "fieldRounds",
    "roundReviews",
    "tasks",
    "batches",
    "samples",
    "mortality",
    "readings",
    "treatments",
    "harvests",
    "supplierActivity",
    "customerActivity",
    "suppliers",
    "customers",
    "purchases",
    "payments",
    "sales",
    "receipts",
    "expenses",
    "funds",
    "employees",
    "attendance",
    "payroll",
    "assets",
    "healthEvents",
    "serviceEvents",
    "maintenance",
    "devices",
    "journal",
    "audit",
];
pub fn now() -> String {
    Utc::now().to_rfc3339()
}
pub fn id() -> String {
    Uuid::new_v4().to_string()
}
pub fn normalize(mut d: Value) -> Value {
    for k in COLLECTIONS {
        if !d[*k].is_array() {
            d[*k] = json!([]);
        }
    }
    for k in COLLECTIONS {
        for r in d[*k].as_array_mut().unwrap() {
            if !r["id"].is_string() {
                r["id"] = json!(id());
            }
            if *k == "ponds" && !r["oxygenMin"].is_number() {
                r["oxygenMin"] = json!(5);
            }
            if *k == "inventory" && !r["valuePaise"].is_number() {
                r["valuePaise"] = json!(0);
                r["legacyOpening"] = json!(true);
            }
            if *k == "feed" && !r["batchId"].is_string() {
                r["legacy"] = json!(true);
            }
        }
    }
    d["schemaVersion"] = json!(2);
    d
}
pub fn s(v: &Value, k: &str) -> Result<String> {
    let t = v[k].as_str().ok_or(format!("{k} must be text."))?.trim();
    if t.is_empty() || t.chars().count() > 240 {
        return Err(format!("{k} must contain 1–240 characters."));
    }
    Ok(t.into())
}
pub fn n(v: &Value, k: &str, min: f64, max: f64) -> Result<f64> {
    let x = v[k].as_f64().ok_or(format!("{k} must be numeric."))?;
    if !x.is_finite() || x < min || x > max {
        return Err(format!("{k} must be between {min} and {max}."));
    }
    Ok(x)
}
fn whole(v: &Value, k: &str) -> Result<f64> {
    let x = n(v, k, 1.0, 1e9)?;
    if x.fract() != 0.0 {
        return Err(format!("{k} must be a whole number."));
    }
    Ok(x)
}
fn date(v: &Value, k: &str) -> Result<String> {
    let t = s(v, k)?;
    let p = NaiveDate::parse_from_str(&t, "%Y-%m-%d")
        .map_err(|_| format!("{k} must be a valid YYYY-MM-DD date."))?;
    if p.format("%Y-%m-%d").to_string() != t {
        return Err(format!("Invalid {k}."));
    }
    Ok(t)
}
fn paise(v: &Value, k: &str) -> Result<i64> {
    Ok((n(v, k, 0.01, 1e9)? * 100.0).round() as i64)
}
fn unit_layout(d: &Value, input: &Value, record: &mut Value, existing: Option<&str>) -> Result<()> {
    if input.get("unitType").is_some() {
        record["unitType"] = json!(choice(input,"unitType",&["Pond","Square cage","Tank"])?);
    }
    if let Some(slot) = input.get("layoutSlot") {
        let label = slot.as_str().ok_or("Invalid map position")?.trim().to_ascii_uppercase();
        if !label.is_empty() {
            if !matches!(label.as_bytes(), [b'A'..=b'Z', b'1'..=b'9'] | [b'A'..=b'Z', b'1'..=b'9', b'0'..=b'9']) {
                return Err("Use a map position from A1 to Z99.".into());
            }
            if rows(d,"ponds").iter().any(|p| p["layoutSlot"] == label && p["id"].as_str() != existing) {
                return Err("This map position is already occupied.".into());
            }
        }
        record["layoutSlot"] = json!(label);
    }
    Ok(())
}

fn choice(v: &Value, k: &str, values: &[&str]) -> Result<String> {
    let t = s(v, k)?;
    if !values.contains(&t.as_str()) {
        return Err(format!("Invalid {k}."));
    }
    Ok(t)
}
pub fn rows<'a>(d: &'a Value, k: &str) -> &'a Vec<Value> {
    d[k].as_array().expect("normalized collection")
}
pub fn find(d: &Value, k: &str, key: &str) -> Result<Value> {
    rows(d, k)
        .iter()
        .find(|r| r["id"].as_str() == Some(key) && r["reversed"] != true)
        .cloned()
        .ok_or(format!("Selected {k} record is not in this farm."))
}
fn reference(d: &Value, k: &str, v: &Value, key: &str) -> Result<Value> {
    find(d, k, &s(v, key)?)
}
fn unique(d: &Value, k: &str, name: &str) -> Result<()> {
    if rows(d, k)
        .iter()
        .any(|r| r["name"].as_str().unwrap_or("").to_lowercase() == name.to_lowercase())
    {
        return Err(format!("That {k} name already exists."));
    }
    Ok(())
}
fn push(d: &mut Value, k: &str, v: Value) {
    d[k].as_array_mut().unwrap().push(v)
}
pub fn sum(d: &Value, k: &str, link: &str, key: &str, field: &str) -> f64 {
    rows(d, k)
        .iter()
        .filter(|r| r[link].as_str() == Some(key) && r["reversed"] != true)
        .map(|r| r[field].as_f64().unwrap_or(0.0))
        .sum()
}
pub fn live_count(d: &Value, batch: &str) -> f64 {
    find(d, "batches", batch)
        .ok()
        .and_then(|b| b["stock"].as_f64())
        .unwrap_or(0.0)
        - sum(d, "mortality", "batchId", batch, "count")
        - sum(d, "harvests", "batchId", batch, "count")
}
fn active_batch(d: &Value, v: &Value, on: &str) -> Result<Value> {
    let b = reference(d, "batches", v, "batchId")?;
    if b["closed"].as_bool() == Some(true) || live_count(d, b["id"].as_str().unwrap()) <= 0.0 {
        return Err("This batch is closed or has no live stock.".into());
    }
    if on < b["date"].as_str().unwrap_or("") {
        return Err("Record date cannot precede stocking.".into());
    }
    for collection in ["feed", "samples", "mortality", "treatments", "harvests"] {
        if rows(d, collection)
            .iter()
            .any(|r| r["batchId"] == b["id"] && r["date"].as_str().unwrap_or("") > on)
        {
            return Err(
                "Production records must be dated on or after the latest batch transaction.".into(),
            );
        }
    }
    Ok(b)
}
fn post(d: &mut Value, source: &str, date: &str, dr: &str, cr: &str, amount: i64) {
    if amount == 0 {
        return;
    }
    for (account, debit, credit) in [(dr, amount, 0), (cr, 0, amount)] {
        push(
            d,
            "journal",
            json!({"id":id(),"sourceId":source,"date":date,"account":account,"debitPaise":debit,"creditPaise":credit}),
        );
    }
}
fn issue(d: &mut Value, item: &Value, qty: f64) -> Result<i64> {
    let available = item["quantity"].as_f64().unwrap_or(0.0);
    if qty > available {
        return Err("Insufficient inventory for this transaction.".into());
    }
    let total = item["valuePaise"].as_i64().unwrap_or(0);
    let cost = if qty == available {
        total
    } else {
        (total as f64 * qty / available).round() as i64
    };
    let r = d["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == item["id"])
        .unwrap();
    r["quantity"] = json!((available - qty).max(0.0));
    r["valuePaise"] = json!(total - cost);
    Ok(cost)
}
fn after(on: &str, record: &Value) -> Result<()> {
    if on < record["date"].as_str().unwrap_or("") {
        return Err("Date cannot precede the source transaction.".into());
    }
    Ok(())
}
/// The caller commits the entire document only after this function succeeds.
pub fn apply(d: &mut Value, k: &str, v: &Value, actor: &str) -> Result<Value> {
    let mut next = d.clone();
    let record = apply_inner(&mut next, k, v, actor)?;
    *d = next;
    Ok(record)
}
fn ensure_saleable(d:&Value, harvest:&Value) -> Result<()> {
    let catch=find(d,"harvests",harvest.as_str().ok_or("Missing catch.")?)?;
    let batch=reference(d,"batches",&catch,"batchId")?;
    care::available(d,&batch["pondId"])?;
    if rows(d,"catchControls").iter().rev().find(|r|r["harvestId"]==*harvest)
        .is_some_and(|r|r["status"]!="Released") {
        return Err("Catch on hold. An independent release is required.".into());
    }
    Ok(())
}
fn apply_inner(d: &mut Value, k: &str, v: &Value, actor: &str) -> Result<Value> {
    ensure_masters(d);
    if !v.is_object() {
        return Err("A record object is required.".into());
    }
    let rid = id();
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let cash = if [
        "payments", "receipts", "funds", "expenses", "payroll", "assets",
    ]
    .contains(&k)
    {
        finance::cash_account(d, v)?
    } else {
        "Cash / bank".into()
    };
    let mut r = match k {
        k if tax::KINDS.contains(&k) => tax::apply(d,k,v,&rid)?,
        k if biological::KINDS.contains(&k) => biological::apply(d,k,v,&rid)?,
        k if management::KINDS.contains(&k) => management::apply(d,k,v)?,
        "sensorMappings" | "deviceProfiles" => crate::iot::configuration(d,k,v)?,
        k if harvest::KINDS.contains(&k) => harvest::apply(d, k, v)?,
        k if monitoring::KINDS.contains(&k) => monitoring::apply(d, k, v)?,
        k if payroll_rules::KINDS.contains(&k) => payroll_rules::apply(d,k,v)?,
        k if payroll::KINDS.contains(&k) => payroll::apply(d, k, v, &rid)?,
        k if finance::KINDS.contains(&k) => finance::apply(d, k, v, &rid, actor)?,
        k if commerce::supports(k) => commerce::apply(d, k, v, &rid)?,
        "ponds" => {
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            let mut unit = json!({"name":name,"species":s(v,"species")?,"area":n(v,"area",0.000001,1e6)?,"oxygenMin":n(v,"oxygenMin",0.1,20.0)?,"oxygen":null,"ph":null,"temp":null});
            unit_layout(d,v,&mut unit,None)?;
            unit
        }
        "inventory" => {
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            let qty = n(v, "quantity", 0.0, 1e9)?;
            let cost = n(v, "unitCost", 0.0, 1e9)?;
            let total = (qty * cost * 100.0).round();
            if total > 1e14 {
                return Err("Opening inventory value is too large.".into());
            }
            post(d, &rid, &today, "Inventory", "Opening equity", total as i64);
            json!({"name":name,"category":choice(v,"category",&["Feed","Treatment","Consumables"] )?,"unit":s(v,"unit")?,"quantity":qty,"minimum":n(v,"minimum",0.0,1e9)?,"valuePaise":total as i64})
        }
        "supplierActivity" | "customerActivity" => {
            let register=if k=="supplierActivity" {"suppliers"} else {"customers"};
            let party=reference(d,register,v,"partyId")?;
            let action=choice(v,"action",&["Contact","Update","Archive","Contract","Renew","End","Note"])?;
            let previous=if matches!(action.as_str(),"Contact"|"Contract"|"Note"){None}else{
                let prev=reference(d,k,v,"previousId")?;
                if prev["partyId"]!=party["id"] || rows(d,k).iter().any(|e|e["previousId"]==prev["id"]){
                    return Err("Partner record changed. Refresh before continuing.".into());
                }
                let contact=matches!(action.as_str(),"Update"|"Archive");
                if !(if contact {matches!(prev["action"].as_str(),Some("Contact"|"Update"))}
                    else {matches!(prev["action"].as_str(),Some("Contract"|"Renew"))}) {
                    return Err("Invalid partner history step.".into());
                }
                Some(prev)
            };
            let mut entry=json!({"date":today,"partyId":party["id"],"action":action,
                "previousId":previous.as_ref().map(|p|&p["id"]),"note":s(v,"note")?});
            match action.as_str(){
                "Contact"|"Update"=>{
                    entry["name"]=json!(s(v,"name")?);
                    entry["role"]=json!(s(v,"role")?);
                    entry["contact"]=json!(s(v,"contact")?);
                }
                "Contract"|"Renew"=>{
                    let start=date(v,"start")?;
                    let end=date(v,"end")?;
                    let reminder=date(v,"reminder")?;
                    if end<start||reminder>end {
                        return Err("Expiry must be on or after the start and reminder dates.".into());
                    }
                    let code=if let Some(p)=previous {
                        if end.as_str()<=p["end"].as_str().unwrap_or("") {return Err("Renewal must extend the previous expiry.".into());}
                        s(&p,"reference")?
                    } else {
                        let code=s(v,"reference")?;
                        if rows(d,k).iter().any(|e|e["partyId"]==party["id"]&&e["reference"].as_str().is_some_and(|x|x.eq_ignore_ascii_case(&code))){
                            return Err("Contract reference already used for this partner.".into());
                        }
                        code
                    };
                    entry["reference"]=json!(code);
                    entry["start"]=json!(start);
                    entry["end"]=json!(end);
                    entry["reminder"]=json!(reminder);
                    entry["owner"]=json!(s(v,"owner")?);
                }
                _=>{}
            }
            entry
        }
        "suppliers" | "customers" => {
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            json!({"name":name,"contact":s(v,"contact")?})
        }
        "batches" => {
            let pond = reference(d, "ponds", v, "pondId")?;
            care::available(d,&pond["id"])?;
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            if rows(d, k).iter().any(|b| {
                b["pondId"] == pond["id"]
                    && b["closed"] != true
                    && live_count(d, b["id"].as_str().unwrap()) > 0.0
            }) {
                return Err("This pond already has an active batch.".into());
            }
            json!({"name":name,"pondId":pond["id"],"species":s(v,"species")?,"date":date(v,"date")?,"stock":whole(v,"stock")?,"initialWeight":n(v,"initialWeight",0.01,1e6)?,"closed":false})
        }
        "samples" => {
            let on = date(v, "date")?;
            let b = active_batch(d, v, &on)?;
            let count = whole(v, "sampleCount")?;
            if count > live_count(d, b["id"].as_str().unwrap()) {
                return Err("Sample count exceeds live stock.".into());
            }
            json!({"batchId":b["id"],"date":on,"sampleCount":count,"averageWeight":n(v,"averageWeight",0.01,1e6)?})
        }
        "mortality" => {
            let on = date(v, "date")?;
            let b = active_batch(d, v, &on)?;
            let count = whole(v, "count")?;
            if count > live_count(d, b["id"].as_str().unwrap()) {
                return Err("Mortality exceeds live stock.".into());
            }
            json!({"batchId":b["id"],"date":on,"count":count,"reason":s(v,"reason")?})
        }
        "feed" | "treatments" => {
            let on = date(v, "date")?;
            let b = active_batch(d, v, &on)?;
            let item = reference(d, "inventory", v, "itemId")?;
            if k == "feed" && (item["category"] != "Feed" || item["unit"] != "kg") {
                return Err("Feeding requires a Feed item measured in kg.".into());
            }
            let qty = n(v, "quantity", 0.01, 1e9)?;
            let withdrawal = if k == "treatments" {
                let w = date(v, "withdrawalDate")?;
                if w < on {
                    return Err("Withdrawal date cannot precede treatment.".into());
                }
                Some((w, s(v, "reason")?))
            } else {
                None
            };
            let cost = issue(d, &item, qty)?;
            post(
                d,
                &rid,
                &on,
                if k == "feed" {
                    "Feed expense"
                } else {
                    "Treatment expense"
                },
                "Inventory",
                cost,
            );
            let mut rec = json!({"batchId":b["id"],"itemId":item["id"],"date":on,"quantity":qty,"costPaise":cost});
            if let Some((w, reason)) = withdrawal {
                rec["withdrawalDate"] = json!(w);
                rec["reason"] = json!(reason);
            }
            rec
        }
        "readings" => monitoring::reading(d, v)?,
        "harvests" => {
            let on = date(v, "date")?;
            let b = active_batch(d, v, &on)?;
            care::available(d,&b["pondId"])?;
            let bid = b["id"].as_str().unwrap();
            let count = whole(v, "count")?;
            if count > live_count(d, bid) {
                return Err("Harvest count exceeds live stock.".into());
            }
            if rows(d, "treatments").iter().any(|t| {
                t["batchId"] == b["id"] && t["withdrawalDate"].as_str().unwrap_or("") > on.as_str()
            }) {
                return Err("A treatment withdrawal period blocks this harvest.".into());
            }
            json!({"batchId":b["id"],"date":on,"count":count,"weight":n(v,"weight",0.01,1e9)?})
        }
        "catchControls" => {
            let catch = reference(d,"harvests",v,"harvestId")?;
            let previous = rows(d,k).iter().rev().find(|r|r["harvestId"]==catch["id"]);
            if previous.map(|r|&r["id"]).unwrap_or(&Value::Null)!=&v["previousId"] {
                return Err("Catch status changed. Refresh before continuing.".into());
            }
            let status = choice(v,"status",&["Held","Released"])?;
            let actor_id = v["actorId"].as_i64().ok_or("Recorder required.")?;
            let held = previous.is_some_and(|r|r["status"]=="Held");
            if held != (status=="Released") {
                return Err("Only a held catch can be released or a clear catch held.".into());
            }
            if held && previous.is_some_and(|r|r["actorId"]==actor_id) {
                return Err("Another reviewer must release this catch.".into());
            }
            json!({"date":today,"status":status,"actorId":actor_id,"previousId":v["previousId"],
                "harvestId":catch["id"],"note":s(v,"note")?})
        }
        "stockCounts" => {
            let item = reference(d,"inventory",v,"itemId")?;
            let book = n(v,"book",0.,1e15)?;
            if (book-item["quantity"].as_f64().unwrap_or_default()).abs()>1e-8 {
                return Err("Stock changed. Refresh and recount.".into());
            }
            let counted = n(v,"counted",0.,1e12)?;
            json!({"date":today,"itemId":item["id"],"book":book,"counted":counted,
                "variance":counted-book,"note":s(v,"note")?})
        }
        "stockAdjustments" => {
            let item = reference(d, "inventory", v, "itemId")?;
            let on = date(v, "date")?;
            let direction = choice(v, "direction", &["Increase", "Decrease"])?;
            let qty = n(v, "quantity", 0.01, 1e9)?;
            let reason = s(v, "reason")?;
            if !v["countId"].is_null() {
                let count = reference(d,"stockCounts",v,"countId")?;
                let signed = if direction=="Increase" {qty} else {-qty};
                if rows(d,"stockCounts").iter().rev().find(|c|c["itemId"]==item["id"])!=Some(&count)
                    || (n(&count,"book",0.,1e15)?-n(&item,"quantity",0.,1e15)?).abs()>1e-8
                    || (signed-n(&count,"variance",-1e15,1e15)?).abs()>1e-8
                    || rows(d,k).iter().any(|r|r["countId"]==count["id"] && r["reversed"]!=true) {
                    return Err("Count already adjusted, stale or mismatched. Refresh and recount.".into());
                }
            }
            let cost = if direction == "Decrease" {
                let cost = issue(d, &item, qty)?;
                post(
                    d,
                    &rid,
                    &on,
                    "Inventory adjustment expense",
                    "Inventory",
                    cost,
                );
                cost
            } else {
                let unit = n(v, "unitCost", 0.0, 1e9)?;
                let total = (qty * unit * 100.0).round();
                if total > 1e14 {
                    return Err("Adjustment value is too large.".into());
                }
                let stock = d["inventory"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|r| r["id"] == item["id"])
                    .unwrap();
                stock["quantity"] = json!(item["quantity"].as_f64().unwrap() + qty);
                stock["valuePaise"] =
                    json!(item["valuePaise"].as_i64().unwrap_or(0) + total as i64);
                post(
                    d,
                    &rid,
                    &on,
                    "Inventory",
                    "Inventory adjustment expense",
                    total as i64,
                );
                total as i64
            };
            json!({"itemId":item["id"],"date":on,"direction":direction,"quantity":qty,"costPaise":cost,"reason":reason,"countId":v["countId"]})
        }
        "purchases" => {
            let supplier = reference(d, "suppliers", v, "supplierId")?;
            let item = reference(d, "inventory", v, "itemId")?;
            let on = date(v, "date")?;
            let qty = n(v, "quantity", 0.01, 1e9)?;
            let unit = paise(v, "unitCost")?;
            let matched = commerce::match_purchase(d, v, qty, unit)?;
            let amount = matched["amountPaise"].as_i64().map(|x|x as f64).unwrap_or_else(||(qty * unit as f64).round());
            if !(1.0..=1e14).contains(&amount) {
                return Err(
                    "Purchase value must be at least one paise and within the supported limit."
                        .into(),
                );
            }
            let reference = s(v, "reference")?;
            if rows(d, k)
                .iter()
                .any(|r| r["supplierId"] == supplier["id"] && r["reference"] == reference)
            {
                return Err("Supplier bill reference already posted.".into());
            }
            if matched["goodsReceiptId"].is_string() {
                post(d, &rid, &on, "Goods received not invoiced", "Accounts payable", amount as i64);
            } else {
            let stock = d["inventory"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == item["id"])
                .unwrap();
            stock["quantity"] = json!(item["quantity"].as_f64().unwrap_or(0.0) + qty);
            stock["valuePaise"] = json!(item["valuePaise"].as_i64().unwrap_or(0) + amount as i64);
            post(d, &rid, &on, "Inventory", "Accounts payable", amount as i64);
            }
            commerce::merge(
                json!({"supplierId":supplier["id"],"itemId":item["id"],"date":on,"quantity":qty,"unitCostPaise":unit,"amountPaise":amount as i64,"reference":reference}),
                matched,
            )
        }
        "sales" => {
            let h = reference(d, "harvests", v, "harvestId")?;
            ensure_saleable(d,&h["id"])?;
            let customer = reference(d, "customers", v, "customerId")?;
            let on = date(v, "date")?;
            after(&on, &h)?;
            let weight = n(v, "weight", 0.01, 1e9)?;
            let available = h["weight"].as_f64().unwrap()
                - sum(d, k, "harvestId", h["id"].as_str().unwrap(), "weight")
                + finance::returned_weight(d, h["id"].as_str().unwrap());
            if weight > available + 1e-8 {
                return Err("Sale exceeds unsold harvest weight.".into());
            }
            let price = paise(v, "unitPrice")?;
            let matched = commerce::match_sale(d, v, &h, weight, price)?;
            let amount = (weight * price as f64).round();
            if !(1.0..=1e14).contains(&amount) {
                return Err(
                    "Invoice value must be at least one paise and within the supported limit."
                        .into(),
                );
            }
            let reference = s(v, "reference")?;
            if rows(d, k).iter().any(|r| r["reference"] == reference) {
                return Err("Invoice reference already posted.".into());
            }
            post(
                d,
                &rid,
                &on,
                "Accounts receivable",
                "Sales revenue",
                amount as i64,
            );
            commerce::merge(
                json!({"harvestId":h["id"],"customerId":customer["id"],"date":on,"weight":weight,"unitPricePaise":price,"amountPaise":amount as i64,"reference":reference}),
                matched,
            )
        }
        "payments" | "receipts" => {
            let (collection, field, account) = if k == "payments" {
                ("purchases", "purchaseId", "Accounts payable")
            } else {
                ("sales", "saleId", "Accounts receivable")
            };
            let source = reference(d, collection, v, field)?;
            let on = date(v, "date")?;
            after(&on, &source)?;
            let amount = paise(v, "amount")?;
            let balance = finance::outstanding(d, collection, source["id"].as_str().unwrap())?;
            if amount > balance {
                return Err("Amount exceeds the outstanding balance.".into());
            }
            if k == "payments" {
                post(d, &rid, &on, account, &cash, amount)
            } else {
                post(d, &rid, &on, &cash, account, amount)
            }
            json!({field:source["id"],"date":on,"amountPaise":amount})
        }
        "expenses" => {
            let on = date(v, "date")?;
            let amount = paise(v, "amount")?;
            let category = choice(
                v,
                "category",
                &[
                    "Electricity",
                    "Fuel",
                    "Repairs",
                    "Transport",
                    "Rent",
                    "Other",
                ],
            )?;
            post(d, &rid, &on, &format!("{category} expense"), &cash, amount);
            json!({"date":on,"category":category,"description":s(v,"description")?,"amountPaise":amount})
        }
        "funds" => {
            let on = date(v, "date")?;
            let amount = paise(v, "amount")?;
            post(d, &rid, &on, &cash, "Capital contributions", amount);
            json!({"date":on,"description":s(v,"description")?,"amountPaise":amount})
        }
        "employees" => {
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            json!({"name":name,"jobTitle":s(v,"jobTitle")?,"contact":s(v,"contact")?,"dailyRatePaise":paise(v,"dailyRate")?})
        }
        "attendance" => {
            let e = reference(d, "employees", v, "employeeId")?;
            let on = date(v, "date")?;
            if rows(d, k)
                .iter()
                .any(|a| a["employeeId"] == e["id"] && a["date"] == on)
            {
                return Err("Attendance already exists for this employee/date.".into());
            }
            json!({"employeeId":e["id"],"date":on,"status":choice(v,"status",&["Present","Absent","Leave"])?})
        }
        "payroll" => {
            let e = reference(d, "employees", v, "employeeId")?;
            let start = date(v, "periodStart")?;
            let end = date(v, "periodEnd")?;
            let on = date(v, "date")?;
            if end < start || on < end {
                return Err("Pay period must be ordered and end by payment date.".into());
            }
            if payroll::overlaps(d, &e["id"], &start, &end) {
                return Err(
                    "An active wage payment or payroll run overlaps this employee's period.".into(),
                );
            }
            let amount = paise(v, "amount")?;
            post(d, &rid, &on, "Wages expense", &cash, amount);
            json!({"employeeId":e["id"],"periodStart":start,"periodEnd":end,"date":on,"amountPaise":amount,"note":s(v,"note")?})
        }
        "assets" => {
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            let on = date(v, "date")?;
            let amount = paise(v, "amount")?;
            post(d, &rid, &on, "Fixed assets", &cash, amount);
            json!({"name":name,"category":s(v,"category")?,"date":on,"amountPaise":amount,"serial":s(v,"serial")?})
        }
        "healthEvents" => care::health(d,v)?,
        "maintenance" => care::schedule(d,v)?,
        "serviceEvents" => care::service(d,v,actor)?,
        "fieldRounds" => {
            let pond = reference(d, "ponds", v, "pondId")?;
            let on = date(v, "date")?;
            // Local calendar dates can be one day ahead of UTC.
            if on > (Utc::now() + chrono::Duration::hours(14)).date_naive().to_string() {
                return Err("A field round cannot be recorded in the future.".into());
            }
            let shift = choice(v, "shift", &["Morning", "Afternoon", "Night"])?;
            let checks = &["Checked", "Issue", "Not checked"];
            let mut round = json!({"date":on,"shift":shift,"pondId":pond["id"],
                "actorId":v["actorId"].as_i64().ok_or("Recorder required.")?,
                "note":s(v,"note")?});
            let mut flagged = false;
            for key in ["fishCheck", "waterCheck", "equipmentCheck", "barrierCheck"] {
                let outcome = choice(v, key, checks)?;
                flagged |= outcome != "Checked";
                round[key] = json!(outcome);
            }
            round["flagged"] = json!(flagged);
            round
        }
        "roundReviews" => {
            let round = reference(d, "fieldRounds", v, "roundId")?;
            let reviewer = v["actorId"].as_i64().ok_or("Reviewer required.")?;
            if round["actorId"] == reviewer {
                return Err("A different person must review this round.".into());
            }
            let previous = rows(d,k).iter().rev().find(|r| r["roundId"] == round["id"]);
            if previous.map(|r| &r["id"]).unwrap_or(&Value::Null) != &v["previousId"] {
                return Err("The review changed. Refresh before continuing.".into());
            }
            if let Some(last) = previous {
                if last["status"] == "Verified" {
                    return Err("Already verified.".into());
                }
                if reference(d,"tasks",last,"taskId")?["status"] != "Completed" {
                    return Err("Complete the corrective task before reviewing again.".into());
                }
            }
            let status = choice(v,"status",&["Verified","Correction required"])?;
            let note = s(v,"note")?;
            let mut review = json!({"roundId":round["id"],"previousId":v["previousId"],
                "actorId":reviewer,"date":today,"status":status,"note":note});
            if status == "Correction required" {
                let due = date(v,"dueDate")?;
                if due.as_str() < round["date"].as_str().unwrap_or("") {
                    return Err("The due date cannot precede the field round.".into());
                }
                let task = apply_inner(d, "tasks", &json!({"name":note,"dueDate":due,
                    "owner":s(v,"owner")?,"pondId":round["pondId"]}), actor)?;
                review["taskId"] = task["id"].clone();
            }
            review
        }
        "tasks" => {
            let p = reference(d, "ponds", v, "pondId")?;
            json!({"pondId":p["id"],"name":s(v,"name")?,"dueDate":date(v,"dueDate")?,"owner":s(v,"owner")?,"status":"Pending"})
        }
        "devices" => {
            let p = reference(d, "ponds", v, "pondId")?;
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            json!({"name":name,"pondId":p["id"],"protocol":choice(v,"protocol",&["HTTP gateway","MQTT adapter","Manual","Camera gateway","Sonar gateway"] )?,"status":"Not connected"})
        }
        _ => return Err("Unknown or read-only register.".into()),
    };
    if management::COST_KINDS.contains(&k)||k=="batches" {
        let mut allocation=v.clone();
        if ["feed","treatments"].contains(&k) {
            let batch=reference(d,"batches",v,"batchId")?;
            for key in ["costCentreId","projectId"] {
                if let Some(id)=management::key(&batch,key) {
                    if management::key(v,key).is_some_and(|x|x!=id) {return Err("Consumption allocation must match the batch allocation.".into());}
                    allocation[key]=json!(id);
                }
            }
        }
        let dims=management::dimensions(d,&allocation)?;
        r=commerce::merge(r,dims);
        if let Some((category,amount))=management::cost(k,&r) {management::check(d,&r,&category,amount)?;}
    }
    if [
        "payments", "receipts", "funds", "expenses", "payroll", "assets",
    ]
    .contains(&k)
        && v["bankAccountId"].as_str().is_some_and(|s| !s.is_empty())
    {
        r["bankAccountId"] = v["bankAccountId"].clone();
    }
    r["id"] = json!(rid);
    r["createdAt"] = json!(now());
    r["createdBy"] = json!(actor);
    push(d, k, r.clone());
    if k == "harvests" {
        let bid = r["batchId"].as_str().unwrap();
        if live_count(d, bid) == 0.0 {
            let b = d["batches"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|b| b["id"] == bid)
                .unwrap();
            b["closed"] = json!(true);
        }
    }
    push(
        d,
        "audit",
        json!({"id":id(),"at":now(),"actor":actor,"action":"Created","register":k,"recordId":rid}),
    );
    Ok(r)
}
pub fn set_status(d: &mut Value, k: &str, key: &str, v: &Value, actor: &str) -> Result<()> {
    if k != "tasks" && k != "maintenance" {
        return Err("This register is append-only.".into());
    }
    if k=="maintenance" && (find(d,k,key)?["intervalDays"].as_i64().unwrap_or(0)>0 ||
        rows(d,"serviceEvents").iter().any(|e|e["jobId"]==key)) {
        return Err("Use the service board to record this job.".into());
    }
    let status = choice(v, "status", &["Pending", "Completed"])?;
    if k == "tasks" && status == "Pending" && rows(d,"roundReviews").iter().any(|r|
        r["taskId"] == key && rows(d,"roundReviews").iter().any(|next| next["previousId"] == r["id"])) {
        return Err("Reviewed corrections cannot be reopened. Create a new task.".into());
    }
    let r = d[k]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == key)
        .ok_or("Record not found.")?;
    r["status"] = json!(status);
    push(
        d,
        "audit",
        json!({"id":id(),"at":now(),"actor":actor,"action":format!("Status: {status}"),"register":k,"recordId":key}),
    );
    Ok(())
}
#[cfg(test)]
#[path = "domain_tests.rs"]
mod tests;
pub fn update_master(d: &mut Value, k: &str, key: &str, v: &Value, actor: &str) -> Result<()> {
    if !["costCentres", "projects", "ponds", "suppliers", "customers", "employees"].contains(&k) {
        return Err("Posted transactions cannot be edited.".into());
    }
    let mut record = find(d, k, key)?;
    let name = s(v, "name")?;
    if rows(d, k).iter().any(|r| {
        r["id"] != key && r["name"].as_str().unwrap_or("").to_lowercase() == name.to_lowercase()
    }) {
        return Err("That name already exists.".into());
    }
    if management::KINDS.contains(&k) {
        let revised=management::master(d,k,v,Some(key))?;
        record=commerce::merge(record,revised);
    }
    record["name"] = json!(name);
    match k {
        "costCentres" | "projects" => {},
        "ponds" => {
            record["species"] = json!(s(v, "species")?);
            record["area"] = json!(n(v, "area", 0.000001, 1e6)?);
            unit_layout(d,v,&mut record,Some(key))?;
            record["oxygenMin"] = json!(n(v, "oxygenMin", 0.1, 20.0)?);
        }
        "employees" => {
            record["jobTitle"] = json!(s(v, "jobTitle")?);
            record["contact"] = json!(s(v, "contact")?);
            record["dailyRatePaise"] = json!(paise(v, "dailyRate")?);
        }
        _ => record["contact"] = json!(s(v, "contact")?),
    }
    record["updatedAt"] = json!(now());
    let existing = d[k]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == key)
        .unwrap();
    *existing = record;
    push(
        d,
        "audit",
        json!({"id":id(),"at":now(),"actor":actor,"action":"Updated","register":k,"recordId":key}),
    );
    Ok(())
}
/// Financial corrections preserve original records and append opposite journal lines.
pub fn reverse_financial(
    d: &mut Value,
    k: &str,
    key: &str,
    on: &str,
    reason: &str,
    actor: &str,
) -> Result<Value> {
    let mut next = d.clone();
    let result = reverse_inner(&mut next, k, key, on, reason, actor)?;
    *d = next;
    Ok(result)
}
fn reverse_inner(
    d: &mut Value,
    k: &str,
    key: &str,
    on: &str,
    reason: &str,
    actor: &str,
) -> Result<Value> {
    if ![
        "legalEntities","taxRules","invoiceTaxes","taxRemittances","taxReturnReviews",
        "biologicalPolicies","batchCostAllocations","harvestCostTransfers","saleCostReleases",
        "payrollRuleSets",
    "payrollRules",
    "payrollRuns",
        "payrollSettlements",
        "payrollRemittances",
        "purchaseRequisitions",
        "goodsReceipts",
        "purchaseOrders",
        "salesOrders",
    "salesReservations",
    "dispatches",
    "deliveries",
        "purchases",
        "payments",
        "sales",
        "receipts",
        "expenses",
        "funds",
        "payroll",
        "assets",
        "stockAdjustments",
        "inventory",
    ]
    .contains(&k)
        && ![
            "journalAdjustments",
            "bankStatements",
            "bankReconciliations",
            "depreciationSchedules",
            "depreciationEntries",
            "customerCreditNotes",
            "supplierDebitNotes",
            "customerRefunds",
            "supplierRefunds",
        ]
        .contains(&k)
    {
        return Err("This transaction type does not support financial reversal.".into());
    }
    if k=="stockAdjustments" && rows(d,"serviceEvents").iter().any(|r|r["issueId"]==key) {
        return Err("This parts issue is linked to a completed service.".into());
    }
    let original = find(d, k, key)?;
    commerce::reverse_checks(d, k, key)?;
    finance::reverse_checks(d, k, key, &original)?;
    payroll::reverse_checks(d, k, key)?;
    biological::reverse_checks(d,k,key)?;
    tax::reverse_checks(d,k,key)?;
    payroll_rules::reverse_checks(d,k,key)?;
    if k == "purchaseOrders" && sum(d, "purchases", "purchaseOrderId", key, "quantity") > 0.0 {
        return Err("Reverse linked receipts before cancelling this purchase order.".into());
    }
    if k == "salesOrders" && sum(d, "sales", "salesOrderId", key, "weight") > 0.0 {
        return Err("Reverse linked invoices before cancelling this sales order.".into());
    }
    if original["reversed"] == true {
        return Err("This record is already reversed.".into());
    }
    if on
        < original["date"]
            .as_str()
            .or(original["createdAt"].as_str().and_then(|s| s.get(..10)))
            .unwrap_or("")
    {
        return Err("Reversal date cannot precede the original transaction.".into());
    }
    if k == "purchases" && sum(d, "payments", "purchaseId", key, "amountPaise") > 0.0 {
        return Err("Reverse supplier payments before reversing this purchase.".into());
    }
    if k == "sales" && sum(d, "receipts", "saleId", key, "amountPaise") > 0.0 {
        return Err("Reverse customer receipts before reversing this sale.".into());
    }
    if (["purchases", "stockAdjustments", "inventory", "goodsReceipts"].contains(&k))
        && !(k == "purchases" && original["goodsReceiptId"].is_string()) {
        let itemid = if k == "inventory" {
            key
        } else {
            original["itemId"]
                .as_str()
                .ok_or("Stock item reference missing.")?
        };
        let item = find(d, "inventory", itemid)?;
        for collection in ["purchases", "goodsReceipts", "feed", "treatments", "stockAdjustments"] {
            if rows(d, collection).iter().any(|r| {
                r["id"] != key
                    && !(collection == "purchases" && r["goodsReceiptId"].is_string())
                    && r["itemId"] == itemid
                    && r["reversed"] != true
                    && r["createdAt"].as_str().unwrap_or("")
                        >= original["createdAt"].as_str().unwrap_or("")
            }) {
                return Err("Later stock movements must be resolved before this transaction can be reversed.".into());
            }
        }
        let (qty, value, increase) = match k {
            "inventory" => (
                item["quantity"].as_f64().unwrap_or(0.0),
                item["valuePaise"].as_i64().unwrap_or(0),
                false,
            ),
            "purchases" | "goodsReceipts" => (
                original["quantity"].as_f64().unwrap_or(0.0),
                original["amountPaise"].as_i64().unwrap_or(0),
                false,
            ),
            _ => (
                original["quantity"].as_f64().unwrap_or(0.0),
                original["costPaise"].as_i64().unwrap_or(0),
                original["direction"] == "Decrease",
            ),
        };
        let mut quantity = item["quantity"].as_f64().unwrap_or(0.0);
        let mut total = item["valuePaise"].as_i64().unwrap_or(0);
        if increase {
            quantity += qty;
            total = total.checked_add(value).ok_or("Stock value overflow.")?;
        } else {
            if qty > quantity || value > total {
                return Err("Available stock/value is insufficient for this reversal.".into());
            }
            quantity -= qty;
            total -= value;
        }
        let r = d["inventory"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == itemid)
            .unwrap();
        r["quantity"] = json!(quantity);
        r["valuePaise"] = json!(total);
    }
    if k == "assets" && rows(d, "maintenance").iter().any(|m| m["assetId"] == key) {
        return Err("An asset with maintenance history cannot be reversed.".into());
    }
    let id = id();
    let lines = rows(d, "journal")
        .iter()
        .filter(|r| r["sourceId"] == key)
        .cloned()
        .collect::<Vec<_>>();
    for line in lines {
        push(
            d,
            "journal",
            json!({"id":crate::domain::id(),"sourceId":id,"date":on,"account":line["account"],"debitPaise":line["creditPaise"],"creditPaise":line["debitPaise"]}),
        );
    }
    let record = d[k]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == key)
        .unwrap();
    record["reversed"] = json!(true);
    record["reversalId"] = json!(id);
    record["reversedAt"] = json!(now());
    let reversal = json!({"id":id,"kind":k,"sourceId":key,"date":on,"reason":reason,"createdAt":now(),"createdBy":actor});
    push(d, "reversals", reversal.clone());
    push(
        d,
        "audit",
        json!({"id":crate::domain::id(),"at":now(),"actor":actor,"action":"Reversed","register":k,"recordId":key,"reason":reason}),
    );
    Ok(reversal)
}

pub fn ensure_masters(d: &mut Value) {
    finance::bootstrap(d)
}
pub fn document_balance(d: &Value, k: &str, key: &str) -> Result<i64> {
    finance::outstanding(d, k, key)
}

pub fn harvest_outlooks(d: &Value) -> Result<Value> {
    harvest::all_outlooks(d)
}

pub fn cost_summary(d:&Value)->Result<Value> {management::summary(d)}

pub fn prepare_document(d:&Value,k:&str,v:&Value)->Result<Value> {if k=="payrollRuns" {payroll_rules::freeze(d,v)} else {Ok(v.clone())}}
pub fn payroll_preview(d:&Value,v:&Value)->Result<Value> {payroll_rules::calculate(d,v)}
