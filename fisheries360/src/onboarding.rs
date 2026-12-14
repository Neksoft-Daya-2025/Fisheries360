use crate::*;
pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS onboarding_progress(farm_id INTEGER NOT NULL REFERENCES farms(id),user_id INTEGER NOT NULL REFERENCES users(id),current_step INTEGER NOT NULL DEFAULT 0,dismissed INTEGER NOT NULL DEFAULT 0,completed INTEGER NOT NULL DEFAULT 0,version INTEGER NOT NULL DEFAULT 1,updated_at TEXT NOT NULL,PRIMARY KEY(farm_id,user_id));").map_err(internal)
}
fn stored(c: &Connection, u: &auth::User, farm: i64) -> ApiResult<Value> {
    let row:Option<(i64,bool,bool,i64)>=c.query_row("SELECT current_step,dismissed,completed,version FROM onboarding_progress WHERE farm_id=?1 AND user_id=?2",params![farm,u.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(internal)?;
    let (step, dismissed, completed, version) = row.unwrap_or((0, false, false, 0));
    Ok(
        json!({"currentStep":step,"dismissed":dismissed,"tourCompleted":completed,"version":version}),
    )
}
fn summary(c: &Connection, u: &auth::User, farm: i64) -> ApiResult<Value> {
    let d = read(c, farm)?;
    let demo = d["demo"] == true;
    let today = chrono::Utc::now().date_naive().to_string();
    let active: Vec<&Value> = domain::rows(&d, "batches")
        .iter()
        .filter(|b| b["closed"] != true && domain::live_count(&d, b["id"].as_str().unwrap()) > 0.)
        .collect();
    let plans = active
        .iter()
        .filter(|b| {
            domain::rows(&d, "speciesPlans")
                .iter()
                .any(|p| p["batchId"] == b["id"])
        })
        .count();
    let ponds = domain::rows(&d, "ponds");
    let profile = !domain::rows(&d, "farmProfiles").is_empty();
    let fish = !active.is_empty() && plans == active.len();
    let mut water = !ponds.is_empty();
    for p in ponds {
        let configured = domain::rows(&d, "monitoringProfiles")
            .iter()
            .rev()
            .find(|r| r["pondId"] == p["id"]);
        let minutes = configured
            .and_then(|r| r["staleMinutes"].as_f64())
            .unwrap_or(360.);
        let fresh = |key: &str| {
            domain::rows(&d, "readings").iter().any(|r| {
                r["pondId"] == p["id"]
                    && r[key].is_number()
                    && chrono::DateTime::parse_from_rfc3339(
                        r["measuredAt"]
                            .as_str()
                            .or_else(|| {
                                if r["date"].as_str() == Some(today.as_str()) {
                                    r["createdAt"].as_str()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(""),
                    )
                    .ok()
                    .is_some_and(|at| {
                        let age = (chrono::Utc::now() - at.with_timezone(&chrono::Utc))
                            .num_seconds() as f64;
                        age >= -300. && age <= minutes * 60.
                    })
            })
        };
        let device = domain::rows(&d, "devices")
            .iter()
            .any(|x| x["pondId"] == p["id"]);
        water &= configured.is_some()
            && device
            && ["temperature", "oxygen", "ph", "turbidity"]
                .iter()
                .all(|k| fresh(k));
    }
    let mfa: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM user_mfa WHERE user_id=?1 AND enabled=1)",
            [u.id],
            |r| r.get(0),
        )
        .map_err(internal)?;
    let mut reviewers = 0;
    let mut q = c
        .prepare("SELECT id,name,role,farms FROM users WHERE disabled=0 AND id<>?1")
        .map_err(internal)?;
    let users = q
        .query_map([u.id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(internal)?;
    for candidate in users {
        let (id, name, role, farms) = candidate.map_err(internal)?;
        let other = auth::User {
            id,
            name,
            role,
            farms: serde_json::from_str(&farms).map_err(internal)?,
        };
        if other.farm(farm).is_ok() && policy::can(c, &other, farm, "finance.approve")? {
            reviewers += 1;
        }
    }
    let finance = !domain::rows(&d, "inventory").is_empty()
        && (!domain::rows(&d, "funds").is_empty()
            || !domain::rows(&d, "journalAdjustments").is_empty());
    let sampled = !active.is_empty()
        && active.iter().all(|b| {
            domain::rows(&d, "samples")
                .iter()
                .any(|r| r["batchId"] == b["id"])
        });
    let withdrawal = domain::rows(&d, "treatments")
        .iter()
        .any(|r| r["withdrawalDate"].as_str().unwrap_or("") > today.as_str());
    let review = fish && sampled && !withdrawal;
    let steps = json!([
    {"key":"farm","title":"Tell your farm story","complete":profile,"detail":"Business, farming system, water source and intended buyers."},
    {"key":"fish","title":"Meet your fish","complete":fish,"detail":format!("{} active cycles; {} with a species and harvest plan.",active.len(),plans)},
    {"key":"water","title":"Watch their water","complete":water,"detail":"Pond alert profiles, registered devices and fresh temperature, oxygen, pH and turbidity samples."},
    {"key":"team","title":"Bring your team aboard","complete":mfa&&reviewers>0,"detail":format!("Authenticator {}; {} independent finance reviewer(s). Disabled demo actors do not count.",if mfa{"enabled"}else{"not enrolled"},reviewers)},
    {"key":"opening","title":"Prepare supplies & balances","complete":finance,"detail":"Stock-item records and approved capital/opening journal entries. Reconcile your actual opening balances separately."},
    {"key":"review","title":"Look ahead to harvest","complete":review,"detail":if withdrawal{"An active treatment withdrawal period needs review."}else{"Each active cycle needs a harvest plan and an actual or labelled demo growth sample."}}
    ]);
    let all = steps
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["complete"] == true);
    let mut result = stored(c, u, farm)?;
    result["steps"] = steps;
    result["demo"] = json!(demo);
    result["basicSetupReady"] = json!(!demo && all);
    result["canFinishTour"] = json!(if demo { profile && fish && review } else { all });
    result["mfaEnabled"] = json!(mfa);
    result["independentReviewers"] = json!(reviewers);
    Ok(result)
}
pub async fn status(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let tx = c.unchecked_transaction().map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        policy::require(&tx, &u, farm, "setup.read")?;
        let result = summary(&tx, &u, farm)?;
        tx.commit().map_err(internal)?;
        Ok(Json(result))
    })
    .await
}
pub async fn progress(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state,move|c|{let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let u=auth::user(&tx,&h)?;policy::require(&tx,&u,farm,"setup.read")?;let old=summary(&tx,&u,farm)?;if v["expectedVersion"].as_i64()!=old["version"].as_i64(){return Err(ApiError(StatusCode::CONFLICT,"Setup progress changed in another tab. Refresh and try again.".into()));}
 let action=v["action"].as_str().unwrap_or("progress");let mut step=old["currentStep"].as_i64().unwrap();let dismissed;let mut completed=old["tourCompleted"].as_bool().unwrap();match action{"progress"=>{step=v["currentStep"].as_i64().filter(|s|(0..=5).contains(s)).ok_or_else(||invalid("Choose setup step 0–5."))?;dismissed=false;},"dismiss"=>dismissed=true,"resume"=>dismissed=false,"finish"=>{if old["canFinishTour"]!=true{return Err(invalid("Complete the required setup records before finishing the walkthrough."));}completed=true;dismissed=false;},_=>return Err(invalid("Unknown setup action."))}
 tx.execute("INSERT INTO onboarding_progress(farm_id,user_id,current_step,dismissed,completed,version,updated_at)VALUES(?1,?2,?3,?4,?5,1,?6)ON CONFLICT(farm_id,user_id)DO UPDATE SET current_step=excluded.current_step,dismissed=excluded.dismissed,completed=excluded.completed,version=onboarding_progress.version+1,updated_at=excluded.updated_at",params![farm,u.id,step,dismissed,completed,domain::now()]).map_err(internal)?;
 enterprise::event(&tx,&u,Some(farm),&format!("onboarding.{action}"),&farm.to_string(),json!({"step":step,"demo":old["demo"]}))?;let result=summary(&tx,&u,farm)?;tx.commit().map_err(internal)?;Ok(Json(result))}).await
}
pub async fn cycle(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    if h.get("idempotency-key")
        .and_then(|s| s.to_str().ok())
        .is_none_or(|s| s.is_empty())
    {
        return Err(invalid("A cycle request idempotency key is required."));
    }
    database(state, move |c| {
        let tx = c
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        policy::require(&tx, &u, farm, "production.create")?;
        if enterprise::request_replay(&tx, &u, farm, "onboardingCycle", &h, &v)? {
            return Ok(Json(
                json!({"state":policy::filter(&tx,&u,farm,read(&tx,farm)?)?,"replayed":true}),
            ));
        }
        let mut d = read(&tx, farm)?;
        let pond = if let Some(key) = v["pondId"].as_str().filter(|s| !s.is_empty()) {
            domain::find(&d, "ponds", key).map_err(invalid)?
        } else {
            domain::apply(&mut d, "ponds", &v["pond"], &u.name).map_err(invalid)?
        };
        let mut b = v["batch"].clone();
        if !b.is_object() {
            return Err(invalid("Stocking details are required."));
        }
        b["pondId"] = pond["id"].clone();
        if !b["species"]
            .as_str()
            .unwrap_or("")
            .eq_ignore_ascii_case(pond["species"].as_str().unwrap_or(""))
        {
            return Err(invalid(
                "Fish species must match the selected pond's species.",
            ));
        }
        b["species"] = pond["species"].clone();
        let date = domain::s(&b, "date").map_err(invalid)?;
        if date > chrono::Utc::now().date_naive().to_string() {
            return Err(invalid(
                "Record actual stocking; future stocking must not enter the live-stock ledger.",
            ));
        }
        let batch = domain::apply(&mut d, "batches", &b, &u.name).map_err(invalid)?;
        let mut p = v["plan"].clone();
        if !p.is_object() {
            return Err(invalid("Harvest assumptions are required."));
        }
        p["batchId"] = batch["id"].clone();
        p["date"] = json!(chrono::Utc::now().date_naive().to_string());
        let plan = domain::apply(&mut d, "speciesPlans", &p, &u.name).map_err(invalid)?;
        if d["demo"] == true {
            for key in ["ponds", "batches", "speciesPlans"] {
                for record in d[key].as_array_mut().unwrap().iter_mut() {
                    if record["id"] == pond["id"]
                        || record["id"] == batch["id"]
                        || record["id"] == plan["id"]
                    {
                        record["demo"] = json!(true);
                    }
                }
            }
        }
        storage::save(&tx, farm, &d)?;
        enterprise::remember_request(&tx, &u, farm, "onboardingCycle", &h, &v)?;
        enterprise::event(
            &tx,
            &u,
            Some(farm),
            "onboarding.cycle_created",
            batch["id"].as_str().unwrap(),
            json!({"species":batch["species"],"planId":plan["id"]}),
        )?;
        let state = policy::filter(&tx, &u, farm, read(&tx, farm)?)?;
        tx.commit().map_err(internal)?;
        Ok(Json(
            json!({"state":state,"batchId":batch["id"],"replayed":false}),
        ))
    })
    .await
}
pub async fn outlook(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state, move |c| {
        let tx = c.unchecked_transaction().map_err(internal)?;
        let u = auth::user(&tx, &h)?;
        policy::require(&tx, &u, farm, "production.read")?;
        let d = read(&tx, farm)?;
        let mut rows = domain::harvest_outlooks(&d).map_err(invalid)?;
        if !policy::can(&tx, &u, farm, "finance.read")? {
            for r in rows.as_array_mut().unwrap() {
                for key in [
                    "expectedGrossPaise",
                    "downsideGrossPaise",
                    "budgetPaise",
                    "plannedMarginPaise",
                ] {
                    r[key] = Value::Null;
                }
            }
        }
        tx.commit().map_err(internal)?;
        Ok(Json(rows))
    })
    .await
}
