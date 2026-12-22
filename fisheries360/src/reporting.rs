use crate::*;
use chrono::{Duration as Days, Months, NaiveDate, Utc};

pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS report_plans(
        farm INTEGER PRIMARY KEY REFERENCES farms(id), cadence TEXT NOT NULL, anchor TEXT NOT NULL,
        due TEXT NOT NULL, version INTEGER NOT NULL, editor TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS report_runs(
        id INTEGER PRIMARY KEY,farm INTEGER NOT NULL REFERENCES farms(id),at TEXT NOT NULL,
        source TEXT NOT NULL,payload TEXT NOT NULL);
        CREATE INDEX IF NOT EXISTS report_lookup ON report_runs(farm,id);",
    )
    .map_err(internal)
}

fn next_date(anchor: NaiveDate, cadence: &str, today: NaiveDate) -> ApiResult<NaiveDate> {
    let next = match cadence {
        "Daily" => today.succ_opt(),
        "Weekly" => {
            anchor.checked_add_signed(Days::days(7 * ((today - anchor).num_days() / 7 + 1)))
        }
        "Monthly" => {
            use chrono::Datelike;
            let months = ((today.year() - anchor.year()) * 12 + today.month() as i32
                - anchor.month() as i32) as u32;
            anchor
                .checked_add_months(Months::new(months))
                .filter(|d| *d > today)
                .or_else(|| anchor.checked_add_months(Months::new(months + 1)))
        }
        _ => None,
    };
    next.ok_or_else(|| invalid("Invalid report interval."))
}

fn plan(c: &Connection, farm: i64) -> ApiResult<Value> {
    c.query_row(
        "SELECT cadence,anchor,due,version,editor FROM report_plans WHERE farm=?",
        [farm],
        |r| {
            Ok(
                json!({"cadence":r.get::<_,String>(0)?,"anchor":r.get::<_,String>(1)?,
        "due":r.get::<_,String>(2)?,"version":r.get::<_,i64>(3)?,"editor":r.get::<_,String>(4)?}),
            )
        },
    )
    .optional()
    .map_err(internal)
    .map(|r| r.unwrap_or(json!({"cadence":"Paused","version":0})))
}

fn summary(c: &Connection, farm: i64) -> ApiResult<Value> {
    let d = read(c, farm)?;
    let mut income = 0i64;
    let mut costs = 0i64;
    let mut cash = 0i64;
    for j in domain::rows(&d, "journal") {
        let name = j["account"].as_str().unwrap_or("");
        let net = j["debitPaise"].as_i64().unwrap_or(0) - j["creditPaise"].as_i64().unwrap_or(0);
        if name == "Cash / bank" || name.starts_with("Bank / ") {
            cash += net;
        }
        if let Some(a) = domain::rows(&d, "accounts")
            .iter()
            .find(|a| a["name"] == name)
        {
            if a["class"] == "Income" {
                income -= net;
            }
            if a["class"] == "Expense" {
                costs += net;
            }
        }
    }
    Ok(json!({"income":income,"expenses":costs,"profit":income-costs,"cash":cash}))
}

fn capture(c: &Connection, farm: i64, source: &str) -> ApiResult<()> {
    let result = summary(c, farm)?;
    c.execute(
        "INSERT INTO report_runs(farm,at,source,payload) VALUES(?,?,?,?)",
        params![farm, domain::now(), source, result.to_string()],
    )
    .map_err(internal)?;
    c.execute(
        "DELETE FROM report_runs WHERE farm=?1 AND id <=
        (SELECT id FROM report_runs WHERE farm=?1 ORDER BY id DESC LIMIT 1 OFFSET 24)",
        [farm],
    )
    .map_err(internal)?;
    Ok(())
}

fn run_due(c: &Connection, farm: i64, today: NaiveDate) -> ApiResult<()> {
    let p = plan(c, farm)?;
    if p["cadence"] == "Paused" || p["due"].as_str().unwrap_or("") > today.to_string().as_str() {
        return Ok(());
    }
    let start = p["anchor"]
        .as_str()
        .unwrap_or("")
        .parse::<NaiveDate>()
        .map_err(internal)?;
    let cadence = p["cadence"].as_str().unwrap_or("");
    let next = next_date(start, cadence, today)?;
    capture(c, farm, cadence)?;
    c.execute(
        "UPDATE report_plans SET due=?,version=version+1 WHERE farm=?",
        params![next.to_string(), farm],
    )
    .map_err(internal)?;
    Ok(())
}

pub fn start(state: AppState) {
    tokio::spawn(async move {
        loop {
            let result = database(state.clone(), |c| {
                let today = Utc::now().date_naive();
                let farms = {
                    let mut query = c
                        .prepare("SELECT farm FROM report_plans WHERE cadence!='Paused' AND due<=?")
                        .map_err(internal)?;
                    let rows = query
                        .query_map([today.to_string()], |r| r.get::<_, i64>(0))
                        .map_err(internal)?;
                    rows.collect::<Result<Vec<_>, _>>().map_err(internal)?
                };
                for farm in farms {
                    let tx = c
                        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                        .map_err(internal)?;
                    match run_due(&tx, farm, today) {
                        Ok(()) => tx.commit().map_err(internal)?,
                        Err(_) => eprintln!(
                            "Report capture failed for farm {farm}. Retrying on next cycle."
                        ),
                    }
                }
                Ok(())
            })
            .await;
            if result.is_err() {
                eprintln!("Report scheduler unavailable. Retrying on next cycle.");
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

pub async fn update(
    State(state): State<AppState>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state,move|c|{
        let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
        let u=auth::user(&tx,&h)?;
        policy::require(&tx,&u,farm,"finance.read")?;
        policy::require(&tx,&u,farm,"finance.create")?;
        let today=Utc::now().date_naive();
        let action=domain::s(&v,"action").map_err(invalid)?;
        if action=="Capture"{
            capture(&tx,farm,&format!("Manual · {}",u.name))?;
        } else if action=="Schedule"{
            let current=plan(&tx,farm)?;
            if v["version"]!=current["version"] {return Err(invalid("Schedule changed. Refresh and try again."));}
            let cadence=domain::s(&v,"cadence").map_err(invalid)?;
            if !matches!(cadence.as_str(),"Daily"|"Weekly"|"Monthly"|"Paused"){return Err(invalid("Choose a valid schedule."));}
            let date=if cadence=="Paused"{today}else{
                let start=domain::s(&v,"anchor").map_err(invalid)?.parse::<NaiveDate>().map_err(|_|invalid("Invalid first run."))?;
                if start<today||start>today+Days::days(3660){return Err(invalid("Choose today or a future date within ten years (UTC)."));}
                start
            };
            tx.execute("INSERT INTO report_plans(farm,cadence,anchor,due,version,editor) VALUES(?1,?2,?3,?3,1,?4)
                ON CONFLICT(farm) DO UPDATE SET cadence=excluded.cadence,anchor=excluded.anchor,due=excluded.due,
                version=version+1,editor=excluded.editor",params![farm,cadence,date.to_string(),u.name]).map_err(internal)?;
            run_due(&tx,farm,today)?;
        } else {return Err(invalid("Invalid report action."));}
        enterprise::event(&tx,&u,Some(farm),"report.updated",&farm.to_string(),json!({"action":action,"plan":plan(&tx,farm)?}))?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"saved":true})))
    }).await
}

pub async fn get(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    database(state,move|c|{
        let tx=c.unchecked_transaction().map_err(internal)?;
        let u=auth::user(&tx,&h)?;
        policy::require(&tx,&u,farm,"finance.read")?;
        let mut query=tx.prepare("SELECT id,name,location,EXISTS(SELECT 1 FROM demo_seed_farms s WHERE s.farm_id=farms.id) FROM farms ORDER BY name").map_err(internal)?;
        let farms=query.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?))).map_err(internal)?;
        let mut rows=vec![];
        for entry in farms{
            let (id,name,location,demo)=entry.map_err(internal)?;
            if u.farm(id).is_err()||!policy::can(&tx,&u,id,"finance.read")?{continue;}
            rows.push(json!({"id":id,"name":name,"location":location,"demo":demo,
                "export":policy::can(&tx,&u,id,"finance.export")?,"values":summary(&tx,id)?,"plan":plan(&tx,id)?}));
        }
        let mut history=tx.prepare("SELECT at,source,payload FROM report_runs WHERE farm=? ORDER BY id DESC LIMIT 24").map_err(internal)?;
        let mut runs=vec![];
        for row in history.query_map([farm],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map_err(internal)?{
            let (at,source,payload)=row.map_err(internal)?;
            runs.push(json!({"at":at,"source":source,"values":serde_json::from_str::<Value>(&payload).map_err(internal)?}));
        }
        Ok(Json(json!({"farms":rows,"runs":runs})))
    }).await
}

#[test]
fn month_end_recovers_original_day_and_skips_missed_runs() {
    let start = "2028-01-31".parse::<NaiveDate>().unwrap();
    let feb = next_date(start, "Monthly", start).unwrap();
    assert_eq!(feb.to_string(), "2028-02-29");
    assert_eq!(
        next_date(start, "Monthly", feb).unwrap().to_string(),
        "2028-03-31"
    );
    assert_eq!(
        next_date(start, "Weekly", start + Days::days(14)).unwrap(),
        start + Days::days(21)
    );
}

#[test]
fn missed_reports_run_once_and_history_is_bounded() {
    let db = crate::server_tests::TestDb::new();
    let mut c = connection(&db.path).unwrap();
    let tx = c.transaction().unwrap();
    tx.execute(
        "INSERT INTO report_plans VALUES(1,'Monthly','2025-01-31','2025-01-31',1,'tester')",
        [],
    )
    .unwrap();
    let day = "2025-04-02".parse().unwrap();
    run_due(&tx, 1, day).unwrap();
    run_due(&tx, 1, day).unwrap();
    assert_eq!(plan(&tx, 1).unwrap()["due"], "2025-04-30");
    let count = || {
        tx.query_row("SELECT COUNT(*) FROM report_runs WHERE farm=1", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(count(), 1);
    for _ in 0..25 {
        capture(&tx, 1, "Manual").unwrap();
    }
    assert_eq!(count(), 24);
    tx.execute("UPDATE report_plans SET cadence='Paused'", [])
        .unwrap();
    run_due(&tx, 1, "2026-03-01".parse().unwrap()).unwrap();
    assert_eq!(plan(&tx, 1).unwrap()["version"], 2);
}
