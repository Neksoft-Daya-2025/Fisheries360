use super::*;
pub const KINDS: &[&str] = &["farmProfiles", "speciesPlans"];
fn optional_text(v: &Value, key: &str) -> Result<String> {
    if v[key].is_null() || v[key] == "" {
        Ok("Not specified".into())
    } else {
        s(v, key)
    }
}
fn optional_money(v: &Value, key: &str) -> Result<Option<i64>> {
    if v[key].is_null() || v[key] == "" {
        Ok(None)
    } else {
        Ok(Some((n(v, key, 0., 1e9)? * 100.).round() as i64))
    }
}
pub fn apply(d: &Value, k: &str, v: &Value) -> Result<Value> {
    let on = date(v, "date")?;
    if on > Utc::now().date_naive().to_string() {
        return Err("Setup and plan records cannot be future-dated.".into());
    }
    match k {
        "farmProfiles" => Ok(
            json!({"date":on,"businessName":s(v,"businessName")?,"farmStory":s(v,"farmStory")?,"system":choice(v,"system",&["Earthen ponds","Tanks","Biofloc","Recirculating system","Hatchery / nursery","Mixed"] )?,"waterSource":choice(v,"waterSource",&["Borewell","Surface water","Municipal","Mixed"] )?,"purpose":choice(v,"purpose",&["Food-size fish","Fingerlings","Broodstock","Mixed products"] )?,"market":s(v,"market")?}),
        ),
        "speciesPlans" => {
            let b = reference(d, "batches", v, "batchId")?;
            after(&on, &b)?;
            let target = date(v, "targetDate")?;
            if target.as_str() < b["date"].as_str().unwrap() {
                return Err("Harvest target cannot precede stocking.".into());
            }
            let weight = n(v, "targetWeight", 0.01, 1e6)?;
            let low_weight = n(v, "downsideWeight", 0.01, weight)?;
            let survival = n(v, "expectedSurvival", 0.01, 100.)?;
            let low_survival = n(v, "downsideSurvival", 0., survival)?;
            let price = optional_money(v, "expectedPrice")?;
            let low_price = optional_money(v, "downsidePrice")?;
            if price.zip(low_price).is_some_and(|(p, l)| l > p) {
                return Err("Lower-scenario price cannot exceed the expected price.".into());
            }
            let plan = json!({"date":on,"batchId":b["id"],"species":b["species"],"strain":optional_text(v,"strain")?,"seedSource":s(v,"seedSource")?,"stage":choice(v,"stage",&["Fry","Fingerlings","Grow-out","Broodstock"] )?,"targetDate":target,"targetWeight":weight,"downsideWeight":low_weight,"expectedSurvival":survival,"downsideSurvival":low_survival,"saleBasis":choice(v,"saleBasis",&["Per kg","Per fish"] )?,"expectedPricePaise":price,"downsidePricePaise":low_price,"budgetPaise":optional_money(v,"budget")?,"marketNotes":s(v,"marketNotes")?});
            outlook(d, &b, Some(&plan))?;
            Ok(plan)
        }
        _ => Err("Unknown fish planning register.".into()),
    }
}
pub fn outlook(d: &Value, b: &Value, plan: Option<&Value>) -> Result<Value> {
    let bid = b["id"].as_str().unwrap();
    let alive = live_count(d, bid).max(0.);
    let harvested = sum(d, "harvests", "batchId", bid, "count");
    let harvested_kg = sum(d, "harvests", "batchId", bid, "weight");
    let mut samples: Vec<&Value> = rows(d, "samples")
        .iter()
        .filter(|r| {
            r["batchId"] == b["id"]
                && r["date"].as_str().unwrap_or("") <= Utc::now().date_naive().to_string().as_str()
        })
        .collect();
    samples.sort_by_key(|r| {
        (
            r["date"].as_str().unwrap_or(""),
            r["createdAt"].as_str().unwrap_or(""),
        )
    });
    let sample = samples.last();
    let weight = sample
        .map(|s| s["averageWeight"].as_f64().unwrap())
        .unwrap_or_else(|| b["initialWeight"].as_f64().unwrap_or(0.));
    let withdrawal = rows(d, "treatments")
        .iter()
        .filter(|r| r["batchId"] == b["id"])
        .filter_map(|r| r["withdrawalDate"].as_str())
        .max();
    let mut r = json!({"batchId":b["id"],"name":b["name"],"pondId":b["pondId"],"species":b["species"],"stocked":b["stock"],"liveCount":alive,"harvestedCount":harvested,"harvestedKg":harvested_kg,"currentWeight":weight,"weightDate":sample.map(|s|s["date"].clone()).unwrap_or_else(||b["date"].clone()),"weightSource":if sample.is_some(){"Growth sample"}else{"Initial stocking weight"},"sampled":sample.is_some(),"currentBiomassKg":alive*weight/1000.,"withdrawalUntil":withdrawal,"planned":plan.is_some()});
    if let Some(p) = plan {
        let count = |key: &str| {
            ((b["stock"].as_f64().unwrap() * p[key].as_f64().unwrap() / 100.).floor() - harvested)
                .max(0.)
                .min(alive)
        };
        let expected = count("expectedSurvival");
        let lower = count("downsideSurvival");
        let kg = expected * p["targetWeight"].as_f64().unwrap() / 1000.;
        let lower_kg = lower * p["downsideWeight"].as_f64().unwrap() / 1000.;
        let gross = |price: &str, fish: f64, mass: f64| -> Result<Option<i64>> {
            if let Some(price) = p[price].as_i64() {
                let total = (if p["saleBasis"] == "Per fish" {
                    fish
                } else {
                    mass
                }) * price as f64;
                if !total.is_finite() || total > 1e14 {
                    return Err("Projected sale value exceeds the supported amount.".into());
                }
                Ok(Some(total.round() as i64))
            } else {
                Ok(None)
            }
        };
        let revenue = gross("expectedPricePaise", expected, kg)?;
        let low = gross("downsidePricePaise", lower, lower_kg)?;
        let margin = if harvested == 0. {
            revenue
                .zip(p["budgetPaise"].as_i64())
                .map(|(value, cost)| value - cost)
        } else {
            None
        };
        r["planId"] = p["id"].clone();
        r["stage"] = p["stage"].clone();
        r["strain"] = p["strain"].clone();
        r["seedSource"] = p["seedSource"].clone();
        r["targetDate"] = p["targetDate"].clone();
        r["targetWeight"] = p["targetWeight"].clone();
        r["expectedSurvival"] = p["expectedSurvival"].clone();
        r["downsideSurvival"] = p["downsideSurvival"].clone();
        r["saleBasis"] = p["saleBasis"].clone();
        r["survivalCapApplied"] = json!(
            (b["stock"].as_f64().unwrap() * p["expectedSurvival"].as_f64().unwrap() / 100.).floor()
                - harvested
                > alive
        );
        r["expectedCount"] = json!(expected);
        r["downsideCount"] = json!(lower);
        r["expectedKg"] = json!(kg);
        r["downsideKg"] = json!(lower_kg);
        r["expectedGrossPaise"] = json!(revenue);
        r["downsideGrossPaise"] = json!(low);
        r["budgetPaise"] = p["budgetPaise"].clone();
        r["plannedMarginPaise"] = json!(margin);
        r["marketNotes"] = p["marketNotes"].clone();
    }
    Ok(r)
}
pub fn all_outlooks(d: &Value) -> Result<Value> {
    let mut result = vec![];
    for b in rows(d, "batches").iter().filter(|b| b["closed"] != true) {
        let p = rows(d, "speciesPlans")
            .iter()
            .rev()
            .find(|p| p["batchId"] == b["id"]);
        result.push(outlook(d, b, p)?);
    }
    Ok(json!(result))
}
