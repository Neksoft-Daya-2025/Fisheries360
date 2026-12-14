//! Explicit account-to-employee links and isolated employee leave workspace.
use crate::*;
use rusqlite::{params,OptionalExtension};
pub fn schema(c:&Connection)->ApiResult<()> {
 c.execute_batch("CREATE TABLE IF NOT EXISTS employee_accounts(farm_id INTEGER NOT NULL REFERENCES farms(id),user_id INTEGER NOT NULL REFERENCES users(id),employee_id TEXT NOT NULL,PRIMARY KEY(farm_id,user_id),UNIQUE(farm_id,employee_id));CREATE TABLE IF NOT EXISTS leave_requests(id TEXT PRIMARY KEY,farm_id INTEGER NOT NULL REFERENCES farms(id),user_id INTEGER NOT NULL REFERENCES users(id),employee_id TEXT NOT NULL,start_date TEXT NOT NULL,end_date TEXT NOT NULL,reason TEXT NOT NULL,status TEXT NOT NULL,version INTEGER NOT NULL DEFAULT 1,reviewer_id INTEGER,review_note TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL);").map_err(internal)
}
fn employee(c:&Connection,farm:i64,user:i64)->ApiResult<Option<String>> {c.query_row("SELECT employee_id FROM employee_accounts WHERE farm_id=?1 AND user_id=?2",params![farm,user],|r|r.get(0)).optional().map_err(internal)}
fn leaves(c:&Connection,farm:i64,owner:Option<i64>)->ApiResult<Vec<Value>> {
 let mut q=c.prepare("SELECT id,user_id,employee_id,start_date,end_date,reason,status,version,review_note FROM leave_requests WHERE farm_id=?1 AND (?2 IS NULL OR user_id=?2) ORDER BY created_at DESC LIMIT 500").map_err(internal)?;
 let rows=q.query_map(params![farm,owner],|r|Ok(json!({"id":r.get::<_,String>(0)?,"userId":r.get::<_,i64>(1)?,"employeeId":r.get::<_,String>(2)?,"start":r.get::<_,String>(3)?,"end":r.get::<_,String>(4)?,"reason":r.get::<_,String>(5)?,"status":r.get::<_,String>(6)?,"version":r.get::<_,i64>(7)?,"reviewNote":r.get::<_,String>(8)?}))).map_err(internal)?;
 rows.collect::<Result<Vec<_>,_>>().map_err(internal)
}
pub async fn own(State(state):State<AppState>,h:HeaderMap)->ApiResult<Json<Value>> {
 let farm=farm_id(&h)?;database(state,move|c|{let u=auth::user(c,&h)?;u.farm(farm)?;let Some(id)=employee(c,farm,u.id)? else{return Ok(Json(json!({"linked":false})))};let d=read(c,farm)?;
 let person=d["employees"].as_array().and_then(|r|r.iter().find(|r|r["id"]==id)).ok_or_else(||invalid("Employee link requires administrator review."))?;
 let owned=|kind:&str|d[kind].as_array().map(|rows|rows.iter().filter(|r|r["employeeId"]==id&&r["reversed"]!=true).cloned().collect::<Vec<_>>()).unwrap_or_default();
 Ok(Json(json!({"linked":true,"employee":{"id":id,"name":person["name"],"jobTitle":person["jobTitle"],"contact":person["contact"]},"attendance":owned("attendance"),"payroll":owned("payroll"),"payrollRuns":owned("payrollRuns"),"settlements":owned("payrollSettlements"),"leave":leaves(c,farm,Some(u.id))?}))) }).await
}
pub async fn links(State(state):State<AppState>,h:HeaderMap,Json(v):Json<Value>)->ApiResult<Json<Value>> {
 local_request(&h)?;let farm=farm_id(&h)?;database(state,move|c|{let u=auth::user(c,&h)?;u.farm(farm)?;if u.role!="admin"{return Err(ApiError(StatusCode::FORBIDDEN,"Only administrators may link employee identities.".into()))}
 let uid=v["userId"].as_i64().filter(|n|*n>0).ok_or_else(||invalid("Choose a user account."))?;let id=v["employeeId"].as_str().ok_or_else(||invalid("Choose an employee."))?;
 let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
 let account:Option<(String,String)>=tx.query_row("SELECT role,farms FROM users WHERE id=?1 AND disabled=0",[uid],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;
 let (role,farms)=account.ok_or_else(||invalid("Active account not found."))?;let farms:Vec<i64>=serde_json::from_str(&farms).map_err(internal)?;if role!="admin"&&!farms.contains(&farm){return Err(invalid("Grant this account access to the farm first."))}
 if !id.is_empty() {let d=read(&tx,farm)?;if !d["employees"].as_array().is_some_and(|rows|rows.iter().any(|r|r["id"]==id)){return Err(invalid("Employee not found in this farm."))}}
 tx.execute("DELETE FROM employee_accounts WHERE farm_id=?1 AND user_id=?2",params![farm,uid]).map_err(internal)?;
 if !id.is_empty(){tx.execute("INSERT INTO employee_accounts(farm_id,user_id,employee_id) VALUES(?1,?2,?3)",params![farm,uid,id]).map_err(|_|invalid("This employee is already linked to another account."))?;}
 enterprise::event(&tx,&u,Some(farm),"employee.link",&uid.to_string(),json!({"employeeId":id}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"ok":true}))) }).await
}
pub async fn request(State(state):State<AppState>,h:HeaderMap,Json(v):Json<Value>)->ApiResult<Json<Value>> {
 local_request(&h)?;let farm=farm_id(&h)?;database(state,move|c|{let u=auth::user(c,&h)?;u.farm(farm)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let id=employee(&tx,farm,u.id)?.ok_or_else(||invalid("Ask an administrator to link your employee profile."))?;
 let parse=|key:&str|->ApiResult<String>{let s=v[key].as_str().unwrap_or("");let date=chrono::NaiveDate::parse_from_str(s,"%Y-%m-%d").map_err(|_|invalid("Use valid leave dates."))?;if date.format("%Y-%m-%d").to_string()!=s{return Err(invalid("Use YYYY-MM-DD dates."))}Ok(s.into())};
 let start=parse("start")?;let end=parse("end")?;if end<start{return Err(invalid("Leave end precedes its start."))}let reason=v["reason"].as_str().unwrap_or("").trim();if reason.is_empty()||reason.len()>1000{return Err(invalid("Enter a reason of up to 1000 characters."))}
 let overlaps:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM leave_requests WHERE farm_id=?1 AND employee_id=?2 AND status IN('Submitted','Approved') AND start_date<=?3 AND end_date>=?4)",params![farm,id,end,start],|r|r.get(0)).map_err(internal)?;if overlaps{return Err(invalid("This leave overlaps an active request."))}
 let key=uuid::Uuid::new_v4().to_string();tx.execute("INSERT INTO leave_requests(id,farm_id,user_id,employee_id,start_date,end_date,reason,status,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,'Submitted',?8)",params![key,farm,u.id,id,start,end,reason,domain::now()]).map_err(internal)?;
 enterprise::event(&tx,&u,Some(farm),"leave.submit",&key,json!({}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"id":key,"status":"Submitted"}))) }).await
}
pub async fn review_list(State(state):State<AppState>,h:HeaderMap)->ApiResult<Json<Value>> {let farm=farm_id(&h)?;database(state,move|c|{let u=auth::user(c,&h)?;u.farm(farm)?;policy::require(c,&u,farm,"people.read")?;Ok(Json(json!(leaves(c,farm,None)?))) }).await}
pub async fn review(State(state):State<AppState>,h:HeaderMap,Json(v):Json<Value>)->ApiResult<Json<Value>> {
 local_request(&h)?;let farm=farm_id(&h)?;database(state,move|c|{let u=auth::user(c,&h)?;u.farm(farm)?;policy::require(c,&u,farm,"people.approve")?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;
 let id=v["id"].as_str().ok_or_else(||invalid("Request required."))?;let version=v["version"].as_i64().ok_or_else(||invalid("Version required."))?;let status=v["status"].as_str().filter(|s|["Approved","Rejected"].contains(s)).ok_or_else(||invalid("Choose Approved or Rejected."))?;let note=v["note"].as_str().unwrap_or("").trim();if note.len()>1000||note.is_empty(){return Err(invalid("Enter a review note."))}
 let changed=tx.execute("UPDATE leave_requests SET status=?1,version=version+1,reviewer_id=?2,review_note=?3 WHERE id=?4 AND farm_id=?5 AND version=?6 AND status='Submitted' AND user_id<>?2",params![status,u.id,note,id,farm,version]).map_err(internal)?;if changed!=1{return Err(invalid("Request changed, was already reviewed, or belongs to you. Refresh and use an independent reviewer."))}
 enterprise::event(&tx,&u,Some(farm),"leave.review",id,json!({"status":status,"note":note}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"ok":true}))) }).await
}
