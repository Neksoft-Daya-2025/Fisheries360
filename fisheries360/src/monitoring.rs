use super::*;
pub const KINDS: &[&str] = &[
    "monitoringProfiles",
    "alertEvents",
    "waterActions",
    "fishObservations",
    "calibrations",
    "weatherSettings",
    "weatherReadings",
];
// Physical input bounds, not husbandry targets. Targets are configured per pond/species.
pub const METRICS: &[(&str, f64, f64)] = &[
    ("temperature", -5., 60.),
    ("oxygen", 0., 40.),
    ("ph", 0., 14.),
    ("turbidity", 0., 10000.),
    ("secchiDepth", 0., 1000.),
    ("ammonia", 0., 100.),
    ("nitrite", 0., 100.),
    ("nitrate", 0., 1000.),
    ("salinity", 0., 100.),
    ("conductivity", 0., 200000.),
    ("tds", 0., 100000.),
    ("alkalinity", 0., 2000.),
    ("hardness", 0., 5000.),
    ("orp", -2000., 2000.),
    ("waterLevel", 0., 100.),
    ("flowRate", 0., 100000.),
];
fn supplied(v: &Value, key: &str) -> bool {
    !v[key].is_null() && v[key] != ""
}
pub fn reading(d: &Value, v: &Value) -> Result<Value> {
    let p = reference(d, "ponds", v, "pondId")?;
    let mut r = json!({"pondId":p["id"],"date":date(v,"date")?,"source":"Manual"});
    if r["date"].as_str().unwrap() > Utc::now().format("%Y-%m-%d").to_string().as_str() {
        return Err("Measured water readings cannot be future-dated.".into());
    }
    let mut count = 0;
    for &(key, min, max) in METRICS {
        if supplied(v, key) {
            r[key] = json!(n(v, key, min, max)?);
            count += 1;
        }
    }
    if count == 0 {
        return Err(
            "Record at least one measured water parameter; leave unmeasured fields blank.".into(),
        );
    }
    if supplied(v, "measuredAt") {
        let at = chrono::DateTime::parse_from_rfc3339(&s(v, "measuredAt")?)
            .map_err(|_| "measuredAt must be an RFC3339 timestamp.")?
            .with_timezone(&Utc);
        if at > Utc::now() + chrono::Duration::minutes(5) {
            return Err("Measurement time cannot be more than five minutes ahead.".into());
        }
        if at.format("%Y-%m-%d").to_string() != r["date"].as_str().unwrap() {
            return Err("Reading date must match the UTC measurement date.".into());
        }
        r["measuredAt"] = json!(at.to_rfc3339());
    }
    if supplied(v, "note") {
        r["note"] = json!(s(v, "note")?);
    }
    Ok(r)
}
pub fn apply(d: &Value, k: &str, v: &Value) -> Result<Value> {
    let on = date(v, "date")?;
    match k {
        "monitoringProfiles" => {
            let p = reference(d, "ponds", v, "pondId")?;
            let mut r = json!({"date":on,"pondId":p["id"],"staleMinutes":n(v,"staleMinutes",1.,10080.)?,"reason":s(v,"reason")?});
            for &(key, min, max) in METRICS {
                let low = format!("{key}Min");
                let high = format!("{key}Max");
                for bound in [&low, &high] {
                    if supplied(v, bound) {
                        r[bound] = json!(n(v, bound, min, max)?);
                    }
                }
                if r[&low]
                    .as_f64()
                    .zip(r[&high].as_f64())
                    .is_some_and(|(a, b)| a > b)
                {
                    return Err(format!("{key}: minimum must not exceed maximum."));
                }
            }
            Ok(r)
        }
        "alertEvents" => {
            let pond = reference(d, "ponds", v, "pondId")?;
            let metric = s(v, "metric")?;
            if !METRICS.iter().any(|m| m.0 == metric) {
                return Err("Unknown alert metric.".into());
            }
            let status = choice(v, "status", &["Acknowledged", "Escalated", "Resolved"])?;
            let last = rows(d, k).iter().rev().find(|r| r["pondId"] == pond["id"] && r["metric"] == metric);
            if last.map(|r| &r["id"]).unwrap_or(&Value::Null) != &v["previousId"] {
                return Err("Alert changed. Refresh and try again.".into());
            }
            let open = last.is_some_and(|r| r["status"] != "Resolved");
            if open == (status == "Acknowledged") {
                return Err("Acknowledge once before escalating or resolving.".into());
            }
            Ok(json!({"date":on,"pondId":pond["id"],"metric":metric,"status":status,
                "previousId":v["previousId"],"owner":s(v,"owner")?,"note":s(v,"note")?,
                "responseMinutes":n(v,"responseMinutes",1.,10080.)?}))
        }
        "waterActions" => {
            let p = reference(d, "ponds", v, "pondId")?;
            let activity = choice(
                v,
                "activity",
                &[
                    "Water exchange",
                    "Pond cleaning",
                    "Filter cleaning",
                    "Aeration check",
                    "Sludge removal",
                    "Lab sample",
                    "Other",
                ],
            )?;
            let follow_up = date(v, "followUpDate")?;
            if follow_up < on {
                return Err("Follow-up date must not precede the water-care action.".into());
            }
            let exchange = if activity == "Water exchange" {
                n(v, "exchangePercent", 0.01, 100.)?
            } else {
                0.
            };
            Ok(
                json!({"date":on,"pondId":p["id"],"activity":activity,"exchangePercent":exchange,"finding":s(v,"finding")?,"actionTaken":s(v,"actionTaken")?,"followUpDate":follow_up}),
            )
        }
        "calibrations" => {
            let device = reference(d, "devices", v, "deviceId")?;
            let metric = s(v, "metric")?;
            if !METRICS.iter().any(|m| m.0 == metric) && metric != "fishCount" {
                return Err("Unknown calibration metric.".into());
            }
            let due = date(v, "nextDue")?;
            if due < on {
                return Err("Calibration due date must follow its completion date.".into());
            }
            Ok(
                json!({"date":on,"deviceId":device["id"],"metric":metric,"nextDue":due,"reference":s(v,"reference")?,"method":s(v,"method")?}),
            )
        }
        "fishObservations" => {
            let p = reference(d, "ponds", v, "pondId")?;
            let mut r = json!({"date":on,"pondId":p["id"],"method":choice(v,"method",&["Manual observation","Camera estimate","Sonar estimate"] )?,"appetite":choice(v,"appetite",&["Not assessed","Normal","Reduced","Not feeding"] )?,"behaviour":choice(v,"behaviour",&["Not assessed","Normal","Surface gasping","Erratic swimming","Lethargic","Crowding"] )?,"signs":s(v,"signs")?,"zone":s(v,"zone")?,"evidenceReference":s(v,"evidenceReference")?,"source":"Manual"});
            if supplied(v, "batchId") {
                let b = reference(d, "batches", v, "batchId")?;
                if b["pondId"] != p["id"] {
                    return Err("Batch must belong to the observed pond.".into());
                }
                after(&on, &b)?;
                r["batchId"] = b["id"].clone();
            }
            for (key, min, max) in [
                ("estimatedCount", 0., 1e12),
                ("confidence", 0., 100.),
                ("depth", 0., 100.),
            ] {
                if supplied(v, key) {
                    r[key] = json!(n(v, key, min, max)?);
                }
            }
            if r["estimatedCount"]
                .as_f64()
                .is_some_and(|x| x.fract() != 0.)
            {
                return Err("Estimated count must be a whole number.".into());
            }
            if r["method"] != "Manual observation"
                && (r["estimatedCount"].is_null() || r["confidence"].is_null())
            {
                return Err(
                    "Camera/sonar estimates require a count and confidence percentage.".into(),
                );
            }
            Ok(r)
        }
        "weatherSettings" => Ok(
            json!({"date":on,"latitude":n(v,"latitude",-90.,90.)?,"longitude":n(v,"longitude",-180.,180.)?,"provider":choice(v,"provider",&["Disabled","Open-Meteo non-commercial","Open-Meteo commercial"] )?,"locationName":s(v,"locationName")?}),
        ),
        "weatherReadings" => {
            let mut r = json!({"date":on,"source":"On-site observation","note":s(v,"note")?});
            let mut count = 0;
            for (key, min, max) in [
                ("airTemperature", -80., 70.),
                ("humidity", 0., 100.),
                ("rainfall", 0., 3000.),
                ("windSpeed", 0., 500.),
                ("pressure", 500., 1200.),
            ] {
                if supplied(v, key) {
                    r[key] = json!(n(v, key, min, max)?);
                    count += 1;
                }
            }
            if count == 0 {
                return Err("Record at least one on-site weather measurement.".into());
            }
            Ok(r)
        }
        _ => Err("Unknown monitoring register.".into()),
    }
}
