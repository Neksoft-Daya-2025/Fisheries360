use crate::{auth::User, domain, internal, invalid, ApiError, ApiResult};
use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;
pub const RESOURCES: &[&str] = &[
    "setup",
    "production",
    "inventory",
    "procurement",
    "sales",
    "finance",
    "people",
    "attendance",
    "assets",
    "work",
    "devices",
    "audit",
];
pub fn resource(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "speciesPlans" | "monitoringProfiles" | "alertEvents" | "waterActions" | "fishObservations"
        | "weatherReadings" | "ponds" | "batches" | "samples" | "mortality" | "feed"
        | "healthEvents" | "readings" | "treatments" | "harvests" => "production",
        "farmProfiles" => "setup",
        "inventory" | "stockCounts" | "stockAdjustments" => "inventory",
        "supplierActivity" | "purchaseRequisitions" | "goodsReceipts" | "suppliers" | "purchases" | "payments" | "purchaseOrders" | "supplierDebitNotes"
        | "supplierRefunds" => "procurement",
        "customerActivity" | "customers"
        | "sales"
        | "receipts"
        | "salesOrders"
        | "catchControls"
        | "salesReservations"
        | "dispatches"
        | "deliveries"
        | "customerCreditNotes"
        | "customerRefunds" => "sales",
        "legalEntities" | "taxRules" | "invoiceTaxes" | "taxRemittances" | "taxReturnReviews" | "biologicalPolicies" | "batchCostAllocations" | "harvestCostTransfers" | "saleCostReleases" | "costCentres" | "projects" | "expenses"
        | "funds"
        | "journal"
        | "reversals"
        | "budgets"
        | "budgetAmendments"
        | "accounts"
        | "accountStatuses"
        | "journalAdjustments"
        | "bankAccounts"
        | "bankStatements"
        | "bankStatementImports"
        | "bankStatementVoids"
        | "bankReconciliations" => "finance",
        "payrollRuleSets" | "payrollRules" | "employees" | "payroll" | "payrollRuns" | "payrollSettlements" | "payrollRemittances" => {
            "people"
        }
        "attendance" => "attendance",
        "assets" | "serviceEvents" | "maintenance" | "depreciationSchedules" | "depreciationEntries" => "assets",
        "tasks" | "fieldRounds" | "roundReviews" => "work",
        "sensorMappings" | "deviceProfiles" | "devices" | "calibrations" | "weatherSettings" => "devices",
        "audit" => "audit",
        _ => return None,
    })
}
pub fn catalog() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for resource in RESOURCES {
        let actions: &[&str] = match *resource {
            "assets" => &["read","create","update","export","approve","post","reverse","service"],
            "audit" => &["read", "export"],
            "attendance" => &["read", "create", "export"],
            "work" => &["read", "create", "update", "approve", "export"],
            "production" => &["read", "create", "update", "approve", "export"],
            "devices" | "setup" => &["read", "create", "update", "export"],
            "inventory" => &["read", "create", "export", "approve", "post", "reverse"],
            _ => &[
                "read", "create", "update", "export", "approve", "post", "reverse",
            ],
        };
        for a in actions {
            out.insert(format!("{resource}.{a}"));
        }
    }
    for p in [
        "periods.read",
        "periods.close",
        "periods.reopen",
        "backups.export",
    ] {
        out.insert(p.into());
    }
    out
}

fn defaults(role: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut grant = |resources: &[&str], actions: &[&str]| {
        for r in resources {
            for a in actions {
                out.insert(format!("{r}.{a}"));
            }
        }
    };
    match role {
        "manager" => {
            grant(
                RESOURCES,
                &[
                    "read", "create", "update", "export", "approve", "post", "reverse",
                ],
            );
            out.insert("backups.export".into());
            out.insert("periods.read".into());
        }
        "operator" => {
            grant(
                &["production", "work", "attendance"],
                &["read", "create", "update"],
            );
            grant(&["inventory", "devices", "assets"], &["read"]);
            out.insert("assets.service".into());
        }
        "viewer" => grant(
            &["production", "inventory", "assets", "work", "devices"],
            &["read"],
        ),
        "accountant" => {
            grant(
                &["finance", "procurement", "sales"],
                &["read", "create", "export", "post", "reverse"],
            );
            grant(&["inventory", "production", "people", "audit"], &["read"]);
            for p in ["periods.read", "periods.close"] {
                out.insert(p.into());
            }
        }
        "approver" => {
            grant(RESOURCES, &["read", "approve"]);
            out.insert("periods.read".into());
        }
        "auditor" => {
            grant(RESOURCES, &["read", "export"]);
            out.insert("periods.read".into());
        }
        _ => {}
    }
    if [
        "manager",
        "operator",
        "viewer",
        "accountant",
        "approver",
        "auditor",
    ]
    .contains(&role)
    {
        out.insert("setup.read".into());
    }
    out.retain(|p| catalog().contains(p));
    out
}
pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS roles(name TEXT PRIMARY KEY,permissions TEXT NOT NULL,builtin INTEGER NOT NULL DEFAULT 0);CREATE TABLE IF NOT EXISTS farm_roles(user_id INTEGER NOT NULL REFERENCES users(id),farm_id INTEGER NOT NULL REFERENCES farms(id),role_name TEXT NOT NULL REFERENCES roles(name),PRIMARY KEY(user_id,farm_id));").map_err(internal)?;
    for r in [
        "manager",
        "operator",
        "viewer",
        "accountant",
        "approver",
        "auditor",
    ] {
        c.execute(
            "INSERT INTO roles(name,permissions,builtin) VALUES(?1,?2,1) ON CONFLICT(name) DO UPDATE SET permissions=excluded.permissions WHERE roles.builtin=1",
            params![r, serde_json::to_string(&defaults(r)).map_err(internal)?],
        )
        .map_err(internal)?;
    }
    Ok(())
}
pub fn effective(c: &Connection, u: &User, farm: i64) -> ApiResult<(String, BTreeSet<String>)> {
    u.farm(farm)?;
    if u.role == "admin" {
        let mut p = catalog();
        p.insert("*".into());
        return Ok(("admin".into(), p));
    }
    let role: String = c
        .query_row(
            "SELECT role_name FROM farm_roles WHERE user_id=?1 AND farm_id=?2",
            params![u.id, farm],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?
        .unwrap_or_else(|| u.role.clone());
    let raw: Option<String> = c
        .query_row(
            "SELECT permissions FROM roles WHERE name=?1",
            [&role],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?;
    let p = raw
        .map(|s| serde_json::from_str(&s).map_err(internal))
        .transpose()?
        .unwrap_or_default();
    Ok((role, p))
}
pub fn can(c: &Connection, u: &User, farm: i64, permission: &str) -> ApiResult<bool> {
    let (_, p) = effective(c, u, farm)?;
    Ok(p.contains("*") || p.contains(permission))
}
pub fn require(c: &Connection, u: &User, farm: i64, permission: &str) -> ApiResult<()> {
    if can(c, u, farm, permission)? {
        Ok(())
    } else {
        Err(ApiError(
            StatusCode::FORBIDDEN,
            format!("Permission required: {permission}"),
        ))
    }
}
pub fn record(c: &Connection, u: &User, farm: i64, kind: &str, action: &str) -> ApiResult<()> {
    let res = resource(kind).ok_or_else(|| invalid("Unknown register."))?;
    if matches!(kind,"supplierActivity"|"customerActivity") && action=="create" {
        require(c,u,farm,&format!("{res}.read"))?;
    }
    if kind=="healthEvents" && action=="create" {
        require(c,u,farm,"production.read")?;
        if can(c,u,farm,"production.approve")? {return Ok(());}
    }
    if kind=="serviceEvents" && action=="create" {
        require(c,u,farm,"assets.read")?;
        if can(c,u,farm,"assets.service")? {return Ok(());}
        return require(c,u,farm,"assets.update");
    }
    if kind == "catchControls" && action == "create" {
        require(c,u,farm,"sales.read")?;
        require(c,u,farm,"production.read")?;
        if can(c,u,farm,"sales.approve")? { return Ok(()); }
    }
    if kind == "stockCounts" && action == "create" {
        require(c,u,farm,"inventory.read")?;
    }
    if matches!(kind, "fieldRounds" | "roundReviews") && action == "create" {
        require(c, u, farm, "work.read")?;
        if kind == "roundReviews" {
            return require(c, u, farm, "work.approve");
        }
        require(c, u, farm, "production.read")?;
    }
    require(c, u, farm, &format!("{res}.{action}"))
}
pub fn filter(c: &Connection, u: &User, farm: i64, mut doc: Value) -> ApiResult<Value> {
    let (role, p) = effective(c, u, farm)?;
    let allowed = |perm: &str| p.contains("*") || p.contains(perm);
    doc["costSummary"]=if allowed("finance.read"){domain::cost_summary(&doc).map_err(invalid)?}else{Value::Null};
    for k in domain::COLLECTIONS {
        let res = resource(k).unwrap_or("audit");
        if *k == "employees" && !allowed("people.read") && allowed("attendance.read") {
            doc[*k] = json!(domain::rows(&doc, "employees")
                .iter()
                .map(|r| json!({"id":r["id"],"name":r["name"],"lookupOnly":true}))
                .collect::<Vec<_>>());
        } else if !allowed(&format!("{res}.read")) {
            doc[*k] = json!([]);
        } else if !allowed("finance.read") && ["feed", "treatments", "inventory"].contains(k) {
            for r in doc[*k].as_array_mut().into_iter().flatten() {
                for key in ["costPaise", "valuePaise", "unitCostPaise"] {
                    if let Some(object) = r.as_object_mut() {
                        object.remove(key);
                    }
                }
            }
        }
    }
    if !allowed("finance.read") {
        for r in doc["speciesPlans"].as_array_mut().into_iter().flatten() {
            for key in ["expectedPricePaise", "downsidePricePaise", "budgetPaise"] {
                r.as_object_mut().unwrap().remove(key);
            }
        }
    }
    doc["access"] = json!({"role":role,"permissions":p});
    Ok(doc)
}
pub fn save_role(c: &Connection, name: &str, permissions: &Value) -> ApiResult<()> {
    if name.is_empty()
        || name.len() > 60
        || !name
            .chars()
            .all(|x| x.is_ascii_alphanumeric() || x == '-' || x == '_')
        || name == "admin"
    {
        return Err(invalid(
            "Use a role name of 1–60 letters, digits, hyphens or underscores.",
        ));
    }
    let values = permissions
        .as_array()
        .ok_or_else(|| invalid("Permissions must be an array."))?;
    let catalog = catalog();
    let mut selected = BTreeSet::new();
    for v in values {
        let p = v.as_str().ok_or_else(|| invalid("Invalid permission."))?;
        if !catalog.contains(p) {
            return Err(invalid(format!("Unknown permission: {p}")));
        }
        selected.insert(p);
    }
    let builtin: Option<bool> = c
        .query_row("SELECT builtin FROM roles WHERE name=?1", [name], |r| {
            r.get(0)
        })
        .optional()
        .map_err(internal)?;
    if builtin == Some(true) {
        return Err(invalid(
            "Create a custom role to change built-in permissions.",
        ));
    }
    c.execute("INSERT INTO roles(name,permissions,builtin) VALUES(?1,?2,0) ON CONFLICT(name) DO UPDATE SET permissions=excluded.permissions",params![name,serde_json::to_string(&selected).map_err(internal)?]).map_err(internal)?;
    Ok(())
}
pub fn assign(c: &Connection, user_id: i64, farm: i64, role: &str) -> ApiResult<()> {
    let user: Option<(String, String)> = c
        .query_row("SELECT role,farms FROM users WHERE id=?1", [user_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()
        .map_err(internal)?;
    let (global, farms) = user.ok_or_else(|| invalid("User not found."))?;
    if global == "admin" {
        return Err(invalid(
            "System administrators already have all-farm access.",
        ));
    }
    let farms: Vec<i64> = serde_json::from_str(&farms).map_err(internal)?;
    if !farms.contains(&farm) {
        return Err(invalid(
            "Assign the farm to the user before setting its role.",
        ));
    }
    // ':' cannot appear in a saved role name. Remove only this farm's override.
    if role == ":default" {
        c.execute(
            "DELETE FROM farm_roles WHERE user_id=?1 AND farm_id=?2",
            params![user_id, farm],
        )
        .map_err(internal)?;
        return Ok(());
    }
    let exists: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM roles WHERE name=?1)",
            [role],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if !exists {
        return Err(invalid("Role not found."));
    }
    c.execute("INSERT INTO farm_roles(user_id,farm_id,role_name) VALUES(?1,?2,?3) ON CONFLICT(user_id,farm_id) DO UPDATE SET role_name=excluded.role_name",params![user_id,farm,role]).map_err(internal)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_are_least_privilege() {
        assert!(!defaults("operator").contains("finance.read"));
        assert!(!defaults("accountant").contains("finance.approve"));
        assert!(!defaults("approver").contains("finance.create"));
        assert!(defaults("auditor").contains("finance.read"));
    }
}
