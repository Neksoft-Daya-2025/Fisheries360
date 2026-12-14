use crate::*;
pub fn schema(c: &Connection) -> ApiResult<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS weather_cache(farm_id INTEGER PRIMARY KEY REFERENCES farms(id),settings_id TEXT NOT NULL,fetched_at INTEGER NOT NULL,payload TEXT NOT NULL CHECK(json_valid(payload)));").map_err(internal)
}
fn provider_error() -> ApiError {
    ApiError(StatusCode::BAD_GATEWAY,"Weather provider is unavailable or returned an invalid response. On-site observations remain available.".into())
}
pub async fn forecast(State(state): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    fetch_forecast(state, h, None).await
}

// A one-time device location must never overwrite a farm's settings or cached forecast.
pub async fn nearby(
    State(state): State<AppState>, h: HeaderMap, Json(input): Json<Value>,
) -> ApiResult<Json<Value>> {
    let coordinate = |key: &str, limit: f64| {
        input[key].as_f64()
            .filter(|v| v.abs() <= limit)
            .map(|v| (v * 100.0).round() / 100.0)
            .ok_or_else(|| invalid("Invalid location coordinates."))
    };
    let point = (coordinate("latitude", 90.0)?, coordinate("longitude", 180.0)?);
    fetch_forecast(state, h, Some(point)).await
}

async fn fetch_forecast(
    state: AppState, h: HeaderMap, point: Option<(f64, f64)>,
) -> ApiResult<Json<Value>> {
    local_request(&h)?;
    let farm = farm_id(&h)?;
    let hh = h.clone();
    let (settings, cached) = database(state.clone(), move |c| {
        let u = auth::user(c, &hh)?;
        policy::require(c, &u, farm, "production.read")?;
        policy::require(c, &u, farm, "devices.read")?;
        let d = read(c, farm)?;
        let settings = domain::rows(&d, "weatherSettings")
            .last()
            .cloned()
            .ok_or_else(|| invalid("Configure the farm coordinates and weather provider first."))?;
        if settings["provider"] == "Disabled" {
            return Err(invalid(
                "Weather provider is disabled. You can record on-site weather instead.",
            ));
        }
        if let Some((latitude, longitude)) = point {
            return Ok((json!({
                "provider": settings["provider"], "locationName": "Your location",
                "latitude": latitude, "longitude": longitude
            }), None));
        }
        let cached: Option<(String, i64, String)> = c
            .query_row(
                "SELECT settings_id,fetched_at,payload FROM weather_cache WHERE farm_id=?1",
                [farm],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(internal)?;
        Ok((
            settings.clone(),
            cached.filter(|r| r.0 == settings["id"].as_str().unwrap()),
        ))
    })
    .await?;
    if let Some((_, time, payload)) = &cached {
        if auth::epoch() - time < 600 {
            return Ok(Json(serde_json::from_str(payload).map_err(internal)?));
        }
    }
    let commercial = settings["provider"] == "Open-Meteo commercial";
    let key = if commercial {
        Some(
            std::env::var("OPEN_METEO_API_KEY")
                .ok()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    invalid("Commercial weather requires OPEN_METEO_API_KEY on the server.")
                })?,
        )
    } else {
        None
    };
    let url = if commercial {
        "https://customer-api.open-meteo.com/v1/forecast"
    } else {
        "https://api.open-meteo.com/v1/forecast"
    };
    let mut query=vec![("latitude",settings["latitude"].to_string()),("longitude",settings["longitude"].to_string()),("current","temperature_2m,relative_humidity_2m,precipitation,wind_speed_10m,weather_code,surface_pressure,is_day".into()),("daily","temperature_2m_max,temperature_2m_min,precipitation_sum,precipitation_probability_max,wind_speed_10m_max,weather_code".into()),("forecast_days","7".into()),("timezone","auto".into())];
    if let Some(key) = key {
        query.push(("apikey", key));
    }
    let fetched=async{
  let client=reqwest::Client::builder().timeout(Duration::from_secs(10)).connect_timeout(Duration::from_secs(4)).redirect(reqwest::redirect::Policy::none()).build().map_err(|_|provider_error())?;
  let mut response=client.get(url).query(&query).send().await.map_err(|_|provider_error())?.error_for_status().map_err(|_|provider_error())?;
  let mut body=Vec::new();while let Some(chunk)=response.chunk().await.map_err(|_|provider_error())?{if body.len()+chunk.len()>262144{return Err(provider_error());}body.extend_from_slice(&chunk);}
  let data:Value=serde_json::from_slice(&body).map_err(|_|provider_error())?;
  if !data["current"].is_object()||!data["daily"]["time"].is_array(){return Err(provider_error());}
  Ok(json!({"provider":"Open-Meteo","source":"Weather model forecast; not a pond sensor","locationName":settings["locationName"],"latitude":settings["latitude"],"longitude":settings["longitude"],"fetchedAt":domain::now(),"stale":false,"forecast":data}))
 }.await;
    let payload = match fetched {
        Ok(v) => v,
        Err(e) => {
            if let Some((_, _, old)) = cached {
                let mut v: Value = serde_json::from_str(&old).map_err(internal)?;
                v["stale"] = json!(true);
                v["warning"] = json!(
                    "Provider unavailable. Showing the last cached forecast; check its date."
                );
                return Ok(Json(v));
            }
            return Err(e);
        }
    };
    if point.is_some() { return Ok(Json(payload)); }
    let copy = payload.clone();
    let setting_id = settings["id"].as_str().unwrap().to_string();
    database(state,move|c|{let u=auth::user(c,&h)?;policy::require(c,&u,farm,"production.read")?;policy::require(c,&u,farm,"devices.read")?;c.execute("INSERT INTO weather_cache(farm_id,settings_id,fetched_at,payload)VALUES(?1,?2,?3,?4)ON CONFLICT(farm_id)DO UPDATE SET settings_id=excluded.settings_id,fetched_at=excluded.fetched_at,payload=excluded.payload",params![farm,setting_id,auth::epoch(),copy.to_string()]).map_err(internal)?;Ok(())}).await?;
    Ok(Json(payload))
}
