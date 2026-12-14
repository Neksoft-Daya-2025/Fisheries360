use super::*;
use chrono::{Datelike, Months};
pub const KINDS: &[&str] = &[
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
];
pub fn bootstrap(d: &mut Value) {
    let base = [
        ("1000", "Cash / bank", "Asset"),
        ("1100", "Inventory", "Asset"),
        ("1130", "GST input recoverable", "Asset"),
        ("2200", "GST output payable", "Liability"),
        ("2210", "Supplier withholding payable", "Liability"),
        ("1110", "Biological work in progress", "Asset"),
        ("1120", "Harvest inventory", "Asset"),
        ("5020", "Fish cost of sales", "Expense"),
        ("1200", "Accounts receivable", "Asset"),
        ("1500", "Fixed assets", "Asset"),
        ("1590", "Accumulated depreciation", "Asset"),
        ("2000", "Accounts payable", "Liability"),
        ("2050", "Goods received not invoiced", "Liability"),
        ("2100", "Wages payable", "Liability"),
        ("2110", "Payroll deductions payable", "Liability"),
        ("2120", "Employer contributions payable", "Liability"),
        ("5110", "Employer contributions expense", "Expense"),
        ("3000", "Opening equity", "Equity"),
        ("3100", "Capital contributions", "Equity"),
        ("4000", "Sales revenue", "Income"),
        ("4090", "Sales returns", "Income"),
        ("4500", "Purchase return variance income", "Income"),
        ("5000", "Feed expense", "Expense"),
        ("5010", "Treatment expense", "Expense"),
        ("5100", "Wages expense", "Expense"),
        ("5200", "Electricity expense", "Expense"),
        ("5210", "Fuel expense", "Expense"),
        ("5220", "Repairs expense", "Expense"),
        ("5230", "Transport expense", "Expense"),
        ("5240", "Rent expense", "Expense"),
        ("5290", "Other expense", "Expense"),
        ("5300", "Inventory adjustment expense", "Expense"),
        ("5400", "Depreciation expense", "Expense"),
        ("5500", "Purchase return variance expense", "Expense"),
    ];
    for (code, name, class) in base {
        if rows(d, "accounts").iter().any(|a| a["name"] == name) {
            continue;
        }
        let mut available_code = code.to_string();
        let mut suffix = 0;
        while rows(d, "accounts")
            .iter()
            .any(|a| a["code"] == available_code)
        {
            suffix += 1;
            available_code = format!("SYS-{code}-{suffix}");
        }
        push(
            d,
            "accounts",
            json!({"id":format!("coa-{code}"),"code":available_code,"name":name,"class":class,"active":true,"system":true}),
        );
    }
}
pub fn cash_account(d: &Value, v: &Value) -> Result<String> {
    if let Some(key) = v["bankAccountId"].as_str().filter(|s| !s.is_empty()) {
        let b = find(d, "bankAccounts", key)?;
        Ok(b["ledgerAccount"].as_str().unwrap().into())
    } else {
        Ok("Cash / bank".into())
    }
}
pub fn outstanding(d: &Value, kind: &str, key: &str) -> Result<i64> {
    let r = find(d, kind, key)?;
    let amount = r["amountPaise"].as_i64().unwrap_or(0)+tax::adjustment(d,kind,key);
    Ok(if kind == "sales" {
        amount
            - sum(d, "customerCreditNotes", "saleId", key, "amountPaise") as i64
            - sum(d, "receipts", "saleId", key, "amountPaise") as i64
            + sum(d, "customerRefunds", "saleId", key, "amountPaise") as i64
    } else {
        amount
            - sum(d, "supplierDebitNotes", "purchaseId", key, "amountPaise") as i64
            - sum(d, "payments", "purchaseId", key, "amountPaise") as i64
            + sum(d, "supplierRefunds", "purchaseId", key, "amountPaise") as i64
    })
}
pub fn returned_weight(d: &Value, harvest: &str) -> f64 {
    rows(d, "customerCreditNotes")
        .iter()
        .filter(|r| {
            r["reversed"] != true && r["harvestId"] == harvest && r["disposition"] == "Restock"
        })
        .map(|r| r["weight"].as_f64().unwrap_or(0.0))
        .sum()
}
fn line(d: &mut Value, source: &str, on: &str, account: &str, debit: i64, credit: i64) {
    if debit == 0 && credit == 0 {
        return;
    }
    push(
        d,
        "journal",
        json!({"id":id(),"sourceId":source,"date":on,"account":account,"debitPaise":debit,"creditPaise":credit}),
    );
}
fn statement(d: &Value, v: &Value) -> Result<Value> {
    let bank = reference(d, "bankAccounts", v, "bankAccountId")?;
    let on = date(v, "date")?;
    let reference = s(v, "reference")?;
    if rows(d, "bankStatements").iter().any(|r| {
        r["bankAccountId"] == bank["id"] && r["reference"] == reference && r["reversed"] != true
    }) {
        return Err("Bank statement reference already exists in this bank account.".into());
    }
    let amount = paise(v, "amount")?;
    let direction = choice(v, "direction", &["Credit", "Debit"])?;
    Ok(
        json!({"bankAccountId":bank["id"],"date":on,"reference":reference,"direction":direction,"amountPaise":amount,"signedPaise":if direction=="Credit"{amount}else{-amount}}),
    )
}
pub fn apply(d: &mut Value, k: &str, v: &Value, rid: &str, actor: &str) -> Result<Value> {
    let on = date(v, "date")?;
    match k {
        "accounts" => {
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            if name.starts_with("Bank / ") {
                return Err("Create bank ledger accounts through Bank accounts.".into());
            }
            let code = s(v, "code")?;
            if !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                || rows(d, k).iter().any(|r| r["code"] == code)
            {
                return Err("Use a unique alphanumeric account code.".into());
            }
            Ok(
                json!({"date":on,"name":name,"code":code,"class":choice(v,"class",&["Asset","Liability","Equity","Income","Expense"] )?,"active":true,"system":false}),
            )
        }
        "accountStatuses" => {
            let account = reference(d, "accounts", v, "accountId")?;
            if account["system"] == true {
                return Err("System/control accounts cannot be deactivated.".into());
            }
            let active = choice(v, "status", &["Active", "Inactive"])? == "Active";
            let reason = s(v, "reason")?;
            let balance = rows(d, "journal")
                .iter()
                .filter(|r| r["account"] == account["name"])
                .map(|r| r["debitPaise"].as_i64().unwrap() - r["creditPaise"].as_i64().unwrap())
                .sum::<i64>();
            if !active && balance != 0 {
                return Err("Clear the account balance before deactivation.".into());
            }
            let target = d["accounts"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == account["id"])
                .unwrap();
            target["active"] = json!(active);
            Ok(
                json!({"date":on,"accountId":account["id"],"status":if active{"Active"}else{"Inactive"},"reason":reason}),
            )
        }
        "journalAdjustments" => {
            let debit = reference(d, "accounts", v, "debitAccountId")?;
            let credit = reference(d, "accounts", v, "creditAccountId")?;
            if debit["id"] == credit["id"] {
                return Err("Debit and credit accounts must differ.".into());
            }
            for a in [&debit, &credit] {
                if a["active"] != true {
                    return Err("Inactive accounts cannot receive postings.".into());
                }
                if [
                    "Inventory",
                    "GST input recoverable",
                    "GST output payable",
                    "Supplier withholding payable",
                    "Biological work in progress",
                    "Harvest inventory",
                    "Goods received not invoiced",
                    "Accounts payable",
                    "Accounts receivable",
                    "Fixed assets",
                    "Accumulated depreciation",
                    "Wages payable",
                    "Payroll deductions payable",
                    "Employer contributions payable",
                ]
                .contains(&a["name"].as_str().unwrap_or(""))
                {
                    return Err("Use the related inventory, settlement or asset workflow for control accounts.".into());
                }
            }
            let amount = paise(v, "amount")?;
            post(
                d,
                rid,
                &on,
                debit["name"].as_str().unwrap(),
                credit["name"].as_str().unwrap(),
                amount,
            );
            Ok(
                json!({"date":on,"debitAccountId":debit["id"],"creditAccountId":credit["id"],"amountPaise":amount,"reason":s(v,"reason")?}),
            )
        }
        "bankAccounts" => {
            let name = s(v, "name")?;
            unique(d, k, &name)?;
            let last = s(v, "lastFour")?;
            if last.len() != 4 || !last.chars().all(|c| c.is_ascii_digit()) {
                return Err("Provide only the account's last four digits.".into());
            }
            let opening = (n(v, "statementOpening", 0.0, 1e9)? * 100.0).round() as i64;
            let ledger = format!("Bank / {name}");
            push(
                d,
                "accounts",
                json!({"id":id(),"code":format!("BANK-{}",&rid[..8]),"name":ledger,"class":"Asset","active":true,"system":true}),
            );
            Ok(
                json!({"date":on,"name":name,"bankName":s(v,"bankName")?,"lastFour":last,"ledgerAccount":ledger,"statementOpeningPaise":opening}),
            )
        }
        "bankStatements" => statement(d, v),
        "bankStatementImports" => {
            let bank = reference(d, "bankAccounts", v, "bankAccountId")?;
            let reference = s(v, "reference")?;
            if rows(d, k)
                .iter()
                .any(|r| r["bankAccountId"] == bank["id"] && r["reference"] == reference)
            {
                return Err("Statement import reference already exists.".into());
            }
            let entries = v["lines"]
                .as_array()
                .filter(|a| !a.is_empty() && a.len() <= 50)
                .ok_or("Import between one and fifty statement lines per batch.")?;
            for entry in entries {
                let mut input = entry.clone();
                input["bankAccountId"] = bank["id"].clone();
                let mut r = statement(d, &input)?;
                if r["date"].as_str().unwrap() > on.as_str() {
                    return Err("Statement lines cannot be dated after their import date.".into());
                }
                r["id"] = json!(id());
                r["importId"] = json!(rid);
                r["createdAt"] = json!(now());
                r["createdBy"] = json!(actor);
                push(d, "bankStatements", r);
            }
            Ok(
                json!({"date":on,"bankAccountId":bank["id"],"reference":reference,"lineCount":entries.len()}),
            )
        }
        "bankStatementVoids" => {
            let source = reference(d, "bankStatements", v, "statementId")?;
            after(&on, &source)?;
            if rows(d, "bankReconciliations")
                .iter()
                .any(|r| r["statementId"] == source["id"] && r["reversed"] != true)
            {
                return Err("Unmatch this statement line before voiding it.".into());
            }
            let reason = s(v, "reason")?;
            let r = d["bankStatements"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == source["id"])
                .unwrap();
            r["reversed"] = json!(true);
            r["reversalId"] = json!(rid);
            push(
                d,
                "reversals",
                json!({"id":id(),"kind":"bankStatements","sourceId":source["id"],"date":on,"reason":reason,"createdAt":now(),"createdBy":actor}),
            );
            Ok(json!({"date":on,"statementId":source["id"],"reason":reason}))
        }
        "bankReconciliations" => {
            let bank = reference(d, "bankAccounts", v, "bankAccountId")?;
            let statement = reference(d, "bankStatements", v, "statementId")?;
            let journal = reference(d, "journal", v, "journalLineId")?;
            if bank["id"] != statement["bankAccountId"]
                || journal["account"] != bank["ledgerAccount"]
            {
                return Err(
                    "Statement and book entry must belong to the selected bank account.".into(),
                );
            }
            after(&on, &statement)?;
            after(&on, &journal)?;
            let signed =
                journal["debitPaise"].as_i64().unwrap() - journal["creditPaise"].as_i64().unwrap();
            if signed != statement["signedPaise"].as_i64().unwrap() {
                return Err("Bank and book amounts/directions do not match.".into());
            }
            if rows(d, k).iter().any(|r| {
                r["reversed"] != true
                    && (r["statementId"] == statement["id"] || r["journalLineId"] == journal["id"])
            }) {
                return Err("This bank statement or journal entry is already reconciled.".into());
            }
            Ok(
                json!({"date":on,"bankAccountId":bank["id"],"statementId":statement["id"],"journalLineId":journal["id"],"reason":s(v,"reason")?}),
            )
        }
        "depreciationSchedules" => {
            let asset = reference(d, "assets", v, "assetId")?;
            after(&on, &asset)?;
            if rows(d, k)
                .iter()
                .any(|s| s["assetId"] == asset["id"] && s["reversed"] != true)
            {
                return Err(
                    "An active depreciation schedule already exists for this asset.".into(),
                );
            }
            let months = whole(v, "lifeMonths")?;
            if months > 600.0 {
                return Err("Useful life cannot exceed 600 months.".into());
            }
            let salvage = (n(v, "salvage", 0.0, 1e9)? * 100.0).round() as i64;
            if salvage >= asset["amountPaise"].as_i64().unwrap() {
                return Err("Salvage must be below acquisition cost.".into());
            }
            Ok(
                json!({"date":on,"assetId":asset["id"],"lifeMonths":months as i64,"salvagePaise":salvage,"costPaise":asset["amountPaise"],"method":"Straight line"}),
            )
        }
        "depreciationEntries" => {
            let schedule = reference(d, "depreciationSchedules", v, "scheduleId")?;
            let asset = find(d, "assets", schedule["assetId"].as_str().unwrap())?;
            let prior = rows(d, k)
                .iter()
                .filter(|r| r["scheduleId"] == schedule["id"] && r["reversed"] != true)
                .count() as u32;
            let months = schedule["lifeMonths"].as_i64().unwrap() as u32;
            if prior >= months {
                return Err("The asset is fully depreciated to its salvage value.".into());
            }
            let start = NaiveDate::parse_from_str(schedule["date"].as_str().unwrap(), "%Y-%m-%d")
                .unwrap()
                .with_day(1)
                .unwrap();
            let period = start
                .checked_add_months(Months::new(prior))
                .ok_or("Depreciation date is out of range.")?;
            let end = period
                .checked_add_months(Months::new(1))
                .and_then(|d| d.pred_opt())
                .ok_or("Depreciation date is out of range.")?;
            if on != end.format("%Y-%m-%d").to_string() {
                return Err(format!("The next depreciation posting date is {}.", end));
            }
            if end > Utc::now().date_naive() {
                return Err("Future depreciation periods cannot be posted.".into());
            }
            let total = schedule["costPaise"].as_i64().unwrap()
                - schedule["salvagePaise"].as_i64().unwrap();
            let amount =
                total * (prior as i64 + 1) / months as i64 - total * prior as i64 / months as i64;
            post(
                d,
                rid,
                &on,
                "Depreciation expense",
                "Accumulated depreciation",
                amount,
            );
            Ok(
                json!({"date":on,"scheduleId":schedule["id"],"assetId":asset["id"],"period":end.format("%Y-%m").to_string(),"amountPaise":amount}),
            )
        }
        "customerCreditNotes" | "supplierDebitNotes" => credit_note(d, k, v, rid, &on),
        "customerRefunds" | "supplierRefunds" => {
            let customer = k == "customerRefunds";
            let (notes, field, source_collection, sourcefield, liability) = if customer {
                (
                    "customerCreditNotes",
                    "creditNoteId",
                    "sales",
                    "saleId",
                    "Accounts receivable",
                )
            } else {
                (
                    "supplierDebitNotes",
                    "debitNoteId",
                    "purchases",
                    "purchaseId",
                    "Accounts payable",
                )
            };
            let note = reference(d, notes, v, field)?;
            let source = find(d, source_collection, note[sourcefield].as_str().unwrap())?;
            after(&on, &note)?;
            let amount = paise(v, "amount")?;
            let balance = outstanding(d, source_collection, source["id"].as_str().unwrap())?;
            let used = sum(d, k, field, note["id"].as_str().unwrap(), "amountPaise") as i64;
            if amount > note["amountPaise"].as_i64().unwrap() - used || amount > -balance {
                return Err("Refund exceeds the available counterparty credit balance.".into());
            }
            let cash = cash_account(d, v)?;
            if customer {
                post(d, rid, &on, liability, &cash, amount)
            } else {
                post(d, rid, &on, &cash, liability, amount)
            }
            Ok(
                json!({"date":on,field:note["id"],sourcefield:source["id"],"amountPaise":amount,"bankAccountId":v["bankAccountId"],"reference":s(v,"reference")?}),
            )
        }
        _ => Err("Unknown finance register.".into()),
    }
}
fn credit_note(d: &mut Value, k: &str, v: &Value, rid: &str, on: &str) -> Result<Value> {
    let customer = k == "customerCreditNotes";
    let (collection, field) = if customer {
        ("sales", "saleId")
    } else {
        ("purchases", "purchaseId")
    };
    let source = reference(d, collection, v, field)?;
    tax::adjustment_check(d,collection,source["id"].as_str().unwrap())?;
    after(on, &source)?;
    let mode = choice(v, "type", &["Return", "Allowance"])?;
    if customer&&mode=="Return"{biological::return_check(d,source["id"].as_str().unwrap())?;}
    let reason = s(v, "reason")?;
    let reference = s(v, "reference")?;
    if rows(d, k).iter().any(|r| r["reference"] == reference) {
        return Err("Credit/debit note reference already exists.".into());
    }
    let mut quantity = 0.0;
    let amount = if mode == "Return" {
        quantity = n(v, if customer { "weight" } else { "quantity" }, 0.01, 1e9)?;
        let original_qty = source[if customer { "weight" } else { "quantity" }]
            .as_f64()
            .unwrap();
        let prior_qty = sum(
            d,
            k,
            field,
            source["id"].as_str().unwrap(),
            if customer { "weight" } else { "quantity" },
        );
        if quantity > original_qty - prior_qty + 1e-8 {
            return Err("Return exceeds the remaining delivered/received quantity.".into());
        }
        (quantity
            * source[if customer {
                "unitPricePaise"
            } else {
                "unitCostPaise"
            }]
            .as_i64()
            .unwrap() as f64)
            .round() as i64
    } else {
        paise(v, "amount")?
    };
    if amount < 1
        || amount
            > source["amountPaise"].as_i64().unwrap()
                - sum(d, k, field, source["id"].as_str().unwrap(), "amountPaise") as i64
    {
        return Err("Note value exceeds the uncredited original document value.".into());
    }
    let mut r = json!({"date":on,field:source["id"],"type":mode,"amountPaise":amount,"reason":reason,"reference":reference});
    if customer {
        let disposition = if mode == "Return" {
            choice(v, "disposition", &["Quarantine", "Restock"])?
        } else {
            "Not applicable".into()
        };
        if disposition == "Restock" {
            r["inspectionReference"] = json!(s(v, "inspectionReference")?);
        }
        r["weight"] = json!(quantity);
        r["harvestId"] = source["harvestId"].clone();
        r["salesOrderId"] = source["salesOrderId"].clone();
        r["disposition"] = json!(disposition);
        post(d, rid, on, "Sales returns", "Accounts receivable", amount);
    } else {
        r["quantity"] = json!(quantity);
        r["itemId"] = source["itemId"].clone();
        r["purchaseOrderId"] = source["purchaseOrderId"].clone();
        if mode == "Return" {
            let item = find(d, "inventory", source["itemId"].as_str().unwrap())?;
            let cost = issue(d, &item, quantity)?;
            r["costPaise"] = json!(cost);
            line(d, rid, on, "Accounts payable", amount, 0);
            line(d, rid, on, "Inventory", 0, cost);
            if cost > amount {
                line(
                    d,
                    rid,
                    on,
                    "Purchase return variance expense",
                    cost - amount,
                    0,
                )
            } else {
                line(
                    d,
                    rid,
                    on,
                    "Purchase return variance income",
                    0,
                    amount - cost,
                )
            }
        } else {
            post(
                d,
                rid,
                on,
                "Accounts payable",
                "Purchase return variance income",
                amount,
            )
        }
    }
    Ok(r)
}
pub fn reverse_checks(d: &mut Value, k: &str, key: &str, original: &Value) -> Result<()> {
    if k == "sales" && sum(d, "customerCreditNotes", "saleId", key, "amountPaise") > 0.0 {
        return Err("Reverse customer credit notes before reversing the invoice.".into());
    }
    if k == "purchases" && sum(d, "supplierDebitNotes", "purchaseId", key, "amountPaise") > 0.0 {
        return Err("Reverse supplier debit notes before reversing the bill.".into());
    }
    if k == "assets"
        && rows(d, "depreciationSchedules")
            .iter()
            .any(|r| r["assetId"] == key && r["reversed"] != true)
    {
        return Err("Reverse the depreciation schedule before reversing the asset.".into());
    }
    if k == "depreciationSchedules"
        && sum(d, "depreciationEntries", "scheduleId", key, "amountPaise") > 0.0
    {
        return Err("Reverse depreciation postings before reversing their schedule.".into());
    }
    if k == "depreciationEntries"
        && rows(d, k).iter().any(|r| {
            r["scheduleId"] == original["scheduleId"]
                && r["reversed"] != true
                && r["date"].as_str().unwrap_or("") > original["date"].as_str().unwrap_or("")
        })
    {
        return Err("Reverse the latest depreciation period first.".into());
    }
    if k == "bankStatements"
        && rows(d, "bankReconciliations")
            .iter()
            .any(|r| r["statementId"] == key && r["reversed"] != true)
    {
        return Err("Unmatch the statement before reversal.".into());
    }
    if k == "customerCreditNotes" {
        if sum(d, "customerRefunds", "creditNoteId", key, "amountPaise") > 0.0 {
            return Err("Reverse refunds before reversing this credit note.".into());
        }
        if original["disposition"] == "Restock" {
            let h = find(d, "harvests", original["harvestId"].as_str().unwrap())?;
            let available = h["weight"].as_f64().unwrap()
                - sum(d, "sales", "harvestId", h["id"].as_str().unwrap(), "weight")
                + returned_weight(d, h["id"].as_str().unwrap());
            if available + 1e-8 < original["weight"].as_f64().unwrap() {
                return Err("Returned stock has been resold; resolve those sales first.".into());
            }
        }
    }
    if k == "supplierDebitNotes" {
        if sum(d, "supplierRefunds", "debitNoteId", key, "amountPaise") > 0.0 {
            return Err("Reverse supplier refunds before this debit note.".into());
        }
        if original["type"] == "Return" {
            let item = find(d, "inventory", original["itemId"].as_str().unwrap())?;
            let r = d["inventory"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == item["id"])
                .unwrap();
            r["quantity"] =
                json!(item["quantity"].as_f64().unwrap() + original["quantity"].as_f64().unwrap());
            r["valuePaise"] = json!(
                item["valuePaise"].as_i64().unwrap() + original["costPaise"].as_i64().unwrap()
            );
        }
    }
    Ok(())
}
