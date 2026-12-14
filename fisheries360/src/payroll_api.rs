use crate::*;

pub async fn preview(State(state):State<AppState>,h:HeaderMap,Json(v):Json<Value>)->ApiResult<Json<Value>> {
    local_request(&h)?;let farm=farm_id(&h)?;
    database(state,move|c|{
        let user=auth::user(c,&h)?;user.farm(farm)?;
        policy::require(c,&user,farm,"people.create")?;
        let d=read(c,farm)?;
        Ok(Json(domain::payroll_preview(&d,&v).map_err(invalid)?))
    }).await
}
