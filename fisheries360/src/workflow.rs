use crate::{
    auth, domain, enterprise, internal, invalid, policy, read, storage, ApiError, ApiResult,
};
use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS approval_documents(id TEXT PRIMARY KEY,farm_id INTEGER NOT NULL REFERENCES farms(id),number TEXT NOT NULL,kind TEXT NOT NULL,payload TEXT NOT NULL CHECK(json_valid(payload)),status TEXT NOT NULL CHECK(status IN('Draft','Submitted','Approved','Rejected','Posted','Cancelled')),version INTEGER NOT NULL DEFAULT 1,maker_id INTEGER NOT NULL REFERENCES users(id),maker TEXT NOT NULL,reviewer_id INTEGER,reviewer TEXT,reason TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,record_id TEXT,request_key TEXT NOT NULL,request_hash TEXT NOT NULL,UNIQUE(farm_id,maker_id,request_key),UNIQUE(farm_id,number));CREATE INDEX IF NOT EXISTS approvals_by_farm_status ON approval_documents(farm_id,status,created_at);CREATE TABLE IF NOT EXISTS document_sequences(farm_id INTEGER NOT NULL,kind TEXT NOT NULL,month TEXT NOT NULL,counter INTEGER NOT NULL,PRIMARY KEY(farm_id,kind,month));CREATE TABLE IF NOT EXISTS fiscal_periods(farm_id INTEGER NOT NULL REFERENCES farms(id),month TEXT NOT NULL,closed INTEGER NOT NULL,actor TEXT NOT NULL,reason TEXT NOT NULL,changed_at TEXT NOT NULL,version INTEGER NOT NULL DEFAULT 1,PRIMARY KEY(farm_id,month));").map_err(internal)?;
    Ok(())
}
pub const CONTROLLED_KINDS: &[&str] = &[
    "legalEntities","taxRules","invoiceTaxes","taxRemittances","taxReturnReviews",
    "biologicalPolicies","batchCostAllocations","harvestCostTransfers","saleCostReleases",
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
        "purchases",
        "payments",
        "sales",
        "receipts",
        "expenses",
        "funds",
        "payroll",
        "assets",
        "stockAdjustments",
    ];
pub fn controlled(kind: &str, payload: &Value) -> bool {
    CONTROLLED_KINDS
    .contains(&kind)
        || (kind == "inventory" && payload["quantity"].as_f64().unwrap_or(0.0) > 0.0)
}
pub fn posting_date(kind: &str, v: &Value) -> ApiResult<String> {
    let on = if kind == "inventory" {
        chrono::Utc::now().format("%Y-%m-%d").to_string()
    } else {
        domain::s(v, "date").map_err(invalid)?
    };
    let d = chrono::NaiveDate::parse_from_str(&on, "%Y-%m-%d")
        .map_err(|_| invalid("A valid posting date is required."))?;
    if d.format("%Y-%m-%d").to_string() != on {
        return Err(invalid("Use YYYY-MM-DD for the posting date."));
    }
    Ok(on)
}
pub fn open_period(c: &Connection, farm: i64, on: &str) -> ApiResult<()> {
    let month = on
        .get(..7)
        .ok_or_else(|| invalid("Invalid posting date."))?;
    let closed: bool = c
        .query_row(
            "SELECT closed FROM fiscal_periods WHERE farm_id=?1 AND month=?2",
            params![farm, month],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?
        .unwrap_or(false);
    if closed {
        Err(ApiError(
            StatusCode::CONFLICT,
            format!("Posting period {month} is closed."),
        ))
    } else {
        Ok(())
    }
}
fn conflict(message: &str) -> ApiError {
    ApiError(StatusCode::CONFLICT, message.into())
}
pub fn get(c: &Connection, farm: i64, id: &str) -> ApiResult<Value> {
    let mut stmt=c.prepare("SELECT id,number,kind,payload,status,version,maker_id,maker,reviewer_id,reviewer,reason,created_at,updated_at,record_id FROM approval_documents WHERE farm_id=?1 AND id=?2").map_err(internal)?;
    stmt.query_row(params![farm,id],|r|{let p:String=r.get(3)?;Ok(json!({"id":r.get::<_,String>(0)?,"number":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"payload":serde_json::from_str::<Value>(&p).unwrap_or(json!({})),"status":r.get::<_,String>(4)?,"version":r.get::<_,i64>(5)?,"makerId":r.get::<_,i64>(6)?,"maker":r.get::<_,String>(7)?,"reviewerId":r.get::<_,Option<i64>>(8)?,"reviewer":r.get::<_,Option<String>>(9)?,"reason":r.get::<_,String>(10)?,"createdAt":r.get::<_,String>(11)?,"updatedAt":r.get::<_,String>(12)?,"recordId":r.get::<_,Option<String>>(13)?}))}).optional().map_err(internal)?.ok_or(ApiError(StatusCode::NOT_FOUND,"Approval document not found in this farm.".into()))
}
fn source_kind(c: &Connection, farm: i64, kind: &str, payload: &Value) -> ApiResult<String> {
    if kind == "reversal" {
        let original = get(c, farm, &domain::s(payload, "documentId").map_err(invalid)?)?;
        if original["kind"] == "reversal" {
            return Err(invalid("A reversal cannot itself be reversed."));
        }
        Ok(original["kind"].as_str().unwrap().into())
    } else {
        Ok(kind.into())
    }
}
pub fn view(c: &Connection, u: &auth::User, farm: i64, doc: &Value) -> ApiResult<()> {
    let kind = source_kind(c, farm, doc["kind"].as_str().unwrap_or(""), &doc["payload"])?;
    policy::record(c, u, farm, &kind, "read")?;
    let res = policy::resource(&kind).ok_or_else(|| invalid("Unknown register."))?;
    let controls = ["create", "approve", "post", "reverse"];
    if policy::can(c, u, farm, "finance.read")?
        || controls
            .iter()
            .any(|a| policy::can(c, u, farm, &format!("{res}.{a}")).unwrap_or(false))
    {
        Ok(())
    } else {
        Err(ApiError(
            StatusCode::FORBIDDEN,
            "Financial document access is not granted.".into(),
        ))
    }
}
fn preflight(c: &Connection, farm: i64, kind: &str, payload: &Value, actor: &str) -> ApiResult<()> {
    let on = posting_date(kind, payload)?;
    open_period(c, farm, &on)?;
    let mut doc = read(c, farm)?;
    if kind == "purchases"
        && payload["purchaseOrderId"]
            .as_str()
            .is_none_or(|s| s.is_empty())
    {
        return Err(invalid(
            "Select an approved purchase order before recording a receipt/bill.",
        ));
    }
    if kind == "sales"
        && payload["salesOrderId"]
            .as_str()
            .is_none_or(|s| s.is_empty())
    {
        return Err(invalid("Select an approved sales order before invoicing."));
    }
    if kind == "reversal" {
        let original = get(c, farm, &domain::s(payload, "documentId").map_err(invalid)?)?;
        if original["status"] != "Posted" {
            return Err(conflict("Only posted documents can be reversed."));
        }
        domain::reverse_financial(
            &mut doc,
            original["kind"].as_str().unwrap(),
            original["recordId"].as_str().unwrap_or(""),
            &on,
            &domain::s(payload, "reason").map_err(invalid)?,
            actor,
        )
        .map_err(invalid)?;
    } else {
        domain::apply(&mut doc, kind, payload, actor).map_err(invalid)?;
    }
    Ok(())
}
pub fn create(c: &Connection, u: &auth::User, farm: i64, v: &Value) -> ApiResult<Value> {
    let kind = domain::s(v, "kind").map_err(invalid)?;
    let payload = &v["payload"];
    if kind != "reversal" && !controlled(&kind, payload) {
        return Err(invalid(
            "This record does not use financial approval documents.",
        ));
    }
    let source = source_kind(c, farm, &kind, payload)?;
    policy::record(
        c,
        u,
        farm,
        &source,
        if kind == "reversal" {
            "reverse"
        } else {
            "create"
        },
    )?;
    let key = domain::s(v, "idempotencyKey").map_err(invalid)?;
    let hash = auth::digest(&json!([kind, payload]).to_string());
    let existing:Option<(String,String)>=c.query_row("SELECT id,request_hash FROM approval_documents WHERE farm_id=?1 AND maker_id=?2 AND request_key=?3",params![farm,u.id,key],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;
    if let Some((id, old)) = existing {
        if old != hash {
            return Err(conflict(
                "The idempotency key was already used for a different document.",
            ));
        }
        return get(c, farm, &id);
    }
    let prepared=prepare_payload(c,farm,&kind,payload)?;
    let payload=&prepared;
    preflight(c, farm, &kind, payload, &u.name)?;
    let id = domain::id();
    let month = chrono::Utc::now().format("%Y%m").to_string();
    let count:i64=c.query_row("INSERT INTO document_sequences(farm_id,kind,month,counter)VALUES(?1,?2,?3,1)ON CONFLICT(farm_id,kind,month)DO UPDATE SET counter=counter+1 RETURNING counter",params![farm,kind,month],|r|r.get(0)).map_err(internal)?;
    let number = format!("F{farm}-{}-{month}-{count:05}", kind.to_uppercase());
    let now = domain::now();
    c.execute("INSERT INTO approval_documents(id,farm_id,number,kind,payload,status,maker_id,maker,created_at,updated_at,request_key,request_hash)VALUES(?1,?2,?3,?4,?5,'Draft',?6,?7,?8,?8,?9,?10)",params![id,farm,number,kind,payload.to_string(),u.id,u.name,now,key,hash]).map_err(internal)?;
    enterprise::event(
        c,
        u,
        Some(farm),
        "document.created",
        &id,
        json!({"number":number,"kind":kind}),
    )?;
    get(c, farm, &id)
}
pub fn change(
    c: &Connection,
    u: &auth::User,
    farm: i64,
    id: &str,
    action: &str,
    v: &Value,
) -> ApiResult<Value> {
    let doc = get(c, farm, id)?;
    let kind = doc["kind"].as_str().unwrap();
    let source = source_kind(c, farm, kind, &doc["payload"])?;
    view(c, u, farm, &doc)?;
    let status = doc["status"].as_str().unwrap();
    if action == "post" && status == "Posted" {
        policy::record(c, u, farm, &source, "post")?;
        return Ok(doc);
    }
    let version = v["expectedVersion"]
        .as_i64()
        .ok_or_else(|| invalid("Expected document version is required."))?;
    if doc["version"].as_i64() != Some(version) {
        return Err(conflict(
            "This document changed. Refresh before continuing.",
        ));
    }
    let maker = doc["makerId"].as_i64() == Some(u.id);
    let mut reviewer: Option<i64> = doc["reviewerId"].as_i64();
    let mut reviewer_name = doc["reviewer"].as_str().map(str::to_owned);
    let mut reason = doc["reason"].as_str().unwrap_or("").to_string();
    let mut payload = doc["payload"].clone();
    let mut record_id = doc["recordId"].as_str().map(str::to_owned);
    let next = match action {
        "edit" => {
            policy::record(
                c,
                u,
                farm,
                &source,
                if kind == "reversal" {
                    "reverse"
                } else {
                    "create"
                },
            )?;
            if !maker || !["Draft", "Rejected"].contains(&status) {
                return Err(conflict(
                    "Only the maker may edit a draft or rejected document.",
                ));
            }
            payload = v["payload"].clone();
            if kind == "reversal" && payload["documentId"] != doc["payload"]["documentId"] {
                return Err(invalid("A reversal cannot change its source document."));
            }
            payload=prepare_payload(c,farm,kind,&payload)?;
            preflight(c, farm, kind, &payload, &u.name)?;
            reviewer = None;
            reviewer_name = None;
            reason.clear();
            "Draft"
        }
        "submit" => {
            policy::record(
                c,
                u,
                farm,
                &source,
                if kind == "reversal" {
                    "reverse"
                } else {
                    "create"
                },
            )?;
            if !maker || status != "Draft" {
                return Err(conflict("Only the maker may submit a draft."));
            }
            preflight(c, farm, kind, &payload, &u.name)?;
            "Submitted"
        }
        "approve" | "reject" => {
            policy::record(c, u, farm, &source, "approve")?;
            if maker {
                return Err(ApiError(
                    StatusCode::FORBIDDEN,
                    "The maker cannot approve or review their own document.".into(),
                ));
            }
            if status != "Submitted" && !(action == "reject" && status == "Approved") {
                return Err(conflict("This document is not awaiting review."));
            }
            reviewer = Some(u.id);
            reviewer_name = Some(u.name.clone());
            if action == "reject" {
                reason = domain::s(v, "reason").map_err(invalid)?;
                "Rejected"
            } else {
                preflight(c, farm, kind, &payload, &u.name)?;
                "Approved"
            }
        }
        "cancel" => {
            if !maker || !["Draft", "Submitted", "Rejected"].contains(&status) {
                return Err(conflict(
                    "Only the maker can cancel an unapproved document.",
                ));
            }
            "Cancelled"
        }
        "post" => {
            policy::record(c, u, farm, &source, "post")?;
            if status != "Approved" || reviewer.is_none() || reviewer == doc["makerId"].as_i64() {
                return Err(conflict("Posting requires independent approval."));
            }
            preflight(c, farm, kind, &payload, &u.name)?;
            let on = posting_date(kind, &payload)?;
            let mut business = read(c, farm)?;
            let record = if kind == "reversal" {
                let original = get(c, farm, payload["documentId"].as_str().unwrap())?;
                domain::reverse_financial(
                    &mut business,
                    original["kind"].as_str().unwrap(),
                    original["recordId"].as_str().unwrap(),
                    &on,
                    payload["reason"].as_str().unwrap(),
                    &u.name,
                )
                .map_err(invalid)?
            } else {
                domain::apply(&mut business, kind, &payload, &u.name).map_err(invalid)?
            };
            let rid = record["id"].as_str().unwrap().to_owned();
            if kind != "reversal" {
                if let Some(r) = business[kind]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|r| r["id"] == rid)
                {
                    r["documentId"] = json!(id);
                    r["documentNumber"] = doc["number"].clone();
                }
            }
            storage::save(c, farm, &business)?;
            record_id = Some(rid);
            "Posted"
        }
        _ => return Err(invalid("Unknown document action.")),
    };
    c.execute("UPDATE approval_documents SET payload=?1,status=?2,version=version+1,reviewer_id=?3,reviewer=?4,reason=?5,record_id=?6,updated_at=?7 WHERE farm_id=?8 AND id=?9 AND version=?10",params![payload.to_string(),next,reviewer,reviewer_name,reason,record_id,domain::now(),farm,id,version]).map_err(internal)?;
    enterprise::event(
        c,
        u,
        Some(farm),
        &format!("document.{action}"),
        id,
        json!({"from":status,"to":next,"version":version+1,"reason":reason}),
    )?;
    get(c, farm, id)
}

fn prepare_payload(c:&Connection,farm:i64,kind:&str,payload:&Value)->ApiResult<Value>{
 let data=if kind=="payrollRuns"&&payload["ruleSetId"].as_str().is_some_and(|s|!s.is_empty()){read(c,farm)?}else{Value::Null};
 domain::prepare_document(&data,kind,payload).map_err(invalid)
}
