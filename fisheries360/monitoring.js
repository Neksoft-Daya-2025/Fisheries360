"use strict";
const waterMetrics = [
 ['temperature','Water temperature','°C',-5,60],['oxygen','Dissolved oxygen','mg/L',0,40],['ph','pH','pH',0,14],
 ['turbidity','Turbidity','NTU',0,10000],['secchiDepth','Secchi transparency','cm',0,1000],
 ['ammonia','Ammonia (record test basis)','mg/L',0,100],['nitrite','Nitrite','mg/L',0,100],['nitrate','Nitrate','mg/L',0,1000],
 ['salinity','Salinity','ppt',0,100],['conductivity','Conductivity','µS/cm',0,200000],['tds','Dissolved solids','mg/L',0,100000],
 ['alkalinity','Alkalinity as CaCO₃','mg/L',0,2000],['hardness','Hardness as CaCO₃','mg/L',0,5000],['orp','Redox potential','mV',-2000,2000],
 ['waterLevel','Water depth / level','m',0,100],['flowRate','Flow rate','L/min',0,100000]
];
const monitorOptional=f=>({...f,optional:true});
const waterField=(key,label,min,max)=>({...field(key,label,'number'),optional:true,min,max});
for(const [key,label,unit]of waterMetrics)labels[key]=key==="ph"?"pH":`${label} ${unit}`;
definitions.readings.description='Record only measured parameters. Blank means not measured. Turbidity and clarity do not establish microbiological cleanliness.';
definitions.readings.fields=[relation('pondId','Pond','ponds'),when,monitorOptional(field('measuredAt','Measured at (local time; date converts to UTC)','datetime-local')),...waterMetrics.map(([k,l,u,min,max])=>waterField(k,`${l} (${u})`,min,max)),monitorOptional(field('note','Test method, ammonia basis, observations or sample reference'))];
definitions.readings.columns=['pondId','date','measuredAt','temperature','oxygen','ph','turbidity','secchiDepth','ammonia','nitrite','salinity','source'];
Object.assign(definitions,{
 iot:{title:'IoT command centre',group:'Monitoring',control:true,icon:'⚙',description:'Gateway contact, sensor mappings and water alerts. A heartbeat establishes contact, not sensor accuracy or fresh water measurements.'},
 sensorMappings:{title:'Sensor field mappings',group:'Monitoring',icon:'⚙',description:'Latest mapping per device and metric applies. Canonical value = raw numeric value × scale + offset. Configure actual sensor units and verify calibration.',fields:[when,relation('deviceId','Gateway device','devices'),field('metric','Canonical water metric','select',waterMetrics.map(m=>m[0])),field('sourceKey','Vendor field path, for example water.temp_f'),{...field('scale','Multiply raw value by','number'),min:-1000000,max:1000000,step:'any'},{...field('offset','Then add','number'),min:-1000000,max:1000000,step:'any'},field('sourceUnit','Original sensor unit')],columns:['date','deviceId','metric','sourceKey','scale','offset','sourceUnit']},
 deviceProfiles:{title:'Gateway contact settings',group:'Monitoring',icon:'⚙',description:'Latest settings per device apply. Contact timeout is separate from stale water measurements and calibration checks.',fields:[when,relation('deviceId','Gateway device','devices'),{...field('offlineSeconds','Offline after seconds','integer'),min:10,max:86400},field('description','Installation / hardware notes')],columns:['date','deviceId','offlineSeconds','description']},
 monitoring:{title:'Water & IoT monitor',group:'Monitoring',icon:'◉',control:true,description:'Measurements, freshness, configured alerts, turbidity history and calibration.'},
 fishMonitoring:{title:'Fish health & detection',group:'Monitoring',icon:'◈',control:true,description:'Growth, health, appetite, observed location/count and stock-ledger population.'},
 weather:{title:'Weather & forecast',group:'Monitoring',icon:'☀',control:true,description:'On-site weather and a location forecast. Air temperature is separate from measured pond water temperature.'},
 monitoringProfiles:{title:'Water alert profiles',group:'Monitoring',icon:'⚙',description:'Latest saved profile per pond applies. Blank disables a limit. Review targets for your species, life stage and test method.',fields:[when,relation('pondId','Pond','ponds'),field('staleMinutes','Measurements stale after (minutes)','integer'),...waterMetrics.flatMap(([k,l,u,min,max])=>[waterField(k+'Min',`${l}: lower limit (${u})`,min,max),waterField(k+'Max',`${l}: upper limit (${u})`,min,max)]),field('reason','Species/stage, test basis and reason for limits')],columns:['date','pondId','staleMinutes','temperatureMin','temperatureMax','oxygenMin','phMin','phMax','turbidityMax','reason']},
 waterActions:{title:'Water care & cleaning',group:'Monitoring',icon:'↻',description:'Cleaning, filters/sludge, water exchanges, lab sampling and follow-up. No equipment is actuated automatically.',fields:[when,relation('pondId','Pond','ponds'),field('activity','Activity','select',['Water exchange','Pond cleaning','Filter cleaning','Aeration check','Sludge removal','Lab sample','Other']),field('exchangePercent','Water exchanged (%; 0 for other activities)','number'),field('finding','Observed condition / lab reference'),field('actionTaken','Action actually completed'),field('followUpDate','Follow-up date','date')],columns:['date','pondId','activity','exchangePercent','finding','actionTaken','followUpDate']},
 fishObservations:{title:'Fish observations & detections',group:'Monitoring',icon:'◈',description:'Camera/sonar counts are estimates in their field of view. Observations do not change the stock ledger or diagnose disease.',fields:[when,relation('pondId','Pond','ponds'),monitorOptional(batch),field('method','Observation method','select',['Manual observation','Camera estimate','Sonar estimate']),field('appetite','Appetite','select',['Not assessed','Normal','Reduced','Not feeding']),field('behaviour','Behaviour','select',['Not assessed','Normal','Surface gasping','Erratic swimming','Lethargic','Crowding']),waterField('estimatedCount','Estimated visible/sample count',0,1e12),waterField('confidence','Count confidence % (required for camera/sonar)',0,100),waterField('depth','Observed depth (m; blank if unknown)',0,100),field('zone','Pond zone / camera sector'),field('signs','Visible signs or inspection notes'),field('evidenceReference','Frame / sonar / sample reference')],columns:['date','pondId','batchId','method','estimatedCount','confidence','depth','zone','appetite','behaviour','signs','evidenceReference','source']},
 calibrations:{title:'Sensor calibration',group:'Monitoring',icon:'⚙',description:'A recent gateway message does not establish sensor accuracy. Record calibration per parameter.',fields:[when,relation('deviceId','Device','devices'),field('metric','Metric','select',[...waterMetrics.map(m=>m[0]),'fishCount']),field('nextDue','Next calibration due','date'),field('reference','Calibration reference'),field('method','Method and result')],columns:['date','deviceId','metric','nextDue','reference','method']},
 weatherSettings:{title:'Farm weather location',group:'Monitoring',icon:'⌖',description:'Latest saved configuration applies. Public Open-Meteo is for non-commercial use; commercial use requires a server API key. Disabled makes no requests.',fields:[when,field('locationName','Farm location label'),{...field('latitude','Latitude (−90 to 90)','number'),min:-90,max:90,step:'any'},{...field('longitude','Longitude (−180 to 180)','number'),min:-180,max:180,step:'any'},field('provider','Forecast provider','select',['Disabled','Open-Meteo non-commercial','Open-Meteo commercial'])],columns:['date','locationName','latitude','longitude','provider']},
 weatherReadings:{title:'On-site weather log',group:'Monitoring',icon:'☀',description:'Farm weather-station measurements. Describe the rainfall accumulation period in the note.',fields:[when,waterField('airTemperature','Air temperature (°C)',-80,70),waterField('humidity','Relative humidity (%)',0,100),waterField('rainfall','Rainfall (mm)',0,3000),waterField('windSpeed','Wind speed (km/h)',0,500),waterField('pressure','Pressure (hPa)',500,1200),field('note','Station, time and accumulation period')],columns:['date','airTemperature','humidity','rainfall','windSpeed','pressure','note','source']}
});
for(const k of ['monitoringProfiles','waterActions','fishObservations','weatherReadings'])permissionResource[k]='production';
for(const k of ['iot','sensorMappings','deviceProfiles','calibrations','weatherSettings'])permissionResource[k]='devices';
definitions.devices.fields.find(f=>f.key==='protocol').source=['HTTP gateway','MQTT adapter','Manual','Camera gateway','Sonar gateway'];
Object.assign(labels,{measuredAt:'Measured at (UTC)',staleMinutes:'Stale after (min)',estimatedCount:'Observed count estimate',confidence:'Confidence %',depth:'Depth m',zone:'Pond zone',evidenceReference:'Evidence reference',appetite:'Appetite',behaviour:'Behaviour',nextDue:'Calibration due',latitude:'Latitude',longitude:'Longitude',airTemperature:'Air temp °C',humidity:'Humidity %',rainfall:'Rainfall mm',windSpeed:'Wind km/h',pressure:'Pressure hPa'});
let monitoringPond='',monitorMetric='temperature',weatherSnapshot=null,weatherFarm=null,weatherBusy=false,monitorAuto=true,monitorRefreshBusy=false;
const farmClock=new Intl.DateTimeFormat("en-IN",{day:"numeric",month:"short",year:"numeric",hour:"2-digit",minute:"2-digit",hour12:true,timeZone:"Asia/Kolkata"});
function readingTime(value){
  return typeof value==="string" && value.includes("T") && Number.isFinite(Date.parse(value)) ? farmClock.format(new Date(value))+" IST" : value;
}
function measurementTime(r){if(r.measuredAt)return Date.parse(r.measuredAt);if(r.createdAt?.startsWith(r.date))return Date.parse(r.createdAt);return Date.parse(r.date+'T00:00:00Z')}
function pondProfile(p){return list('monitoringProfiles').filter(x=>x.pondId===p.id).at(-1)||{oxygenMin:p.oxygenMin,staleMinutes:360}}
function metricReadings(p,key){return list('readings').filter(r=>r.pondId===p.id&&Number.isFinite(r[key])).sort((a,b)=>measurementTime(a)-measurementTime(b)||String(a.createdAt||'').localeCompare(b.createdAt||''))}
function waterBreach(value,min,max) {
 return Number.isFinite(min)&&value<min?'Below limit':Number.isFinite(max)&&value>max?'Above limit':null;
}
function metricState(p,key,now=Date.now()){
 const readings=metricReadings(p,key),r=readings.at(-1),profile=pondProfile(p),min=profile[key+'Min'],max=profile[key+'Max'];
 if(!r)return {status:'Not measured',r:null,min,max};
 const value=r[key],stale=now-measurementTime(r)>Number(profile.staleMinutes||360)*60000;
 const breach=v=>waterBreach(v,min,max);
 const problem=breach(value);let since=null;if(problem){let i=readings.length-1;while(i>0&&breach(readings[i-1][key])===problem)i--;since=readings[i].measuredAt||readings[i].date;}
 return {r,value,min,max,stale,since,problem,status:stale?'Stale reading':problem||((Number.isFinite(min)||Number.isFinite(max))?'Within configured limits':'No limits configured')};
}
function waterAlerts(){const alerts=[];for(const p of list('ponds'))for(const [key,label,unit]of waterMetrics){const s=metricState(p,key);if(s.problem||((Number.isFinite(s.min)||Number.isFinite(s.max))&&(!s.r||s.stale)))alerts.push({pond:p,key,label,unit,...s})}return alerts}
function monitoringSummary(){
  if(!hasPermission("production.read"))return "";
  const alerts=waterAlerts();
  const stale=list("ponds").filter(p=>waterMetrics.every(([k])=>{
    const state=metricState(p,k);
    return !state.r||state.stale;
  })).length;
  const links=[
    ["feed","box","Feeding","Feed log"],
    ["samples","fish","Growth","Weight samples"],
    ["iot","signal","Sensors","Gateway status"],
    ["tasks","checklist","Farm tasks","Work schedule"]
  ].filter(([key])=>canReadModule(key));
  return `<section class="farm-rounds" aria-label="Daily farm checks">
    <a href="#monitoring" class="water-check ${alerts.length||stale?"check-warning":""}">
      <span class="round-symbol">${uiIcon("water")}</span>
      <span><strong>Water quality · ${num(alerts.length)} ${alerts.length===1?"alert":"alerts"}</strong>
      <small>${list("ponds").length ? (stale ? num(stale)+(stale===1?" pond":" ponds")+" without fresh readings" : "Review oxygen, pH and turbidity") : "Add a pond to start monitoring"}</small></span>
      <span aria-hidden="true">→</span>
    </a>
    ${links.map(([key,icon,label,hint])=>`<a href="#${key}" class="round-link"><span class="round-symbol">${uiIcon(icon)}</span><span><strong>${label}</strong><small>${hint}</small></span></a>`).join("")}
  </section>`;
}
function monitoringValue(k,r,c){if(k==='devices'&&c==='status'&&data.iot){const status=data.iot.devices.find(x=>x.id===r.id);return status?esc(status.connection):'No contact';}if(k==='devices'&&c==='status'){const latest=[...list('readings'),...list('fishObservations')].filter(x=>x.deviceId===r.id).sort((a,b)=>String(b.createdAt||'').localeCompare(a.createdAt||''))[0];return latest?.demo?'Demo simulation':!latest?'Not connected':Date.now()-Date.parse(latest.createdAt)<300000?'Gateway active':'Gateway stale'}return undefined}
function metricChart(p,key){
 const m=waterMetrics.find(m=>m[0]===key),rows=metricReadings(p,key).slice(-100);
 if(!rows.length)return '<p class="empty">No measured history for this parameter.</p>';
 const low=Math.min(...rows.map(r=>r[key])),high=Math.max(...rows.map(r=>r[key])),span=high-low||1,t0=measurementTime(rows[0]),duration=measurementTime(rows.at(-1))-t0||1;
 const points=rows.map(r=>({x:45+(rows.length===1?250:(measurementTime(r)-t0)/duration*500),y:155-(r[key]-low)/span*120,r}));
 return `<figure class="monitor-chart"><figcaption>${esc(m[1])} · ${esc(m[2])} · ${rows.length} recorded samples (latest 100)</figcaption><svg viewBox="0 0 600 200" role="img" aria-label="${esc(m[1])} measurement history"><line x1="45" y1="155" x2="555" y2="155" stroke="currentColor" opacity=".2"/><polyline points="${points.map(p=>p.x+','+p.y).join(' ')}" fill="none" stroke="#148a8a" stroke-width="3"/>${points.map(p=>`<circle cx="${p.x}" cy="${p.y}" r="4" fill="#148a8a"><title>${esc(readingTime(p.r.measuredAt)||p.r.date)}: ${p.r[key]} ${esc(m[2])}</title></circle>`).join('')}<text x="2" y="35" font-size="11" fill="currentColor">${num(high)}</text><text x="2" y="158" font-size="11" fill="currentColor">${num(low)}</text><text x="45" y="185" font-size="11" fill="currentColor">${esc(rows[0].date)}</text><text x="465" y="185" font-size="11" fill="currentColor">${esc(rows.at(-1).date)}</text></svg></figure>`;
}
function monitoringContent(k){
 if(k==='iot')return iotContent();
 if(k==='weather')return weatherContent();
 if(k==='fishMonitoring')return fishContent();
 const ponds=list('ponds'),p=ponds.find(p=>p.id===monitoringPond)||ponds[0];
 if(!p)return '<section class="panel"><h2>Water & IoT monitor</h2><p>Add a pond to start monitoring its water.</p><a href="#ponds">Ponds & tanks →</a></section>';
 const alerts=waterAlerts().filter(a=>a.pond.id===p.id),profile=pondProfile(p);
 return `<section class="panel"><div class="toolbar"><label>Pond <select id="monitor-pond">${ponds.map(x=>`<option value="${esc(x.id)}" ${x.id===p.id?'selected':''}>${esc(x.name)}</option>`).join('')}</select></label><button id="monitor-auto">${monitorAuto?'Auto-refresh: 60s':'Auto-refresh: off'}</button><a href="#readings">Record measurements →</a><a href="#monitoringProfiles">Configure limits →</a><a href="#waterActions">Cleaning & water care →</a></div><p class="subtitle">${esc(p.species)} · fresh for ${num(profile.staleMinutes||360)} minutes · each parameter shows its latest measurement.</p><div class="monitor-cards">${waterMetrics.map(([key,label,unit])=>{const s=metricState(p,key);return `<article class="monitor-card"><small>${esc(label)}</small><strong>${s.r?num(s.value):'—'} <span>${esc(unit)}</span></strong>${badge(s.status,s.problem||s.stale||!s.r?'warn':'')}${s.r?.demo ? '<small>Simulated reading</small>' : ''}<small>${s.r?esc(readingTime(s.r.measuredAt)||s.r.date):'Connect a sensor or record a test'}</small></article>`}).join('')}</div></section><section class="panel"><div class="section-head"><h2>Measurement history</h2><select id="monitor-metric">${waterMetrics.map(([key,l])=>`<option value="${key}" ${key===monitorMetric?'selected':''}>${esc(l)}</option>`).join('')}</select></div>${metricChart(p,monitorMetric)}</section><div class="two-col"><section class="panel"><h2>Water attention log</h2>${alerts.length?table(['Parameter','Latest status','Last value','Recorded breach since'],alerts.map(a=>[esc(a.label),esc(a.status+(a.stale&&a.problem?' · last reading '+a.problem:'')),a.r?`${num(a.value)} ${esc(a.unit)}`:'Not measured',esc(readingTime(a.since)||'—')])):'<p>No configured-limit breaches in the latest recorded data. Unmeasured parameters remain unknown.</p>'}<p class="chart-caption">Turbidity measures cloudiness. Clarity, colour and cleaning logs cannot confirm microbial or chemical safety. Review limits for species, life stage and test units. Breach start means the earliest consecutive recorded breach, not the exact physical onset.</p></section><section class="panel"><h2>Sensor calibration & follow-up</h2>${calibrationContent(p)}${table(['Water care','Follow-up','Finding'],list('waterActions').filter(a=>a.pondId===p.id).slice(-5).reverse().map(a=>[esc(a.activity),esc(a.followUpDate),esc(a.finding)]))}</section></div>`;
}
function calibrationContent(p){
 const devices=list('devices').filter(d=>d.pondId===p.id);if(!devices.length)return '<p>No devices registered for this pond.</p>';
 return table(['Device','Gateway','Latest calibration / next due'],devices.map(d=>{const latest=new Map();for(const c of list('calibrations').filter(c=>c.deviceId===d.id))latest.set(c.metric,c);return [esc(d.name),esc(monitoringValue('devices',d,'status')),latest.size?[...latest.values()].map(c=>`${esc(c.metric)}: ${esc(c.nextDue)}${c.nextDue<today()?' · OVERDUE':''}`).join('<br>'):'No calibration record']}));
}
function fishContent(){
 return `<section class="panel"><div class="section-head"><h2>Fish population & growth</h2><a href="#fishObservations">Record observation →</a></div>${table(['Batch / pond','Stock-ledger live count','Latest average weight','Estimated biomass kg','Latest appetite / behaviour','Latest observed location/count'],list('batches').filter(b=>!b.closed).map(b=>{const sample=list('samples').filter(s=>s.batchId===b.id).sort((a,b)=>String(a.date).localeCompare(b.date)||String(a.createdAt||'').localeCompare(b.createdAt||'')).at(-1),weight=sample?.averageWeight??b.initialWeight,obs=list('fishObservations').filter(o=>o.batchId===b.id).sort((a,b)=>measurementTime(a)-measurementTime(b)).at(-1);return [esc(b.name+' / '+referenceName('ponds',b.pondId)),num(liveCount(b)),`${num(weight)} g${sample?' · '+esc(sample.date):' · initial weight'}`,num(liveCount(b)*Number(weight)/1000),obs?esc(obs.appetite+' / '+obs.behaviour):'Not assessed',obs?esc(`${obs.method}: ${obs.estimatedCount??'unknown'} in ${obs.zone}; depth ${obs.depth??'unknown'} m; confidence ${obs.confidence??'unknown'}% · ${readingTime(obs.measuredAt)||obs.date}`):'No detection recorded']}))}<p class="chart-caption">Biomass uses the latest sample or initial weight and ledger live count. Camera/sonar counts cover a sample or field of view and are never added together as a pond census.</p></section><section class="panel"><h2>Latest detections and locations</h2>${table(['Observed','Pond / batch','Method','Observed count','Confidence %','Zone / depth','Evidence'],list('fishObservations').slice().sort((a,b)=>measurementTime(b)-measurementTime(a)).slice(0,30).map(o=>[esc(readingTime(o.measuredAt)||o.date),esc(referenceName('ponds',o.pondId)+(o.batchId?' / '+referenceName('batches',o.batchId):' / unassigned batch')),esc(o.method),Number.isFinite(o.estimatedCount)?num(o.estimatedCount):'Not assessed',Number.isFinite(o.confidence)?num(o.confidence):'Unknown',esc(o.zone+' / '+(o.depth??'unknown')+' m'),esc(o.evidenceReference)]))}</section><section class="panel"><h2>Health observation history requiring review</h2>${table(['Observed','Pond','Appetite','Behaviour','Signs','Evidence'],list('fishObservations').filter(o=>['Reduced','Not feeding'].includes(o.appetite)||!['Normal','Not assessed'].includes(o.behaviour)).slice(-30).reverse().map(o=>[esc(readingTime(o.measuredAt)||o.date),esc(referenceName('ponds',o.pondId)),esc(o.appetite),esc(o.behaviour),esc(o.signs),esc(o.evidenceReference)]))}<p class="chart-caption">Observations support inspection and veterinary review; no disease diagnosis is inferred. Live detection requires an external camera/sonar processor publishing authenticated observations.</p><a href="#samples">Growth samples →</a> · <a href="#mortality">Mortality →</a> · <a href="#treatments">Health & treatments →</a></section>`;
}
// Condition labels use Open-Meteo's WMO interpretation codes; absent codes stay unknown.
function weatherCondition(code){
 const codes={0:['Clear sky','sun'],1:['Mostly clear','sun'],2:['Partly cloudy','partly'],3:['Overcast','cloud'],45:['Fog','fog'],48:['Freezing fog','fog'],51:['Light drizzle','rain'],53:['Drizzle','rain'],55:['Heavy drizzle','rain'],56:['Light freezing drizzle','sleet'],57:['Heavy freezing drizzle','sleet'],61:['Light rain','rain'],63:['Rain','rain'],65:['Heavy rain','rain'],66:['Light freezing rain','sleet'],67:['Heavy freezing rain','sleet'],71:['Light snow','snow'],73:['Snow','snow'],75:['Heavy snow','snow'],77:['Snow grains','snow'],80:['Light showers','rain'],81:['Rain showers','rain'],82:['Intense showers','rain'],85:['Light snow showers','snow'],86:['Heavy snow showers','snow'],95:['Thunderstorm','storm'],96:['Thunderstorm with light hail','storm'],97:['Strong thunderstorm','storm'],99:['Thunderstorm with heavy hail','storm']};
 return Number.isInteger(code)&&codes[code]?{label:codes[code][0],kind:codes[code][1]}:{label:'Condition unavailable',kind:'unknown'};
}
function weatherGraphic(kind,night=false){
 const sun='<circle class="wx-sun" cx="48" cy="42" r="19"/><path class="wx-rays" d="M48 12v-7m0 67v7M18 42h-7m67 0h7M27 21l-5-5m52 52-5-5M27 63l-5 5m52-52-5 5"/>';
 const moon='<path class="wx-moon" d="M65 22a27 27 0 1 0 19 40 26 26 0 0 1-19-40Z"/><circle class="wx-star" cx="89" cy="20" r="2"/>';
 const cloud='<path class="wx-cloud" d="M31 77a17 17 0 1 1 4-33 25 25 0 0 1 47-2 18 18 0 1 1 4 35H31Z"/>';
 const drops='<path class="wx-rain" d="m40 88-5 10m25-10-5 10m25-10-5 10"/>';
 const snow='<path class="wx-snow" d="M38 88v14m-6-10 12 6m0-6-12 6M72 88v14m-6-10 12 6m0-6-12 6"/>';
 let shapes=kind==='sun'?(night?moon:sun):kind==='partly'?`${night?moon:sun}${cloud}`:cloud;
 if(['rain','sleet'].includes(kind))shapes+=drops;
 if(['snow','sleet'].includes(kind))shapes+=snow;
 if(kind==='storm')shapes+='<path class="wx-lightning" d="m64 78-15 22h13l-6 15 25-27H67l8-10Z"/>';
 if(kind==='fog')shapes+='<path class="wx-fog" d="M20 87h75M29 97h58M36 107h42"/>';
 if(kind==='unknown')shapes+='<text class="wx-unknown" x="60" y="66" text-anchor="middle">?</text>';
 return `<svg class="weather-art weather-art-${kind}" viewBox="0 0 120 120" aria-hidden="true" focusable="false">${shapes}</svg>`;
}
function weatherDateLabel(date,options={weekday:'short',day:'numeric',month:'short'}){const d=new Date(String(date)+'T12:00:00Z');return Number.isNaN(d.valueOf())?String(date||'Unknown date'):new Intl.DateTimeFormat('en-IN',{...options,timeZone:'UTC'}).format(d)}
function weatherFetchedLabel(value,timezone){const d=new Date(value);if(Number.isNaN(d.valueOf()))return 'Update time unavailable';try{return new Intl.DateTimeFormat('en-IN',{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit',timeZone:timezone||'UTC',timeZoneName:'short'}).format(d)}catch{return d.toISOString()}}
function weatherTemperatureChart(daily){
 const times=(daily?.time||[]).slice(0,7),values=times.flatMap((_,i)=>[daily.temperature_2m_min?.[i],daily.temperature_2m_max?.[i]]).filter(Number.isFinite);
 if(!values.length)return '<p class="subtitle">Temperature ranges are not available for this forecast.</p>';
 const low=Math.floor(Math.min(...values)-2),high=Math.ceil(Math.max(...values)+2),span=high-low||1,y=v=>156-(v-low)/span*112;
 return `<figure class="weather-range-chart"><svg viewBox="0 0 760 210" role="img" aria-label="Seven-day air-temperature ranges in degrees Celsius. Upper dots are daily maximums and lower dots are daily minimums.">${[low,(low+high)/2,high].map(t=>`<line class="weather-gridline" x1="45" x2="735" y1="${y(t)}" y2="${y(t)}"/><text class="weather-axis" x="4" y="${y(t)+4}">${num(t)}°</text>`).join('')}${times.map((t,i)=>{const min=daily.temperature_2m_min?.[i],max=daily.temperature_2m_max?.[i],x=90+i*100;if(!Number.isFinite(min)||!Number.isFinite(max))return `<text class="weather-axis" x="${x}" y="130" text-anchor="middle">No data</text>`;return `<g><title>${esc(weatherDateLabel(t))}: low ${min}°C, high ${max}°C</title><line class="weather-range-stem" x1="${x}" x2="${x}" y1="${y(min)}" y2="${y(max)}"/><circle class="weather-high-dot" cx="${x}" cy="${y(max)}" r="6"/><circle class="weather-low-dot" cx="${x}" cy="${y(min)}" r="6"/><text class="weather-chart-value" x="${x}" y="${y(max)-12}" text-anchor="middle">${num(max)}°</text><text class="weather-chart-value" x="${x}" y="${y(min)+23}" text-anchor="middle">${num(min)}°</text><text class="weather-axis" x="${x}" y="193" text-anchor="middle">${esc(weatherDateLabel(t,{weekday:'short',day:'numeric'}))}</text></g>`}).join('')}</svg><figcaption>Daily high and low air temperatures · °C · forecast model values</figcaption></figure>`;
}
function weatherModelLabel(value){if(typeof value!=='string'||!value.includes('T'))return 'Time unavailable';const [date,time]=value.split('T');return weatherDateLabel(date)+' · '+time.slice(0,5)}
function weatherContent(){
 const settings=list('weatherSettings').at(-1),snapshot=weatherFarm===selectedFarm?weatherSnapshot:null,forecast=snapshot?.forecast,cur=forecast?.current,daily=forecast?.daily;
 const condition=weatherCondition(cur?.weather_code),night=cur?.is_day===0,location=snapshot?.locationName||settings?.locationName||'Your farm location',tz=forecast?.timezone||'UTC',days=(daily?.time||[]).slice(0,7);
 const update=snapshot?weatherFetchedLabel(snapshot.fetchedAt,tz):'Forecast not loaded',interval=Number.isFinite(cur?.interval)?`${num(cur.interval/60)}-minute model interval`:'Model current interval';
 const high=daily?.temperature_2m_max?.[0],low=daily?.temperature_2m_min?.[0],firstDay=daily?.time?.[0]?weatherDateLabel(daily.time[0],{day:"numeric",month:"short"}):"Forecast day";
 const hero=cur?`<div class="weather-current"><div class="weather-current-copy"><span class="weather-kicker">${snapshot.stale?'CACHED FORECAST · CHECK THE DATE':'LATEST LOADED MODEL CONDITIONS'}</span><h2>${esc(location)}</h2><div class="weather-temperature">${Number.isFinite(cur.temperature_2m)?num(cur.temperature_2m):'—'}<span>°C</span></div><p class="weather-condition">${esc(condition.label)}</p><p class="weather-model-time">Model time: ${esc(weatherModelLabel(cur.time))} · ${esc(forecast.timezone_abbreviation||tz)}</p><div class="weather-high-low"><span>${esc(firstDay)} high <strong>${weatherNumber(high,'°C')}</strong></span><span>Low <strong>${weatherNumber(low,'°C')}</strong></span></div></div><div class="weather-scene">${weatherGraphic(condition.kind,night)}<svg class="weather-pond-art" viewBox="0 0 360 90" aria-hidden="true" focusable="false"><path class="wx-shore" d="M0 48Q65 5 125 37T250 31T360 42V90H0Z"/><path class="wx-pond" d="M0 65Q80 35 160 61T360 53V90H0Z"/><path class="wx-pond-line" d="M28 74h60m57 5h83m38-10h55"/><path class="wx-reeds" d="M25 62V40m0 11-8-8m8 13 9-10M325 58V35m0 12-7-9"/></svg></div></div>`:`<div class="weather-empty-state">${weatherGraphic('unknown')}<div><span class="weather-kicker">A CLEARER VIEW OF THE WEEK AHEAD</span><h2>${esc(location)}</h2><p>${weatherBusy?'Fetching the latest model forecast…':settings?'Load the forecast to see actual condition icons, temperatures and rain outlook.':'Set the farm coordinates and provider to get a location-based forecast.'}</p></div></div>`;
 return `<div class="weather-view"><section class="weather-hero weather-mood-${cur?condition.kind:'empty'} ${night?'weather-night':''}"><div class="weather-topline"><span class="weather-provider-tag">${snapshot?.stale?'Stale cached data':cur?'Open-Meteo forecast':'Farm weather'}</span><button id="fetch-weather" ${weatherBusy?'disabled':''}>${weatherBusy?'Updating forecast…':cur?'Refresh forecast':'Load forecast'}</button></div>${hero}<div class="weather-updated"><span>${esc(update)}</span><a href="#weatherSettings">Location & provider settings →</a></div></section>${snapshot?.stale||snapshot?.warning?`<div class="weather-notice" role="status"><strong>Showing a saved forecast</strong><span>${esc(snapshot.warning||'The provider marked this forecast as stale. Check its date before planning.')}</span></div>`:''}${cur?`<div class="weather-vitals"><article><span class="weather-vital-icon">${uiIcon('water')}</span><div><small>Humidity</small><strong>${weatherNumber(cur.relative_humidity_2m,'%')}</strong><span>Model relative humidity</span></div></article><article><span class="weather-vital-icon">${weatherGraphic('rain')}</span><div><small>Precipitation</small><strong>${weatherNumber(cur.precipitation,'mm')}</strong><span>${esc(interval)}</span></div></article><article><span class="weather-vital-icon"><svg class="ui-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M3 7h12a3 3 0 1 0-3-3M3 12h16a3 3 0 1 1-3 3M3 17h5a3 3 0 1 1-3 3"/></svg></span><div><small>Wind speed</small><strong>${weatherNumber(cur.wind_speed_10m,'km/h')}</strong><span>Model wind at 10 metres</span></div></article><article><span class="weather-vital-icon">${uiIcon('chart')}</span><div><small>Surface pressure</small><strong>${weatherNumber(cur.surface_pressure,'hPa')}</strong><span>Model surface pressure</span></div></article></div><section class="panel"><div class="section-head"><div><h2>The next seven days</h2><p class="subtitle">Air temperature, conditions and rain outlook for ${esc(location)}.</p></div><span class="weather-timezone">${esc(tz)}</span></div><div class="weather-week" tabindex="0" role="region" aria-label="Seven-day forecast; scroll horizontally for more days">${days.map((date,i)=>{const day=weatherCondition(daily.weather_code?.[i]);return `<article class="weather-day"><span class="weather-day-name">${esc(weatherDateLabel(date,{weekday:'short'}))}</span><small>${esc(weatherDateLabel(date,{day:'numeric',month:'short'}))}</small>${weatherGraphic(day.kind)}<strong class="weather-day-condition">${esc(day.label)}</strong><div class="weather-day-temps"><strong>${weatherNumber(daily.temperature_2m_max?.[i],'°')}</strong><span>${weatherNumber(daily.temperature_2m_min?.[i],'°')}</span></div><dl><div><dt>Rain chance</dt><dd>${weatherNumber(daily.precipitation_probability_max?.[i],'%')}</dd></div><div><dt>Rain total</dt><dd>${weatherNumber(daily.precipitation_sum?.[i],'mm')}</dd></div><div><dt>Max wind</dt><dd>${weatherNumber(daily.wind_speed_10m_max?.[i],'km/h')}</dd></div></dl></article>`}).join('')}</div>${days.length?'':'<p class="subtitle">Daily forecast is not available in this response.</p>'}</section><div class="weather-details-grid"><section class="panel"><div class="section-head"><h2>Daily temperature range</h2><div class="weather-chart-legend"><span>High · upper dot</span><span>Low · lower dot</span></div></div>${weatherTemperatureChart(daily)}</section><section class="panel weather-farm-context"><span class="eyebrow">AIR ABOVE. WATER BELOW.</span><h2>Keep an eye on the pond, too.</h2><p>Weather helps plan the day. Use your pond sensors and tests for water temperature, oxygen and turbidity.</p><a class="text-button" href="#monitoring">Open water & IoT monitor →</a><a class="text-button" href="#waterActions">Water care & cleaning →</a></section></div>`:''}<p class="weather-attribution">Forecast by <a href="https://open-meteo.com/" target="_blank" rel="noopener noreferrer">Open-Meteo</a> · model estimates, not on-site observations or official severe-weather alerts. City coordinates are approximate; use the farm’s exact coordinates when available.</p><details class="weather-station-log panel"><summary><span>On-site weather observations</span><span>${list('weatherReadings').length} records</span></summary><p class="subtitle">Station or manual records stay separate from forecast model data.</p><a class="text-button" href="#weatherReadings">Open weather log →</a>${rowsTable('weatherReadings',list('weatherReadings').slice(-20).reverse(),definitions.weatherReadings.columns,false)}</details></div>`;
}

function weatherNumber(value,unit=''){return Number.isFinite(value)?esc(num(value)+' '+unit):'Not available'}
function bindMonitoring(){
 document.querySelector('#monitor-auto')?.addEventListener('click',()=>{monitorAuto=!monitorAuto;render()});
 document.querySelector('#monitor-pond')?.addEventListener('change',e=>{monitoringPond=e.target.value;render()});
 document.querySelector('#monitor-metric')?.addEventListener('change',e=>{monitorMetric=e.target.value;render()});
 document.querySelector('#fetch-weather')?.addEventListener('click',async()=>{if(weatherBusy)return;const farm=selectedFarm;weatherBusy=true;render();try{const result=await api('/api/weather','GET',undefined,farm);if(selectedFarm===farm){weatherSnapshot=result;weatherFarm=farm}}catch(error){toast(error.message)}finally{weatherBusy=false;if(user&&current()==='weather')render()}});
}

async function refreshMonitoring(){
 if(document.fullscreenElement?.id==='fish-radar'||document.querySelector('#field-sheet')?.open||document.querySelector('#workspace-sidebar')?.classList.contains('nav-open')||!monitorAuto||monitorRefreshBusy||!user||requestPending||!['iot','monitoring','fishMonitoring','overview'].includes(current())||document.querySelector('#record-dialog').open)return;
 const farm=selectedFarm,actor=user.id;monitorRefreshBusy=true;
 try{const result=await api('/api/state','GET',undefined,farm);const outlook=hasPermission('production.read')?await api('/api/harvest-outlook','GET',undefined,farm):[];if(user?.id===actor&&selectedFarm===farm&&!requestPending&&!document.querySelector('#record-dialog').open){data=result;harvestRows=outlook;render()}}
 catch(error){if(error.status===401&&user?.id===actor&&selectedFarm===farm)authScreen(false,'Your session expired.');else if(user?.id===actor&&selectedFarm===farm)toast('Monitoring refresh failed; retained readings may be stale.')}
 finally{monitorRefreshBusy=false}
}
if(typeof setInterval==='function')setInterval(refreshMonitoring,60000);


let centreWeather = null, centreClock = null;

function iotTools(){
 const production=hasPermission("production.read");
 const stations=list("devices").filter(d=>d.protocol!=="Manual");
 const pondOptions=production?list("ponds").map(p=>`<option value="${esc(p.id)}">${esc(p.name)}</option>`).join(""):"";
 return `<section class="panel iot-tools">
   <div class="section-head"><h2>Connect a device</h2>
   <div class="actions"><a class="text-button" href="#devices">Device registry</a>
   ${canWrite("devices")?'<button type="button" class="primary" id="iot-register">+ Add device</button>':""}</div></div>
   <p class="subtitle">Choose a pond and register an HTTP gateway, MQTT adapter, camera or sonar. Use a separate token for each gateway.</p>
   ${hasPermission("devices.update")&&stations.length?`<div class="iot-access"><label>Registered gateway<select id="iot-station"><option value="">Choose a device</option>${stations.map(d=>`<option value="${esc(d.id)}">${esc(d.name)} · ${esc(referenceName("ponds",d.pondId))}</option>`).join("")}</select></label>
   <button type="button" class="secondary" id="iot-key" disabled>Issue / rotate token</button></div>`:""}
   <details><summary>Connection instructions</summary><p>Send measurements as JSON using POST to <code>${esc(location.origin)}/api/telemetry</code>. Set the Authorization header to Bearer followed by a space and the device token. Never share the token.</p>
   <p>For devices with different field names or units, <a href="#sensorMappings">map sensor fields</a>. Check the last gateway contact below after sending a reading. Registering a device alone does not connect hardware.</p></details>
 </section>${production?`<section class="panel iot-tools">
   <div class="section-head"><h2>Location & conditions</h2><a class="text-button" href="#weather">Farm forecast →</a></div>
   <div class="iot-conditions">
    <div><small id="iot-place"></small><strong id="iot-time"></strong><span id="iot-zone"></span></div>
    <div><small>Outdoor air · Open-Meteo</small><strong id="iot-air">—</strong><span id="iot-model"></span></div>
    <div><small>Water · latest sample</small><strong id="iot-temp">—</strong><span id="iot-sampled"></span>
    ${pondOptions?`<select aria-label="Pond for water temperature" id="iot-pond">${pondOptions}</select>`:""}</div>
   </div>
   <div class="iot-actions"><button id="iot-locate" type="button" class="secondary">Use my location</button>
   <button id="iot-farm" type="button" class="text-button">Use farm location</button>
   <a href="#weatherSettings">Weather settings</a></div>
   <p id="iot-message" role="status"></p><p class="chart-caption">Use my location checks your position once. With weather enabled, approximate coordinates go to Open-Meteo through the ERP. Your farm location stays unchanged.</p>
 </section>`:""}`;
}

function resetCentre(){
 clearInterval(centreClock);
 centreWeather=null;
}
function bindCentre(){
 clearInterval(centreClock);
 const q=id=>document.getElementById("iot-"+id);
 if(!q("message")&&!q("register")&&!q("station")){resetCentre();return;}
 if(q("register"))q("register").onclick=()=>openForm("devices");
 const station=q("station");
 if(station){
  station.onchange=()=>{q("key").disabled=!station.value;};
  q("key").onclick=()=>{
   if(station.value&&confirm("Issue a token for "+station.selectedOptions[0].textContent+"? Any previous token will stop working immediately."))provisionDevice(station.value);
  };
 }
 if(!q("message")){resetCentre();return;}
 const setting=list("weatherSettings").at(-1);
 const farm=selectedFarm, actor=user.id, key=JSON.stringify([farm,actor,setting?.id]);
 if(centreWeather?.key!==key)centreWeather={key,zone:"Asia/Kolkata",message:"",due:0};
 const ctx=centreWeather;
 const active=()=>ctx===centreWeather&&selectedFarm===farm&&user?.id===actor&&!!q("message");
 const enabled=setting&&setting.provider!=="Disabled";
 const pond=q("pond");
 function water(){
  const p=list("ponds").find(p=>String(p.id)===pond?.value);
  const sample=p?metricState(p,"temperature"):null;
  q("temp").textContent=sample?.r?weatherNumber(sample.value,"°C"):"—";
  q("sampled").textContent=sample?.r?[(data.demo||sample.r.demo)?"Demo":"",sample.stale?"Stale":"",readingTime(sample.r.measuredAt)||sample.r.date].filter(Boolean).join(" · "):"No sample recorded";
 }
 if(pond){
  if(ctx.pond&&[...pond.options].some(o=>o.value===ctx.pond))pond.value=ctx.pond;
  pond.onchange=()=>{ctx.pond=pond.value;water();};
 }
 water();
 function clock(){
  if(!active())return;
  const now=new Date(),zone=ctx.zone;
  q("time").textContent=now.toLocaleTimeString("en-IN",{timeZone:zone,hour:"2-digit",minute:"2-digit",second:"2-digit"});
  q("zone").textContent=now.toLocaleDateString("en-IN",{timeZone:zone,weekday:"short",day:"numeric",month:"short"})+" · "+zone;
 }
 function paint(){
  if(!active())return;
  const snapshot=ctx.snapshot, forecast=snapshot?.forecast, cur=forecast?.current;
  ctx.zone=forecast?.timezone||(ctx.point?Intl.DateTimeFormat().resolvedOptions().timeZone:"Asia/Kolkata");
  q("place").textContent=ctx.point?"Your location · "+ctx.point.latitude+"°, "+ctx.point.longitude+"°":setting?.locationName||"Farm time · India";
  q("air").textContent=cur?weatherNumber(cur.temperature_2m,"°C"):"—";
  q("model").textContent=cur?(snapshot.stale||ctx.failed?"Cached · ":"")+weatherCondition(cur.weather_code).label+" · "+weatherModelLabel(cur.time):"No forecast loaded";
  q("message").textContent=ctx.message;
  q("locate").disabled=!!ctx.busy;
  q("farm").disabled=!!ctx.busy;
  clock();
 }
 async function load(point,notice=""){
  if(!active())return;
  if(point!==ctx.point)ctx.snapshot=null;
  ctx.point=point;ctx.failed=false;
  if(!enabled){
   ctx.busy=false;ctx.message=notice+"Set up a provider in Weather settings to see outdoor temperature.";paint();return;
  }
  ctx.busy=true;ctx.message=notice+"Updating outdoor temperature…";paint();
  try{
   const result=await api("/api/weather",point?"POST":"GET",point||undefined,farm);
   if(!active())return;
   ctx.snapshot=result;
   ctx.message=notice+(result.stale?"Weather provider unavailable. Check the cached reading time.":"");
  }catch(error){ctx.failed=true;ctx.message=notice+error.message;}
  finally{ctx.busy=false;ctx.due=Date.now()+600000;paint();}
 }
 q("farm").onclick=()=>load(null);
 q("locate").onclick=()=>{
  if(!navigator.geolocation){ctx.message="Location is unavailable in this browser.";paint();return;}
  ctx.busy=true;ctx.message="Waiting for location permission…";paint();
  navigator.geolocation.getCurrentPosition(({coords})=>load({
    latitude:Number(coords.latitude.toFixed(2)),longitude:Number(coords.longitude.toFixed(2))
  }),err=>load(null,err.code===1?"Permission denied. Using farm location. ":"Could not locate you. Using farm location. "),{timeout:12000,maximumAge:0});
 };
 paint();
 if(!ctx.busy&&Date.now()>=ctx.due)load(ctx.point||null);
 centreClock=setInterval(clock,1000);
}

// The observation register stores sectors, not coordinates. Tracks are illustrative only.
let stopRadar=null;
function fishRadarPanel(){
 if(!waterPreview||current()!=="overview"||!data.demo||!hasPermission("production.read"))return "";
 return `<section id="fish-radar" class="panel fish-radar" aria-label="Fish radar">
   <div class="radar-head"><h2>Fish radar</h2>
    <span>${esc(waterPreview.pond.name)}</span>
    <button type="button" id="radar-compact" aria-controls="radar-record">Compact</button>
    <button type="button" id="radar-expand" hidden>Full screen</button>
   </div>
   <div class="radar-grid">
    <div class="radar-scope">
     <span class="radar-flag">Simulation</span>
     <div class="radar-lens"><canvas width="600" height="600" role="img" aria-label="Simulated schools of fish moving across a circular radar. Colours indicate relative swimming depth."></canvas></div>
     <div id="radar-info"></div>
     <div class="radar-key"><span>Surface</span><span>Middle</span><span>Deep</span></div>
    </div>
    <div class="radar-side">
     <div class="radar-actions"><button type="button" id="radar-toggle">Pause motion</button>
     <label><input type="checkbox" id="radar-trails" checked> Trails</label>
     <select id="radar-zoom" aria-label="Radar zoom"><option value="1">1×</option><option value="1.25">1.25×</option><option value="1.5">1.5×</option></select></div>
     <p class="radar-note">Depth counts and sectors describe simulated fish only. Hover or tap a fish to inspect it.</p>
     <div id="radar-record" aria-live="polite"></div>
     <a href="#fishObservations">View fish observations →</a>
    </div>
   </div>
 </section>`;
}

function radarRecord(pond){
 const last=list("fishObservations").filter(r=>r.pondId===pond.id)
   .sort((a,b)=>measurementTime(a)-measurementTime(b)).at(-1);
 const title=`<h3>${esc(pond.name)}</h3><p>${esc(pond.species||"")} · Latest observation${data.demo||last?.demo?" · DEMO":""}</p>`;
 if(!last)return title+"<p>No observations recorded for this pond.</p>";
 const rows=[
  ["Source",last.method],["Zone",last.zone],
  ["Fish in view",Number.isFinite(last.estimatedCount)?num(last.estimatedCount):null],
  ["Observed depth",Number.isFinite(last.depth)?num(last.depth)+" m":null],
  ...(Number.isFinite(last.confidence)?[["Observation confidence",num(last.confidence)+"%"]]:[]),
  ["Behaviour",last.behaviour],["Recorded",readingTime(last.measuredAt)||last.date]
 ];
 return title+"<dl>"+rows.map(([label,value])=>`<div><dt>${label}</dt><dd>${esc(value??"Unknown")}</dd></div>`).join("")+"</dl>";
}

// Coordinates use a unit disc. Each school follows an orbit with a small individual offset.
function radarPosition(index,t,phase){
 const band=index%3, angle=phase+band*2.1+t*[.19,-.14,.105][band];
 const radius=.32+.18*band+.1*Math.sin(.38*t+band);
 const offset=index*2.4+t*.31, spread=.035+.014*Math.floor(index/3);
 return [radius*Math.cos(angle)+spread*Math.cos(offset),radius*Math.sin(angle)+spread*Math.sin(offset)];
}
function drawFishRadar(g,state){
 const tau=2*Math.PI,t=state.time,beam=t*tau/5;
 const arc=(radius,start=0,end=tau)=>{g.beginPath();g.arc(0,0,radius,start,end);g.stroke();};
 g.clearRect(0,0,600,600);
 g.save();g.translate(300,300);
 const sea=g.createRadialGradient(0,0,0,0,0,264);
 sea.addColorStop(0,"#10434b");sea.addColorStop(1,"#06242e");
 g.fillStyle=sea;g.beginPath();g.arc(0,0,264,0,tau);g.fill();
 g.strokeStyle="#83d6d733";g.lineWidth=1.2;
 for(let i=1;i<=5;i++)arc(i*52.8);
 for(let i=0;i<120;i++){
  g.rotate(tau/120);g.beginPath();g.moveTo(i%15===0?0:264,0);g.lineTo(i%5===0?274:268,0);g.stroke();
 }
 g.font="600 16px sans-serif";g.fillStyle="#a5d2db";g.textAlign="center";g.textBaseline="middle";
 ["N","E","S","W"].forEach((label,i)=>g.fillText(label,286*Math.sin(i*tau/4),-286*Math.cos(i*tau/4)));
 g.save();g.rotate(beam);
 for(let i=0;i<48;i++){
  g.fillStyle="rgba(53,245,194,"+(.24*(1-i/48))+")";
  g.beginPath();g.moveTo(0,0);g.arc(0,0,264,-(i+1)*.019,-i*.019);g.fill();
 }
 g.shadowColor="#50ffce";g.shadowBlur=10;g.strokeStyle="#70ffda";g.lineWidth=2;g.beginPath();g.moveTo(0,0);g.lineTo(264,0);g.stroke();g.restore();
 for(let i=0;i<36;i++){
  const pos=time=>radarPosition(i,time,state.phase).map(v=>v*264);
  const [x,y]=pos(t),[px,py]=pos(t-.08);
  const colour=["#6bffd3","#66c5ff","#ffcb77"][i%3];
  g.save();g.fillStyle=g.strokeStyle=colour;
  if(state.trails){
   g.globalAlpha=.38;g.lineWidth=1.8;g.beginPath();g.moveTo(x,y);
   for(let j=1;j<=10;j++)g.lineTo(...pos(t-.15*j));
   g.stroke();g.globalAlpha=1;
  }
  g.translate(x,y);
  if((beam-Math.atan2(y,x)+tau)%tau<.42){g.lineWidth=1.5;arc(12);}
  g.rotate(Math.atan2(y-py,x-px));
  g.beginPath();g.ellipse(0,0,7,3.7,0,0,tau);g.fill();
  g.translate(-5,0);g.rotate(.38*Math.sin(t*8+i));
  g.beginPath();g.moveTo(0,0);g.lineTo(-6,-4);g.lineTo(-6,4);g.closePath();g.fill();g.restore();
 }
 g.restore();
}

function radarInspector(root,canvas,state){
 const compact=root.querySelector("#radar-compact"),zoom=root.querySelector("#radar-zoom");
 const info=root.querySelector("#radar-info");
 function layout(){
  root.classList.toggle("radar-small",!!state.compact);
  compact.textContent=state.compact?"Show details":"Compact";
  compact.setAttribute("aria-expanded",String(!state.compact));
  zoom.value=String(state.zoom||1);
  canvas.style.transform="scale("+zoom.value+")";
 }
 layout();
 compact.onclick=()=>{state.compact=!state.compact;layout();};
 zoom.onchange=()=>{state.zoom=Number(zoom.value);layout();};
 const sectors=["NE","SE","SW","NW"];
 let target=null;
 function inspect(){
  const counts=[0,0,0,0],depths=[0,0,0];
  let nearest=Infinity,band=-1,sector;
  for(let i=0;i<36;i++){
   const [x,y]=radarPosition(i,state.time,state.phase);
   const q=y<0?(x<0?3:0):(x<0?2:1);
   counts[q]++;depths[i%3]++;
   if(target){
    const d=Math.hypot(target[0]-x,target[1]-y);
    if(d<nearest){nearest=d;band=i%3;sector=q;}
   }
  }
  const peak=counts.indexOf(Math.max(...counts));
  const message=nearest<.15 ? ["Surface","Middle","Deep"][band]+" · "+sectors[sector]+" · "+counts[sector]+" in sector"
   : "Highest count · "+sectors[peak]+" · "+counts[peak]+" of 36";
  if(info.textContent!==message)info.textContent=message;
  return depths;
 }
 const depths=inspect();
 root.querySelectorAll(".radar-key span").forEach((el,i)=>el.append(" "+depths[i]));
 canvas.onpointermove=canvas.onpointerdown=e=>{
  const box=canvas.getBoundingClientRect();
  target=[(e.clientX-box.left-box.width/2)*600/box.width/264,(e.clientY-box.top-box.height/2)*600/box.height/264];
  inspect();
 };
 canvas.onpointerleave=()=>{target=null;inspect();};
 return inspect;
}

function bindFishRadar(){
 if(stopRadar)stopRadar();
 const slot=document.querySelector("#preview-radar");
 if(!slot)return;
 slot.innerHTML=fishRadarPanel();
 const root=slot.querySelector("#fish-radar");
 if(!root)return;
 const run=waterPreview;
 const get=id=>root.querySelector("#radar-"+id);
 const toggle=get("toggle"),trails=get("trails"),expand=get("expand");
 const canvas=root.querySelector("canvas"),g=canvas.getContext("2d");
 const reduced=window.matchMedia("(prefers-reduced-motion: reduce)");
 const state=run.radar??={running:!reduced.matches,trails:true,time:0,
  phase:list("ponds").findIndex(p=>p.id===run.pond.id)*1.7};
 get("record").innerHTML=radarRecord(run.pond);
 trails.checked=state.trails;
 const inspect=radarInspector(root,canvas,state);
 let inspected=0;
 let frame=0,last=0,visible=true;
 function tick(now){
  frame=0;
  if(!root.isConnected){dispose();return;}
  if(run.paused||!state.running||!visible||document.hidden)return;
  if(now-last>=16){
   state.time+=last?Math.min(.1,(now-last)/1000):0;
   last=now;drawFishRadar(g,state);
   if(now-inspected>250){inspect();inspected=now;}
  }
  frame=requestAnimationFrame(tick);
 }
 function update(){
  cancelAnimationFrame(frame);last=0;
  toggle.disabled=run.paused;
  toggle.textContent=run.paused?"Simulation paused":state.running?"Pause motion":"Resume motion";
  drawFishRadar(g,state);
  if(!run.paused&&visible&&state.running&&!document.hidden)frame=requestAnimationFrame(tick);
 }
 trails.onchange=()=>{state.trails=trails.checked;update();};
 toggle.onclick=()=>{state.running=!state.running;update();};
 const observer=typeof IntersectionObserver==="function"?new IntersectionObserver(([entry])=>{visible=entry.isIntersecting;update();}):null;
 observer?.observe(root);
 function resize(){expand.textContent=document.fullscreenElement===root?"Exit full screen":"Full screen";}
 expand.hidden=!document.fullscreenEnabled||!root.requestFullscreen;
 expand.onclick=async()=>{
  try{if(document.fullscreenElement===root)await document.exitFullscreen();else await root.requestFullscreen();}
  catch{toast("Full screen is unavailable in this browser.");}
 };
 function motion(){if(reduced.matches){state.running=false;update();}}
 function dispose(){
  cancelAnimationFrame(frame);observer?.disconnect();
  document.removeEventListener("visibilitychange",update);
  document.removeEventListener("fullscreenchange",resize);
  reduced.removeEventListener("change",motion);
  run.updateRadar=null;
  stopRadar=null;
 }
 stopRadar=dispose;
 document.addEventListener("visibilitychange",update);
 document.addEventListener("fullscreenchange",resize);
 reduced.addEventListener("change",motion);
 run.updateRadar=update;
 update();
}

function iotContent(){
 const rows=data.iot?.devices||[],connected=rows.filter(r=>r.connection==='Gateway active').length,simulation=rows.filter(r=>r.connection==='Simulation active').length,offline=rows.filter(r=>r.connection==='Offline').length;
 const alerts=hasPermission('production.read')?waterAlerts():[];
 const gateways = list("devices").filter(d => ["HTTP gateway","MQTT adapter"].includes(d.protocol));
 const canSimulate = data.demo && hasPermission("devices.create") && hasPermission("production.create");
 const demo = !canSimulate ? "" : `<section class="panel report-space">
   <div class="section-head"><div><h2>Try a sensor scenario</h2>
   <p class="subtitle">Generates one labelled sample in this demo farm. No real equipment is controlled.</p></div></div>
   ${gateways.length ? `<div class="actions">
     <label>Water gateway <select id="iot-demo-device">${gateways.map(d =>
       `<option value="${esc(d.id)}">${esc(d.name)} · ${esc(referenceName("ponds",d.pondId))}</option>`
     ).join("")}</select></label>
     <label>Scenario <select id="iot-demo-scenario"><option value="normal">Normal example</option><option value="low-oxygen">Low oxygen example</option><option value="turbid">High turbidity example</option></select></label>
     <button id="iot-demo-sample" class="primary">Generate demo sample</button>
   </div><div role="status" id="iot-result"></div>` :
   '<p>Register an HTTP gateway or MQTT adapter to simulate water readings.</p><a href="#devices">Open devices</a>'}
   </section>`;
 return `${iotTools()}${demo}<section class="stats">${metric('Gateways registered',num(list('devices').length),'Farm-scoped device identities','⚙')}${metric('Gateway contact',num(connected),'Actual gateway messages within timeout','↗')}${metric('Simulation active',num(simulation),'Explicitly labelled generated messages','◈')}${metric('Offline gateways',num(offline),'No contact within configured timeout','◈')}</section><section class="panel"><div class="section-head"><div><h2>Your connected farm</h2><p class="subtitle">Contact health and measurement freshness are checked separately. This screen refreshes every minute.</p></div><div class="actions"><a class="text-button" href="#devices">Device registry →</a><a class="text-button" href="#sensorMappings">Map vendor fields →</a><a class="text-button" href="#deviceProfiles">Contact settings →</a></div></div>${table(['Device','Pond','Connection','Last gateway contact','Last measurement time','Offline after','Mapped metrics'],list('devices').map(d=>{const r=rows.find(x=>x.id===d.id);return [esc(d.name),esc(referenceName('ponds',d.pondId)),badge(r?.connection||'No contact',r?.connection==='Offline'?'warn':'neutral'),esc(readingTime(r?.lastSeen)||'No gateway message'),esc(readingTime(r?.lastMeasurementAt)||'No measurement recorded'),num(r?.offlineSeconds||300)+' s',num(r?.mappingCount||0)]}))}<p class="chart-caption">Camera and sonar gateways submit derived observations; their estimates do not change the stock ledger. Raw video analysis, proprietary drivers and physical actuator control need their specific integrations.</p></section><section class="panel report-space"><div class="section-head"><h2>Water conditions needing attention</h2><a class="text-button" href="#monitoring">Open water dashboard →</a></div>${table(['Pond','Parameter','Status','Latest value','Measured at'],alerts.map(a=>[esc(a.pond.name),esc(a.label),badge(a.status,'warn'),Number.isFinite(a.value)?num(a.value)+' '+esc(a.unit):'Not measured',esc(readingTime(a.r?.measuredAt)||a.r?.date||'No sample')]))}<p class="chart-caption">Alerts use your configured limits. Missing and stale readings are not interpreted as safe water. Record inspections and follow-up in Water responses.</p></section><section class="panel report-space"><h2>Connect any compatible gateway</h2><p>Send canonical JSON to <code>POST /api/telemetry</code>, or place vendor fields inside <code>values</code> and configure mappings above. Gateways can separately contact <code>POST /api/iot/heartbeat</code>. Both endpoints require that device’s bearer token.</p><p class="subtitle">The included MQTT bridge forwards JSON from your broker to the Rust API with a durable retry queue. See UNIVERSAL-IOT.md in the project for setup, units, payloads and the simulator. Use the server address shown above.</p></section>`;
}

let simulatorSelection = null;
function bindIot() {
  if(current()==="iot")bindCentre();else if(centreWeather)resetCentre();
  const button = document.querySelector("#iot-demo-sample");
  const gateway = document.querySelector("#iot-demo-device");
  const scenario = document.querySelector("#iot-demo-scenario");
  if (!button || !gateway || !scenario || !gateway.options?.length) return;
  const farm = selectedFarm, actor = user;
  if (simulatorSelection?.farm === farm && simulatorSelection.actor === actor &&
      [...gateway.options].some(o => o.value === simulatorSelection.deviceId)) {
    gateway.value = simulatorSelection.deviceId;
    scenario.value = simulatorSelection.scenario;
    const reading = list("readings").find(r => r.id === simulatorSelection.readingId && r.demo);
    if (reading) {
      const result = document.querySelector("#iot-result");
      result.className = "form-note";
      result.textContent = `Simulated · ${referenceName("ponds",reading.pondId)} · ${readingTime(reading.measuredAt)} · Oxygen ${num(reading.oxygen)} mg/L · Turbidity ${num(reading.turbidity)} NTU`;
    }
  }
  const remember = () => {
    simulatorSelection = {actor, farm, deviceId:gateway.value, scenario:scenario.value};
    const result = document.querySelector("#iot-result");
    result.textContent = "";
    result.className = "";
  };
  gateway.onchange = scenario.onchange = remember;
  button.onclick = async () => {
    if (requestPending || user !== actor || selectedFarm !== farm) return;
    remember();
    const selection = simulatorSelection;
    requestPending = button.disabled = gateway.disabled = scenario.disabled = true;
    try {
      const response = await api("/api/iot/simulate","POST",{
        deviceId:selection.deviceId, scenario:selection.scenario
      },farm);
      selection.readingId = response.readingId;
      const state = await api("/api/state","GET",undefined,farm);
      if (user !== actor || selectedFarm !== farm) return;
      data = state;
      const reading = list("readings").find(r => r.id === response.readingId);
      if (reading) monitoringPond = reading.pondId;
      render();
      toast("Simulated sample recorded. No physical equipment was operated.");
    } catch(error) {
      if (user === actor && selectedFarm === farm)
        toast(selection.readingId ? "Sample saved. Refresh to load the new reading." : error.message);
    } finally {
      requestPending = button.disabled = gateway.disabled = scenario.disabled = false;
    }
  };
}

// A preview is scoped to one signed-in user, farm and gateway. Only the
// one-shot simulator on the IoT page writes to the farm's measurement history.
let waterPreview = null;
const previewKey="f360.preview.v1";
function rememberPreview(run) {
  // Only keep the playback cursor. The API rechecks permissions and supplies fresh frames.
  try {
    if(!run)sessionStorage.removeItem(previewKey);
    else sessionStorage.setItem(previewKey,JSON.stringify({
      actor:run.actor.id,farm:run.farm,deviceId:run.deviceId,
      paused:run.paused,startedAt:run.startedAt,pausedAt:run.pausedAt
    }));
  } catch {} // Storage may be blocked. In-page playback still works.
}
function detachPreviewRadar() {
  if(stopRadar)stopRadar();
  const slot=document.querySelector("#preview-radar");
  if(slot)slot.replaceChildren();
}
function stopWaterPreview() {
  rememberPreview(null);
  detachPreviewRadar();
  if (waterPreview?.timer) clearInterval(waterPreview.timer);
  waterPreview = null;
}
function waterPreviewPanel() {
  if (!data.demo || !["production.create","devices.read","devices.create"].every(hasPermission)) return "";
  const devices = list("devices").filter(d => ["HTTP gateway","MQTT adapter"].includes(d.protocol));
  if (!devices.length) return "";
  return `<section class="card water-preview" id="water-preview" aria-label="IoT simulation">
    <div class="preview-controls">
      <h2>${smartIcon("signal")} IoT simulation</h2>
      <select aria-label="Simulation gateway" id="preview-device">${devices.map(d =>
        `<option value="${esc(d.id)}">${esc(referenceName("ponds",d.pondId))} · ${esc(d.name)}</option>`).join("")}</select>
      <button id="preview-play" class="primary">Start simulation</button>
      <button id="preview-stop" hidden>Stop</button>
    </div>
    <div id="preview-body" hidden>
      <div id="preview-radar"></div>
      <div class="preview-status"><span id="preview-clock"></span><span>Simulated readings only · No records saved</span></div>
      <div id="preview-metrics"></div>
      <div class="preview-events"><strong id="preview-count"></strong><ol id="preview-log" aria-live="polite" aria-label="Simulation events"></ol></div>
    </div>
  </section>`;
}
function previewHistory(run,index){
 const [key,label,unit]=waterMetrics[index];
 const profile=pondProfile(run.pond),min=profile[key+"Min"],max=profile[key+"Max"];
 const samples=run.history.map((frame,i)=>{
  const value=frame[key],tick=run.tick-run.history.length+1+i;
  const time=new Date(run.startedAt+tick*2000).toLocaleTimeString("en-GB",{timeZone:"Asia/Kolkata"});
  const status=waterBreach(value,min,max);
  return {time,value,status};
 });
 const values=samples.map(s=>s.value);
 const bounds=[min,max].filter(Number.isFinite);
 const low=Math.min(...values,...bounds),high=Math.max(...values,...bounds);
 const y=v=>high===low?42:76-(v-low)/(high-low)*68;
 const guides=bounds.map(v=>'<path d="M6 '+y(v)+' H314" stroke="currentColor" opacity=".55" stroke-dasharray="4 4"/>').join("");
 const points=values.map((v,i)=>[6+308*i/Math.max(1,values.length-1),y(v)]);
 const sheet=fieldSheet(label+" · "+run.pond.name,
  '<div class="preview-history"><p>Simulation snapshot · '+samples.length+' readings · IST</p>'+
  '<output></output><svg viewBox="0 0 320 84" aria-hidden="true">'+guides+'<polyline fill="none" stroke="currentColor" stroke-width="2" points="'+points.join(" ")+'"/>'+
  points.map(([x,y],i)=>'<circle cx="'+x+'" cy="'+y+'" r="3" fill="'+(samples[i].status?'var(--danger)':'currentColor')+'"/>').join("")+'</svg>'+
  '<input aria-label="Inspect reading" type="range" min="0" max="'+(samples.length-1)+'" value="'+(samples.length-1)+'">'+
  '<p>'+(bounds.length?'Dashed limits · ':'')+esc([Number.isFinite(min)?"Min "+num(min):"",Number.isFinite(max)?"Max "+num(max):""].filter(Boolean).join(" · ")||"No limits set")+
  ' · '+samples.filter(s=>s.status).length+' out of range</p>'+
  '<table><thead><tr><th>Time</th><th>'+esc(unit)+'</th><th>Status</th></tr></thead><tbody>'+
  samples.map(s=>'<tr><td>'+s.time+'</td><td>'+num(s.value)+'</td><td>'+esc(s.status||(Number.isFinite(min)||Number.isFinite(max)?"Within limits":"No limits"))+'</td></tr>').reverse().join("")+
  '</tbody></table></div>');
 const range=sheet.querySelector("input"),chart=sheet.querySelector("svg");
 const dots=chart.querySelectorAll("circle"),rows=sheet.querySelectorAll("tbody tr");
 function show(i){
  range.value=i;
  const sample=samples[i];
  sheet.querySelector("output").textContent=sample.time+" · "+num(sample.value)+" "+unit+(sample.status?" · "+sample.status:"");
  dots.forEach((dot,n)=>dot.setAttribute("r",i===n?5:3));
  rows.forEach((row,n)=>row.classList.toggle("selected",n===rows.length-1-i));
 }
 range.oninput=()=>show(Number(range.value));
 chart.onpointermove=chart.onpointerdown=e=>{
  const box=chart.getBoundingClientRect();
  show(Math.round(Math.min(1,Math.max(0,((e.clientX-box.left)*320/box.width-6)/308))*(samples.length-1)));
 };
 show(samples.length-1);
}

function drawWaterPreview(run) {
  const root = document.querySelector("#water-preview");
  if (run.actor.id!==user?.id || run.farm!==selectedFarm) {
    stopWaterPreview();
    return;
  }
  if (!root || current()!=="overview") return;
  const profile = pondProfile(run.pond);
  const row = run.frames[run.index];
  const timestamp = new Date().toLocaleTimeString("en-GB",{timeZone:"Asia/Kolkata"});
  let count = 0;
  const metrics = waterMetrics.slice(0,4).map(([key,label,unit]) => {
    const min = profile[key+"Min"], max = profile[key+"Max"];
    const value = row[key], problem = waterBreach(value,min,max);
    const limit = [Number.isFinite(min) ? "Min "+num(min) : "",Number.isFinite(max) ? "Max "+num(max) : ""].filter(Boolean).join(" · ");
    if (problem) count++;
    if (problem !== (run.previous[key] || null)) {
      const message = problem ? label+" · "+problem.toLowerCase() : label+" · Alert cleared";
      run.events.unshift({time:timestamp,problem,message:message+" · "+num(value)+" "+unit});
      run.events.length = Math.min(3,run.events.length);
      run.previous[key] = problem;
    }
    const values = run.frames.map(f=>f[key]);
    const low = Math.min(...values), high = Math.max(...values);
    const coords = run.history.map((r,i) => [198-(run.history.length-1-i)*14,36-31*(r[key]-low)/(high-low||1)]);
    const [x,y] = coords.at(-1);
    const level=v=>Math.round(100*(v-low)/(high-low||1));
    const previous=run.history.at(-2)?.[key]??value;
    const change=Number((value-previous).toFixed(2));
    const trend=run.history.length<2?"First sample":change===0?"→ Stable":(change>0?"↑ +":"↓ ")+num(change)+" "+unit;
    return {problem,label,html:`<span>${esc(label)}</span>
      <div class="reading-line"><b>${num(value)}</b> ${esc(unit)}
        <span class="field-dial" aria-hidden="true"><svg viewBox="0 0 48 30">
          <path d="M4 25a20 20 0 0 1 40 0" stroke="currentColor" opacity=".16" stroke-width="5" fill="none"/>
          <path d="M4 25a20 20 0 0 1 40 0" stroke="currentColor" stroke-width="5" fill="none" pathLength="100" stroke-dasharray="${level(value)} 100" style="--previous:${level(previous)} 100"/>
        </svg></span>
      </div>
      <svg viewBox="0 0 204 42" aria-hidden="true" preserveAspectRatio="none"><polyline points="${coords.join(" ")}" fill="none" stroke="currentColor" stroke-width="2.5"/><circle cx="${x}" cy="${y}" r="4" fill="currentColor"/></svg>
      <strong>${problem || (limit?"Within limits":"No limits set")}</strong><small>${esc(limit)}</small>
      <small class="preview-change" title="Change since previous sample">${esc(trend)}</small>`};
  });
  const grid=root.querySelector("#preview-metrics");
  // Keep the focus target stable across two-second reading updates.
  metrics.forEach(({problem,label,html},index)=>{
    let card=grid.children[index];
    if(!card){
      card=document.createElement("article");
      card.innerHTML='<div class="preview-values"></div><button type="button" aria-haspopup="dialog">History ↗</button>';
      grid.append(card);
    }
    card.classList.toggle("breach",!!problem);
    card.firstElementChild.innerHTML=html;
    const button=card.lastElementChild;
    button.setAttribute("aria-label",label+" history");
    button.onclick=()=>previewHistory(run,index);
  });
  root.querySelector("#preview-clock").textContent = (run.paused?"Paused":"Running · Every 2s")+" · "+run.time+" IST";
  root.querySelector("#preview-count").textContent = count+" active "+(count===1?"alert":"alerts");
  root.querySelector("#preview-count").classList.toggle("breach",count>0);
  const log = root.querySelector("#preview-log");
  const html = run.events.map(e=>`<li class="${e.problem?"breach":""}"><time>${e.time}</time>${esc(e.message)}</li>`).join("");
  if (log.innerHTML !== html) log.innerHTML = html;
}
function stepWaterPreview(run,force=false) {
  if (run!==waterPreview || (!force && (run.paused || document.hidden || current()!=="overview"))) return;
  const elapsed=Math.max(0,(run.pausedAt??Date.now())-run.startedAt);
  const tick=Math.floor(elapsed/2000);
  if(!force && tick===run.tick)return;
  run.tick=tick;
  run.index=tick%run.frames.length;
  // Rebuild a bounded history even after a long background-tab suspension.
  const count=Math.min(tick+1,15);
  run.history=Array.from({length:count},(_,i)=>run.frames[(tick-count+1+i)%run.frames.length]);
  run.time = new Date(run.startedAt+tick*2000).toLocaleTimeString("en-GB",{timeZone:"Asia/Kolkata"});
  if (!run.events.length) run.events.push({time:run.time,message:"Monitoring started · "+run.pond.name});
  drawWaterPreview(run);
}
document.addEventListener("visibilitychange",()=>{
  if(!document.hidden && waterPreview)stepWaterPreview(waterPreview);
});
function bindWaterPreview() {
  const root = document.querySelector("#water-preview");
  if(current()!=="overview"){
    detachPreviewRadar();
    if(waterPreview && (waterPreview.actor.id!==user?.id || waterPreview.farm!==selectedFarm ||
       !data?.demo || !["production.create","devices.read","devices.create"].every(hasPermission)))stopWaterPreview();
    return;
  }
  if (!root || current()!=="overview" || !data?.demo || !root.querySelector("#preview-device")?.options?.length) {
    stopWaterPreview();
    return;
  }
  const select = root.querySelector("#preview-device"), play = root.querySelector("#preview-play");
  const stop = root.querySelector("#preview-stop"), body = root.querySelector("#preview-body");
  const run = waterPreview;
  if (run && (run.farm!==selectedFarm || run.actor.id!==user?.id || ![...select.options].some(o=>o.value===run.deviceId))) stopWaterPreview();
  if (waterPreview) select.value = waterPreview.deviceId;
  function controls() {
    const active = !!waterPreview;
    stop.hidden = body.hidden = !active;
    play.textContent = !active ? "Start simulation" : waterPreview.paused ? "Resume" : "Pause";
  }
  async function start(saved=null) {
    if(!saved)stopWaterPreview();
    controls();
    const actor = user, farm = selectedFarm, deviceId = select.value;
    select.disabled = play.disabled = true;
    try {
      const result = await api("/api/iot/simulate","POST",{deviceId,scenario:"preview"},farm);
      if (!root.isConnected || actor!==user || farm!==selectedFarm) return;
      const pond = list("ponds").find(p => p.id===result.pondId);
      if (!pond || !result.simulated || !result.frames?.length) throw Error("No simulated readings available.");
      const next = {actor,farm,deviceId,pond,frames:result.frames,paused:!!saved?.paused,
        startedAt:saved?.startedAt??Date.now(),pausedAt:saved?.pausedAt??null,events:[],previous:{}};
      waterPreview = next;
      rememberPreview(next);
      controls();
      bindFishRadar();
      stepWaterPreview(next,true);
      next.timer = setInterval(()=>stepWaterPreview(next),2000);
    } catch(error) { if(root.isConnected) toast(error.message); }
    finally { select.disabled = play.disabled = false; }
  }
  select.onchange = () => { if (waterPreview) return start(); };
  play.onclick = () => {
    if (!waterPreview) return start();
    const now=Date.now();
    if(waterPreview.paused){
      waterPreview.startedAt+=now-waterPreview.pausedAt;
      waterPreview.pausedAt=null;
    }else waterPreview.pausedAt=now;
    waterPreview.paused = !waterPreview.paused;
    rememberPreview(waterPreview);
    waterPreview.updateRadar?.();
    controls();
    stepWaterPreview(waterPreview,true);
  };
  stop.onclick = () => { stopWaterPreview(); controls(); play.focus(); };
  if (waterPreview) { controls(); bindFishRadar(); stepWaterPreview(waterPreview,true);return; }
  let saved;
  try{saved=JSON.parse(sessionStorage.getItem(previewKey));}catch{}
  if(saved && saved.actor===user.id && saved.farm===selectedFarm &&
     Number.isSafeInteger(saved.startedAt) && saved.startedAt>0 && saved.startedAt<=Date.now() &&
     (saved.paused ? Number.isSafeInteger(saved.pausedAt) && saved.pausedAt>=saved.startedAt && saved.pausedAt<=Date.now() : saved.pausedAt===null) &&
     [...select.options].some(o=>o.value===saved.deviceId)){
    select.value=saved.deviceId;
    return start(saved);
  }
}
