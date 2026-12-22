//! Vendor-neutral ingestion configuration and contact health. A heartbeat is not a measurement.
use crate::*;

pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS device_contacts(farm_id INTEGER NOT NULL REFERENCES farms(id),device_id TEXT NOT NULL,last_seen TEXT NOT NULL,simulated INTEGER NOT NULL CHECK(simulated IN(0,1)),PRIMARY KEY(farm_id,device_id));
        CREATE TABLE IF NOT EXISTS contact_log(id INTEGER PRIMARY KEY,farm_id INTEGER NOT NULL REFERENCES farms(id),device_id TEXT NOT NULL,at TEXT NOT NULL,simulated INTEGER NOT NULL,battery REAL,signal REAL,heartbeat INTEGER DEFAULT 0);
        CREATE INDEX IF NOT EXISTS contact_lookup ON contact_log(farm_id,device_id,id);").map_err(internal)
}

pub fn gateway(c: &Connection, h: &HeaderMap) -> ApiResult<(i64, String)> {
    let token=h.get(header::AUTHORIZATION).and_then(|h|h.to_str().ok()).and_then(|h|h.strip_prefix("Bearer ")).filter(|s|!s.is_empty()).ok_or(ApiError(StatusCode::UNAUTHORIZED,"A gateway token is required.".into()))?;
    c.query_row("SELECT farm_id,device_id FROM device_keys WHERE token_hash=?1",[auth::digest(token)],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?.ok_or(ApiError(StatusCode::UNAUTHORIZED,"Invalid gateway token.".into()))
}

pub fn seen(c:&Connection,farm:i64,device:&str,simulated:bool)->ApiResult<()> {
    c.execute("INSERT INTO device_contacts(farm_id,device_id,last_seen,simulated)VALUES(?1,?2,?3,?4)ON CONFLICT(farm_id,device_id)DO UPDATE SET last_seen=excluded.last_seen,simulated=excluded.simulated",params![farm,device,domain::now(),simulated]).map_err(internal)?;
    c.execute("INSERT INTO contact_log(farm_id,device_id,at,simulated) VALUES(?,?,?,?)",
        params![farm,device,domain::now(),simulated]).map_err(internal)?;
    c.execute("DELETE FROM contact_log WHERE farm_id=?1 AND device_id=?2 AND id <=
        (SELECT id FROM contact_log WHERE farm_id=?1 AND device_id=?2 ORDER BY id DESC LIMIT 1 OFFSET 60)",
        params![farm,device]).map_err(internal)?;
    Ok(())
}

pub async fn heartbeat(State(state):State<AppState>,h:HeaderMap,Json(v):Json<Value>)->ApiResult<Json<Value>> {
    local_request(&h)?;
    if !v.is_object()||(!v["simulated"].is_null()&&!v["simulated"].is_boolean()) {return Err(invalid("Heartbeat must be an object with an optional boolean simulated field."));}
    database(state,move|c|{
        let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
        let(farm,device)=gateway(&tx,&h)?;
        let d=read(&tx,farm)?;domain::find(&d,"devices",&device).map_err(invalid)?;
        seen(&tx,farm,&device,v["simulated"]==true)?;
        let optional = |key:&str,min,max| if v[key].is_null(){Ok(None)}else{
            domain::n(&v,key,min,max).map(Some).map_err(invalid)
        };
        tx.execute("UPDATE contact_log SET heartbeat=1,battery=?,signal=? WHERE id=last_insert_rowid()",
            params![optional("batteryPercent",0.,100.)?,optional("signalDbm",-150.,0.)?]).map_err(internal)?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"accepted":true,"deviceId":device,"serverTime":domain::now()})))
    }).await
}

pub fn configuration(d:&Value,k:&str,v:&Value)->domain::Result<Value> {
    let device=domain::find(d,"devices",&domain::s(v,"deviceId")?)?;
    let on=domain::s(v,"date")?;
    let parsed=chrono::NaiveDate::parse_from_str(&on,"%Y-%m-%d").map_err(|_|"Use a valid YYYY-MM-DD configuration date.")?;
    if parsed>chrono::Utc::now().date_naive()||parsed.to_string()!=on {return Err("Configuration date must be valid and not in the future.".into());}
    if k=="deviceProfiles" {
        return Ok(json!({"date":on,"deviceId":device["id"],"offlineSeconds":domain::n(v,"offlineSeconds",10.,86400.)?,"description":domain::s(v,"description")?}));
    }
    let metric=domain::s(v,"metric")?;
    if !domain::WATER_METRICS.iter().any(|m|m.0==metric){return Err("Select a supported water metric.".into());}
    let key=domain::s(v,"sourceKey")?;
    if key.len()>120||key.split('.').any(|part|part.is_empty()||!part.chars().all(|c|c.is_ascii_alphanumeric()||c=='_'||c=='-')) {return Err("Source path must contain simple dot-separated field names.".into());}
    let scale=domain::n(v,"scale",-1e6,1e6)?;
    if scale==0. {return Err("Scale must not be zero.".into());}
    Ok(json!({"date":on,"deviceId":device["id"],"metric":metric,"sourceKey":key,"scale":scale,"offset":domain::n(v,"offset",-1e6,1e6)?,"sourceUnit":domain::s(v,"sourceUnit")?}))
}

pub fn map_values(d:&Value,device:&str,v:&mut Value)->domain::Result<Vec<String>> {
    if v["values"].is_null(){return Ok(vec![]);}
    if !v["values"].is_object(){return Err("values must be a JSON object.".into());}
    let mut used=vec![];
    // Canonical values and mapped vendor values cannot silently override one another.
    for &(metric,_,_) in domain::WATER_METRICS {
        if !v[metric].is_null(){return Err("Send either canonical metric fields or mapped values, not both.".into());}
        let Some(mapping)=domain::rows(d,"sensorMappings").iter().rev().find(|m|m["deviceId"]==device&&m["metric"]==metric) else {continue};
        let mut source=&v["values"];
        for part in mapping["sourceKey"].as_str().unwrap().split('.') {source=&source[part];}
        if source.is_null(){continue;}
        let input=source.as_f64().ok_or("Mapped sensor values must be numeric; strings and error codes are rejected.")?;
        let value=input*mapping["scale"].as_f64().unwrap()+mapping["offset"].as_f64().unwrap();
        if !value.is_finite(){return Err("Converted sensor value is not finite.".into());}
        v[metric]=json!(value);
        used.push(mapping["id"].as_str().unwrap().to_owned());
    }
    Ok(used)
}

pub fn snapshot(c:&Connection,farm:i64,d:&Value)->ApiResult<Value> {
    let now=chrono::Utc::now();let mut devices=vec![];
    for dev in domain::rows(d,"devices") {
        let id=dev["id"].as_str().unwrap();
        let contact:Option<(String,bool)>=c.query_row("SELECT last_seen,simulated FROM device_contacts WHERE farm_id=?1 AND device_id=?2",params![farm,id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;
        let last=domain::rows(d,"readings").iter().chain(domain::rows(d,"fishObservations")).chain(domain::rows(d,"weatherReadings")).filter(|r|r["deviceId"]==id).max_by_key(|r|r["createdAt"].as_str().unwrap_or(""));
        let profile=domain::rows(d,"deviceProfiles").iter().rev().find(|p|p["deviceId"]==id);
        let offline=profile.and_then(|p|p["offlineSeconds"].as_f64()).unwrap_or(300.);
        let seen=contact.as_ref().map(|c|c.0.as_str()).or_else(||last.and_then(|r|r["createdAt"].as_str()));
        let age=seen.and_then(|s|chrono::DateTime::parse_from_rfc3339(s).ok()).map(|s|(now-s.with_timezone(&chrono::Utc)).num_seconds().max(0));
        let simulated=contact.as_ref().map(|c|c.1).unwrap_or_else(||last.is_some_and(|r|r["demo"]==true));
        let connection=match age {None=>"No contact",Some(a) if a as f64>offline=>"Offline",Some(_) if simulated=>"Simulation active",Some(_)=>"Gateway active"};
        let mut stmt=c.prepare("SELECT at,simulated,battery,signal,heartbeat FROM contact_log WHERE farm_id=? AND device_id=? ORDER BY id DESC LIMIT 60").map_err(internal)?;
        let history=stmt.query_map(params![farm,id],|r|Ok(json!({
            "at":r.get::<_,String>(0)?, "simulated":r.get::<_,bool>(1)?,
            "battery":r.get::<_,Option<f64>>(2)?, "signal":r.get::<_,Option<f64>>(3)?,
            "heartbeat":r.get::<_,bool>(4)?
        }))).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
        devices.push(json!({"id":id,"history":history,"pondId":dev["pondId"],"connection":connection,"lastSeen":seen,"ageSeconds":age,"offlineSeconds":offline,"simulated":simulated,"lastMeasurementAt":last.map(|r|r["measuredAt"].clone()),"mappingCount":domain::WATER_METRICS.iter().filter(|m|domain::rows(d,"sensorMappings").iter().any(|r|r["deviceId"]==id&&r["metric"]==m.0)).count()}));
    }
    Ok(json!({"devices":devices}))
}

pub async fn simulate(State(state):State<AppState>,h:HeaderMap,Json(v):Json<Value>)->ApiResult<Json<Value>> {
    local_request(&h)?;let farm=farm_id(&h)?;
    database(state,move|c|{
        let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
        let user=auth::user(&tx,&h)?;user.farm(farm)?;
        policy::require(&tx,&user,farm,"devices.create")?;
        policy::require(&tx,&user,farm,"production.create")?;
        let mut doc=read(&tx,farm)?;
        if doc["demo"]!=true {return Err(ApiError(StatusCode::FORBIDDEN,"The simulator is available only in marked demonstration farms.".into()));}
        let device=domain::find(&doc,"devices",&domain::s(&v,"deviceId").map_err(invalid)?).map_err(invalid)?;
        if !["HTTP gateway","MQTT adapter"].contains(&device["protocol"].as_str().unwrap_or("")) {return Err(invalid("Select a water gateway, not a camera or sonar device."));}
        let scenario=domain::s(&v,"scenario").map_err(invalid)?;
        if scenario == "preview" {
            // One loop for dashboard playback. Do not save readings or update gateway contact.
            policy::require(&tx, &user, farm, "devices.read")?;
            policy::require(&tx, &user, farm, "production.read")?;
            let frames: Vec<Value> = [
                (26.0,6.4,7.4,18), (26.1,6.2,7.4,20), (26.3,5.6,7.3,22),
                (26.5,4.6,7.3,25), (26.7,3.3,7.2,28), (26.9,2.5,7.2,37),
                (27.0,3.1,7.1,56), (27.1,4.3,7.1,83), (27.0,5.3,7.2,95),
                (26.9,5.8,7.2,74), (26.7,6.0,7.3,53), (26.5,6.2,7.3,32),
                (26.3,6.3,7.4,23), (26.1,6.5,7.4,19),
            ].into_iter().map(|(temperature,oxygen,ph,turbidity)| {
                json!({"temperature":temperature,"oxygen":oxygen,"ph":ph,"turbidity":turbidity})
            }).collect();
            return Ok(Json(json!({"simulated":true,"pondId":device["pondId"],"frames":frames})));
        }
        if !["normal","low-oxygen","turbid"].contains(&scenario.as_str()){return Err(invalid("Unknown simulation scenario."));}
        let now=chrono::Utc::now();
        let payload=json!({"date":now.format("%Y-%m-%d").to_string(),"measuredAt":now.to_rfc3339(),"pondId":device["pondId"],"temperature":26.,"oxygen":if scenario=="low-oxygen"{2.5}else{6.},"ph":7.4,"turbidity":if scenario=="turbid"{95.}else{18.},"note":format!("DEMO {scenario} scenario; generated values, no physical sensor or equipment action.")});
        let mut record=domain::apply(&mut doc,"readings",&payload,&user.name).map_err(invalid)?;
        record["demo"]=json!(true);record["source"]=json!("DEMO simulator - not a live measurement");record["deviceId"]=device["id"].clone();
        *doc["readings"].as_array_mut().unwrap().last_mut().unwrap()=record.clone();
        storage::save(&tx,farm,&doc)?;
        seen(&tx,farm,device["id"].as_str().unwrap(),true)?;
        tx.commit().map_err(internal)?;
        Ok(Json(json!({"accepted":true,"readingId":record["id"],"simulated":true})))
    }).await
}
