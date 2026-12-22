use super::*;

fn latest<'a>(
    d: &'a Value,
    kind: &str,
    key: &str,
    target: &Value,
    v: &Value,
) -> Result<Option<&'a Value>> {
    let last = rows(d, kind).iter().rev().find(|r| r[key] == *target);
    if last.map(|r| &r["id"]).unwrap_or(&Value::Null) != &v["previousId"] {
        return Err("The record changed. Refresh before continuing.".into());
    }
    Ok(last)
}

pub(super) fn available(d: &Value, pond: &Value) -> Result<()> {
    if rows(d, "healthEvents")
        .iter()
        .rev()
        .find(|r| r["pondId"] == *pond)
        .is_some_and(|r| r["isolated"] == true)
    {
        return Err(
            "Unit isolated. Complete the follow-up and independent clearance first.".into(),
        );
    }
    Ok(())
}

pub(super) fn health(d: &Value, v: &Value) -> Result<Value> {
    let pond = reference(d, "ponds", v, "pondId")?;
    let last = latest(d, "healthEvents", "pondId", &pond["id"], v)?;
    let action = choice(
        v,
        "action",
        &[
            "Schedule",
            "Follow-up",
            "Finish",
            "Isolate",
            "Recheck",
            "Clear",
        ],
    )?;
    let isolated = last.is_some_and(|r| r["isolated"] == true);
    let active = last.is_some_and(|r| r["closed"] != true);
    let actor = v["actorId"].as_i64().ok_or("Recorder required.")?;
    let allowed = match action.as_str() {
        "Schedule" => !active,
        "Isolate" => !isolated,
        "Follow-up" | "Finish" => active && !isolated,
        "Recheck" => isolated,
        "Clear" => {
            isolated
                && last.is_some_and(|r| {
                    r["action"] == "Recheck" && r["isolator"] != actor && r["actorId"] != actor
                })
        }
        _ => false,
    };
    if !allowed {
        return Err(
            "Invalid screening step. Clearance requires an independent reviewer after recheck."
                .into(),
        );
    }
    let closed = matches!(action.as_str(), "Finish" | "Clear");
    let mut result = json!({"pondId":pond["id"],"date":Utc::now().date_naive().to_string(),
        "previousId":v["previousId"],"action":action,"note":s(v,"note")?,"actorId":actor,
        "closed":closed,"isolated":!closed && (isolated||action=="Isolate")});
    if !closed {
        result["dueDate"] = json!(date(v, "dueDate")?);
        result["owner"] = json!(s(v, "owner")?);
    }
    if action == "Isolate" {
        result["isolator"] = json!(actor);
    } else if isolated {
        result["isolator"] = last.unwrap()["isolator"].clone();
    }
    Ok(result)
}

pub(super) fn schedule(d: &Value, v: &Value) -> Result<Value> {
    let asset = reference(d, "assets", v, "assetId")?;
    let due = date(v, "dueDate")?;
    if due.as_str() < asset["date"].as_str().unwrap_or("") {
        return Err("Service cannot precede acquisition.".into());
    }
    let days = if v["intervalDays"].is_null() {
        0.
    } else {
        n(v, "intervalDays", 0., 3650.)?
    };
    if days.fract() != 0. {
        return Err("Enter a whole number of days.".into());
    }
    Ok(
        json!({"assetId":asset["id"],"name":s(v,"name")?,"dueDate":due,
        "owner":s(v,"owner")?,"intervalDays":days as i64,"status":"Pending"}),
    )
}

pub(super) fn service(d: &mut Value, v: &Value, actor: &str) -> Result<Value> {
    let job = reference(d, "maintenance", v, "jobId")?;
    let last = latest(d, "serviceEvents", "jobId", &job["id"], v)?;
    if job["status"] == "Completed" {
        return Err("Service already completed.".into());
    }
    let action = choice(v, "action", &["Start", "Escalate", "Complete"])?;
    let started = last.is_some_and(|e| e["started"] == true);
    if started && action == "Start" {
        return Err("Service already started.".into());
    }
    let today = Utc::now().date_naive();
    let mut event = json!({"date":today.to_string(),"action":action,"jobId":job["id"],
        "previousId":v["previousId"],"started":started||action=="Start","note":s(v,"note")?,
        "owner":job["owner"]});
    if action == "Escalate" {
        event["owner"] = json!(s(v, "owner")?);
    }
    if action == "Complete" {
        let downtime = n(v, "downtimeMinutes", 0., 5256000.)?;
        if downtime.fract() != 0.0 {
            return Err("Enter whole minutes.".into());
        }
        event["downtimeMinutes"] = json!(downtime);
        event["parts"] = json!(s(v, "parts")?);
        if v["issueId"].is_string() && v["issueId"] != "" {
            let issue = reference(d, "stockAdjustments", v, "issueId")?;
            let item = reference(d, "inventory", &issue, "itemId")?;
            if issue["direction"] != "Decrease"
                || item["category"] != "Consumables"
                || rows(d, "serviceEvents")
                    .iter()
                    .any(|e| e["issueId"] == issue["id"])
            {
                return Err("Choose an unused posted decrease of consumables.".into());
            }
            event["issueId"] = issue["id"].clone();
        }
        let interval = job["intervalDays"].as_i64().unwrap_or(0);
        if interval > 0 {
            if interval > 3650 {
                return Err("Invalid recurrence.".into());
            }
            let due = today + chrono::Duration::days(interval);
            let next = apply_inner(
                d,
                "maintenance",
                &json!({"assetId":job["assetId"],
                "name":job["name"],"owner":job.get("scheduledOwner").unwrap_or(&job["owner"]),
                "dueDate":due.to_string(),"intervalDays":interval}),
                actor,
            )?;
            event["nextId"] = next["id"].clone();
            event["nextDue"] = next["dueDate"].clone();
        }
    }
    let entry = d["maintenance"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == job["id"])
        .unwrap();
    if action == "Escalate" {
        entry["scheduledOwner"] = job.get("scheduledOwner").unwrap_or(&job["owner"]).clone();
        entry["owner"] = event["owner"].clone();
    }
    if action == "Complete" {
        entry["status"] = json!("Completed");
    }
    Ok(event)
}
