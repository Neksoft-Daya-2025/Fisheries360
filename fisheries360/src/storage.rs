use crate::{domain, internal, ApiError, ApiResult};
use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS farm_storage(farm_id INTEGER PRIMARY KEY REFERENCES farms(id),schema_version INTEGER NOT NULL,revision INTEGER NOT NULL DEFAULT 0);CREATE TABLE IF NOT EXISTS erp_records(farm_id INTEGER NOT NULL REFERENCES farms(id),kind TEXT NOT NULL,id TEXT NOT NULL,payload TEXT NOT NULL CHECK(json_valid(payload)),version INTEGER NOT NULL DEFAULT 1,ordinal INTEGER NOT NULL,recorded_on TEXT NOT NULL,PRIMARY KEY(farm_id,kind,id));CREATE INDEX IF NOT EXISTS records_by_farm_kind_date ON erp_records(farm_id,kind,recorded_on,ordinal);CREATE TABLE IF NOT EXISTS inventory_balances(farm_id INTEGER NOT NULL,item_id TEXT NOT NULL,quantity REAL NOT NULL CHECK(quantity>=0),value_paise INTEGER NOT NULL CHECK(value_paise>=0),PRIMARY KEY(farm_id,item_id));CREATE TABLE IF NOT EXISTS journal_lines(farm_id INTEGER NOT NULL REFERENCES farms(id),id TEXT NOT NULL,source_id TEXT NOT NULL,posted_on TEXT NOT NULL,account TEXT NOT NULL,debit_paise INTEGER NOT NULL CHECK(debit_paise>=0),credit_paise INTEGER NOT NULL CHECK(credit_paise>=0),ordinal INTEGER NOT NULL,CHECK((debit_paise>0 AND credit_paise=0)OR(credit_paise>0 AND debit_paise=0)),PRIMARY KEY(farm_id,id));CREATE INDEX IF NOT EXISTS journal_by_farm_period ON journal_lines(farm_id,posted_on,account);CREATE TRIGGER IF NOT EXISTS journal_no_update BEFORE UPDATE ON journal_lines BEGIN SELECT RAISE(ABORT,'Journal lines are immutable');END;CREATE TRIGGER IF NOT EXISTS journal_no_delete BEFORE DELETE ON journal_lines BEGIN SELECT RAISE(ABORT,'Journal lines are immutable');END;").map_err(internal)?;
    Ok(())
}
pub fn exists(c: &Connection, farm: i64) -> ApiResult<bool> {
    c.query_row(
        "SELECT EXISTS(SELECT 1 FROM farm_storage WHERE farm_id=?1)",
        [farm],
        |r| r.get(0),
    )
    .map_err(internal)
}
pub fn save(c: &Connection, farm: i64, d: &Value) -> ApiResult<()> {
    // Compare one consistent snapshot instead of preparing and executing an UPSERT
    // (including JSON validation) for every unchanged row on every approval step.
    let existing_records: std::collections::HashMap<(String,String),String> = {
        let mut q=c.prepare("SELECT kind,id,payload FROM erp_records WHERE farm_id=?1").map_err(internal)?;
        let entries=q.query_map([farm],|r|Ok(((r.get(0)?,r.get(1)?),r.get(2)?))).map_err(internal)?;
        entries.collect::<Result<_,_>>().map_err(internal)?
    };
    let existing_journal: std::collections::HashMap<String,(String,String,String,i64,i64)> = {
        let mut q=c.prepare("SELECT id,source_id,posted_on,account,debit_paise,credit_paise FROM journal_lines WHERE farm_id=?1").map_err(internal)?;
        let entries=q.query_map([farm],|r|Ok((r.get(0)?,(r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))).map_err(internal)?;
        entries.collect::<Result<_,_>>().map_err(internal)?
    };
    for k in domain::COLLECTIONS {
        if *k == "journal" {
            continue;
        }
        for (index, record) in domain::rows(d, k).iter().enumerate() {
            let id = record["id"]
                .as_str()
                .ok_or_else(|| internal("Record ID missing"))?;
            let mut payload = record.clone();
            payload.as_object_mut().unwrap().remove("version");
            let serialized=payload.to_string();
            if existing_records.get(&(k.to_string(),id.to_owned()))==Some(&serialized) {continue;}
            let on = record["date"]
                .as_str()
                .or(record["dueDate"].as_str())
                .or(record["at"].as_str())
                .or(record["createdAt"].as_str())
                .unwrap_or("");
            let on = on.chars().take(10).collect::<String>();
            c.execute("INSERT INTO erp_records(farm_id,kind,id,payload,ordinal,recorded_on)VALUES(?1,?2,?3,?4,?5,?6)ON CONFLICT(farm_id,kind,id)DO UPDATE SET payload=excluded.payload,version=erp_records.version+1,recorded_on=excluded.recorded_on WHERE erp_records.payload<>excluded.payload",params![farm,k,id,serialized,index as i64,on]).map_err(internal)?;
            if *k == "inventory" {
                c.execute("INSERT INTO inventory_balances(farm_id,item_id,quantity,value_paise)VALUES(?1,?2,?3,?4)ON CONFLICT(farm_id,item_id)DO UPDATE SET quantity=excluded.quantity,value_paise=excluded.value_paise",params![farm,id,record["quantity"].as_f64().unwrap_or(0.0),record["valuePaise"].as_i64().unwrap_or(0)]).map_err(internal)?;
            }
        }
    }
    let mut dr = 0i64;
    let mut cr = 0i64;
    for (index, r) in domain::rows(d, "journal").iter().enumerate() {
        let debit = r["debitPaise"]
            .as_i64()
            .ok_or_else(|| internal("Invalid debit"))?;
        let credit = r["creditPaise"]
            .as_i64()
            .ok_or_else(|| internal("Invalid credit"))?;
        dr = dr
            .checked_add(debit)
            .ok_or_else(|| internal("Journal total overflow"))?;
        cr = cr
            .checked_add(credit)
            .ok_or_else(|| internal("Journal total overflow"))?;
        let id = r["id"]
            .as_str()
            .ok_or_else(|| internal("Invalid journal ID"))?;
        let existing = existing_journal.get(id);
        let line = (
            r["sourceId"].as_str().unwrap_or("").to_owned(),
            r["date"].as_str().unwrap_or("").to_owned(),
            r["account"].as_str().unwrap_or("").to_owned(),
            debit,
            credit,
        );
        if let Some(old) = existing {
            if old != &line {
                return Err(internal("Attempted to change a posted journal line"));
            }
        } else {
            c.execute("INSERT INTO journal_lines(farm_id,id,source_id,posted_on,account,debit_paise,credit_paise,ordinal)VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![farm,id,line.0,line.1,line.2,debit,credit,index as i64]).map_err(internal)?;
        }
    }
    if dr != cr {
        return Err(internal("The journal is not balanced"));
    }
    c.execute("INSERT INTO farm_storage(farm_id,schema_version,revision)VALUES(?1,3,1)ON CONFLICT(farm_id)DO UPDATE SET revision=revision+1",[farm]).map_err(internal)?;
    Ok(())
}
pub fn load(c: &Connection, farm: i64) -> ApiResult<Value> {
    let revision: Option<i64> = c
        .query_row(
            "SELECT revision FROM farm_storage WHERE farm_id=?1",
            [farm],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?;
    let revision = revision.ok_or(ApiError(StatusCode::NOT_FOUND, "Farm not found.".into()))?;
    let mut d = domain::normalize(json!({}));
    let mut stmt = c
        .prepare("SELECT kind,payload,version FROM erp_records WHERE farm_id=?1 ORDER BY ordinal")
        .map_err(internal)?;
    let entries = stmt
        .query_map([farm], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .map_err(internal)?;
    for e in entries {
        let (k, p, version) = e.map_err(internal)?;
        let mut r: Value = serde_json::from_str(&p).map_err(internal)?;
        r["version"] = json!(version);
        if *&k == "inventory" {
            let (qty,value):(f64,i64)=c.query_row("SELECT quantity,value_paise FROM inventory_balances WHERE farm_id=?1 AND item_id=?2",params![farm,r["id"].as_str().unwrap()],|r|Ok((r.get(0)?,r.get(1)?))).map_err(internal)?;
            r["quantity"] = json!(qty);
            r["valuePaise"] = json!(value)
        }
        d[&k]
            .as_array_mut()
            .ok_or_else(|| internal("Unknown stored register"))?
            .push(r);
    }
    let mut stmt=c.prepare("SELECT id,source_id,posted_on,account,debit_paise,credit_paise FROM journal_lines WHERE farm_id=?1 ORDER BY ordinal").map_err(internal)?;
    let journal=stmt.query_map([farm],|r|Ok(json!({"id":r.get::<_,String>(0)?,"sourceId":r.get::<_,String>(1)?,"date":r.get::<_,String>(2)?,"account":r.get::<_,String>(3)?,"debitPaise":r.get::<_,i64>(4)?,"creditPaise":r.get::<_,i64>(5)?}))).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
    d["journal"] = json!(journal);
    d["revision"] = json!(revision);
    d["demo"] = json!(c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM demo_seed_farms WHERE farm_id=?1)",
            [farm],
            |r| r.get::<_, bool>(0)
        )
        .map_err(internal)?);
    Ok(d)
}
pub fn page(
    c: &Connection,
    farm: i64,
    kind: &str,
    q: &str,
    from: &str,
    to: &str,
    limit: i64,
    offset: i64,
) -> ApiResult<(Vec<Value>, i64)> {
    let pattern = format!(
        "%{}%",
        q.to_lowercase()
            .replace('!', "!!")
            .replace('%', "!%")
            .replace('_', "!_")
    );
    if kind == "journal" {
        let total:i64=c.query_row("SELECT COUNT(*) FROM journal_lines WHERE farm_id=?1 AND LOWER(account) LIKE ?2 ESCAPE '!' AND (?3='' OR posted_on>=?3) AND (?4='' OR posted_on<=?4)",params![farm,pattern,from,to],|r|r.get(0)).map_err(internal)?;
        let mut stmt=c.prepare("SELECT id,source_id,posted_on,account,debit_paise,credit_paise FROM journal_lines WHERE farm_id=?1 AND LOWER(account) LIKE ?2 ESCAPE '!' AND (?3='' OR posted_on>=?3) AND (?4='' OR posted_on<=?4) ORDER BY ordinal DESC LIMIT ?5 OFFSET ?6").map_err(internal)?;
        let rows=stmt.query_map(params![farm,pattern,from,to,limit,offset],|r|Ok(json!({"id":r.get::<_,String>(0)?,"sourceId":r.get::<_,String>(1)?,"date":r.get::<_,String>(2)?,"account":r.get::<_,String>(3)?,"debitPaise":r.get::<_,i64>(4)?,"creditPaise":r.get::<_,i64>(5)?}))).map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
        return Ok((rows, total));
    }
    let total:i64=c.query_row("SELECT COUNT(*) FROM erp_records WHERE farm_id=?1 AND kind=?2 AND LOWER(payload) LIKE ?3 ESCAPE '!' AND (?4='' OR recorded_on>=?4) AND (?5='' OR recorded_on<=?5)",params![farm,kind,pattern,from,to],|r|r.get(0)).map_err(internal)?;
    let mut stmt=c.prepare("SELECT payload,version FROM erp_records WHERE farm_id=?1 AND kind=?2 AND LOWER(payload) LIKE ?3 ESCAPE '!' AND (?4='' OR recorded_on>=?4) AND (?5='' OR recorded_on<=?5) ORDER BY ordinal DESC LIMIT ?6 OFFSET ?7").map_err(internal)?;
    let rows = stmt
        .query_map(params![farm, kind, pattern, from, to, limit, offset], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(internal)?;
    let mut values = vec![];
    for row in rows {
        let (raw, version) = row.map_err(internal)?;
        let mut r: Value = serde_json::from_str(&raw).map_err(internal)?;
        r["version"] = json!(version);
        values.push(r)
    }
    Ok((values, total))
}
