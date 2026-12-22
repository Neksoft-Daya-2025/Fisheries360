
"use strict";
for(const [key,title,description] of [
  ["incidents","Alert centre","Review water limits, hand off a check and document the outcome."],
  ["insights","Production insights","Compare growth, catch and sales by culture unit, species or batch."]
]){
  definitions[key]={title,description,control:true,group:"Daily work",icon:"▦"};
  permissionResource[key]="production";
}
function incidentCentre(){
  const cases=new Map();
  for(const a of waterAlerts()){
    cases.set(a.pond.id+":"+a.key,{pond:a.pond,key:a.key,a,history:[]});
  }
  for(const r of list("alertEvents")){
    const key=r.pondId+":"+r.metric;
    if(!cases.has(key))cases.set(key,{pond:list("ponds").find(p=>p.id===r.pondId),key:r.metric,history:[]});
    cases.get(key).history.push(r);
  }
  const cards=[...cases.values()].map(({pond,key,a,history})=>{
    const last=history.at(-1),active=last&&last.status!=="Resolved";
    const due=active&&new Date(Date.parse(last.createdAt)+last.responseMinutes*60000);
    const late=due&&due<Date.now();
    const label=waterMetrics.find(m=>m[0]===key)?.[1]||key;
    const state=active?last.status:a?"Needs review":"Resolved";
    const actions=active?["Escalated","Resolved"]:a?["Acknowledged"]:[];
    return {rank:late?0:active||a?1:2,html:`<article class="bi-card" data-pond="${esc(pond?.id)}" data-metric="${esc(key)}">
      <small class="${late||a?'bi-warn':''}">${state}${late?' · Overdue · Escalation due':''}</small>
      <h3>${esc(pond?.name)} · ${esc(label)}</h3>
      <p>${a?`${esc(a.problem||a.status)} ${a.r?`${num(a.value)} ${esc(a.unit)}`:""}${a.stale?" · Check freshness":""}`:"No current threshold or freshness alert"}</p>
      ${active?`<p>${esc(last.owner)} · Due ${esc(due.toLocaleString())}</p>`:""}
      ${history.length?`<details><summary>Activity (${history.length})</summary>${history.slice().reverse().map(h=>`<p><b>${esc(h.status)} · ${esc(h.owner)}</b><br>${esc(h.note)}<br><small>${esc(h.createdBy)} · ${esc(new Date(h.createdAt).toLocaleString())}</small></p>`).join("")}</details>`:""}
      ${hasPermission("production.create")?`<div class="bi-tools">${actions.map(status=>`<button data-event="${status}">${({Acknowledged:"Acknowledge",Escalated:"Escalate",Resolved:"Resolve"})[status]}</button>`).join("")}</div>`:""}
    </article>`};
  });
  return `<section class="panel bi"><h2>${cards.filter(x=>x.rank<2).length} checks to review</h2><p>Overdue checks rise to the top. Resolving a task leaves any continuing water warning visible.</p><div class="bi-grid">${cards.sort((a,b)=>a.rank-b.rank).map(x=>x.html).join("")||"No alerts for this farm."}</div></section>`;
}
function incidentForm(btn){
  const {pond,metric}=btn.closest("article").dataset,status=btn.dataset.event;
  const last=list("alertEvents").filter(r=>r.pondId===pond&&r.metric===metric).at(-1);
  const farm=selectedFarm,actor=user.id,request=crypto.randomUUID();
  const dlg=fieldSheet(btn.textContent+" · "+referenceName("ponds",pond),`<form class="bi-form">
    <label>Responsible person or team<input required name="owner" maxlength="100" value="${esc(status==="Escalated"?"":last?.owner||user.name)}"></label>
    ${status==="Resolved"?"":'<label>Respond within (minutes)<input required type="number" name="responseMinutes" min="1" max="10080" value="30"></label>'}
    <label>${status==="Resolved"?"What was verified?":"Next action"}<textarea required name="note" maxlength="240"></textarea></label>
    <p role="alert"></p><button>Save update</button></form>`);
  const form=dlg.querySelector("form");
  form.onsubmit=async e=>{
    e.preventDefault();
    const body=Object.fromEntries(new FormData(form));
    form.querySelector("button").disabled=true;
    try{
      await api("/api/records/alertEvents","POST",{...body,date:today(),pondId:pond,metric,status,
        previousId:last?.id||null,responseMinutes:Number(body.responseMinutes||30)},farm,request,actor);
      dlg.close();await refresh({silent:true});
    }catch(error){form.querySelector("button").disabled=false;form.querySelector("p").textContent=error.message}
  };
}
function fleetPanel(){
  const devices=data.iot?.devices||[];
  if(!devices.length)return "";
  return `<section class="panel bi"><h2>Gateway diagnostics</h2><p>Detected channels come from accepted water readings. Send batteryPercent (0–100) and signalDbm (−150 to 0) on authenticated heartbeats to report device health.</p><div class="bi-grid">${devices.map(d=>{
    const history=d.history||[],beat=history.find(h=>h.heartbeat);
    const readings=list("readings").filter(r=>r.deviceId===d.id);
    const channels=waterMetrics.filter(([key])=>readings.some(r=>Number.isFinite(r[key]))).map(m=>m[1]);
    const checks=new Map();
    for(const c of list("calibrations").filter(c=>c.deviceId===d.id).sort((a,b)=>a.date.localeCompare(b.date)))checks.set(c.metric,c.nextDue);
    const health=h=>[h?.battery!=null?h.battery+"% battery":"",h?.signal!=null?h.signal+" dBm":""].filter(Boolean).join(" · ");
    return `<article class="bi-card"><small>${esc(d.connection)}</small><h3>${esc(referenceName("devices",d.id))}</h3>
    <p class="${(beat?.battery??100)<20||beat?.signal< -90?"bi-warn":""}">${health(beat)||"Battery and signal unavailable"}${health(beat)?` · ${beat.simulated?"Demo · ":""}${esc(new Date(beat.at).toLocaleString())}`:""}</p>
    <p>Detected · ${esc(channels.join(", ")||"Waiting for data")}</p>
    ${[...checks].map(([key,due])=>`<p class="${due<=today()?"bi-warn":""}">${esc(key)} · Calibration due ${esc(due)}</p>`).join("")||"<p>No calibration logged</p>"}
    <details><summary>Recent contacts (${history.length})</summary>${history.map(h=>`<p>${esc(new Date(h.at).toLocaleString())} · ${h.simulated?"Demo ":""}${h.heartbeat?"Heartbeat":"Data"} ${health(h)}</p>`).join("")}</details></article>`;
  }).join("")}</div></section>`;
}
let forecastKey="",forecastDue=0,forecastError="";
function weatherStrip(){
  if(!canReadModule("weather"))return "";
  const snap=weatherFarm===selectedFarm?weatherSnapshot:null;
  const cur=snap?.forecast?.current,rain=snap?.forecast?.daily?.precipitation_sum?.[0];
  return `<a class="bi-weather" href="#weather">Farm weather · ${cur?`${esc(snap.locationName)} · ${num(cur.temperature_2m)} °C${rain!=null?` · ${num(rain)} mm rain today`:""}${snap.stale?" · Cached":""}`:"View forecast and settings"}</a>`;
}
async function updateForecast(force=false){
  if(!user||!["weather","farmTools"].includes(current())||!canReadModule("weather")||document.hidden&&!force)return;
  const setting=list("weatherSettings").at(-1),farm=selectedFarm,actor=user.id;
  const key=JSON.stringify([actor,farm,setting?.id]);
  if(key!==forecastKey){
    forecastKey=key;forecastDue=0;weatherSnapshot=null;weatherFarm=null;forecastError="";
  }
  if(!setting||setting.provider==="Disabled"){
    if(force)toast("Choose a provider in Weather settings first.");
    return;
  }
  if(weatherBusy||(!force&&Date.now()<forecastDue))return;
  weatherBusy=true;forecastDue=Date.now()+600000;
  try{
    const result=await api("/api/weather","GET",undefined,farm);
    if(user?.id!==actor||selectedFarm!==farm||forecastKey!==key)return;
    weatherSnapshot=result;weatherFarm=farm;forecastError="";
  }catch(error){
    if(key===forecastKey){forecastError=error.message;forecastDue=Date.now()+120000}
  }finally{
    weatherBusy=false;
    if(user?.id===actor&&selectedFarm===farm&&forecastKey===key&&canReadModule("weather")){
      const view=document.querySelector(".weather-view");
      if(current()==="weather"&&view){
        view.outerHTML=weatherContent();
        document.querySelector("#fetch-weather")?.addEventListener("click",()=>updateForecast(true));
      }else if(current()==="farmTools"){
        const strip=document.querySelector(".bi-weather");
        if(strip)strip.outerHTML=weatherStrip();
      }
      if(forecastError&&current()==="weather")toast(forecastError);
    }
  }
}
setInterval(()=>updateForecast(),60000);
document.addEventListener("visibilitychange",()=>updateForecast());

function reportData(group){
  const finance=hasPermission("finance.read"),sales=finance&&hasPermission("sales.read");
  const buckets=new Map(),totals=(rows,key)=>rows.reduce((n,r)=>n+Number(r[key]||0),0);
  for(const b of list("batches")){
    const key=group==="species"?b.species:group==="unit"?b.pondId:b.id;
    if(!buckets.has(key))buckets.set(key,{name:group==="species"?b.species:group==="unit"?referenceName("ponds",b.pondId):b.name,
      stock:0,live:0,caught:0,kg:0,gain:0,feed:0,cost:0,net:0,released:0,complete:true,sampled:true});
    const x=buckets.get(key),records=k=>list(k).filter(r=>r.batchId===b.id);
    const catches=records("harvests"),sample=records("samples").sort((a,b)=>a.date.localeCompare(b.date)).at(-1);
    const live=liveCount(b),weight=totals(catches,"weight"),feed=records("feed");
    x.stock+=Number(b.stock);x.live+=live;x.caught+=totals(catches,"count");x.kg+=weight;
    if(live&&!sample)x.sampled=false;
    x.gain+=weight+(live*(sample?.averageWeight||0)-b.stock*b.initialWeight)/1000;
    x.feed+=totals(feed,"quantity");
    if(finance)x.cost+=totals([...feed,...records("treatments")],"costPaise");
    if(sales)for(const sale of list("sales").filter(s=>catches.some(h=>h.id===s.harvestId))){
      const amount=sale.amountPaise-totals(list("customerCreditNotes").filter(c=>c.saleId===sale.id),"amountPaise");
      const releases=list("saleCostReleases").filter(c=>c.saleId===sale.id);
      x.net+=amount;x.released+=totals(releases,"amountPaise");
      if(amount&&!releases.length)x.complete=false;
    }
  }
  const headers=[{batch:"Batch",species:"Species",unit:"Culture unit"}[group],"Live","Survival","Caught kg","Feed kg","FCR"];
  if(finance)headers.push("Inputs / kg gain");
  if(sales)headers.push("Net sales","Sales less released cost");
  const rows=[...buckets.values()].sort((a,b)=>b.kg-a.kg).map(x=>{
    const gain=x.sampled&&x.gain>0;
    const row=[x.name,num(x.live),x.stock?num(100*(x.live+x.caught)/x.stock)+"%":"—",num(x.kg),num(x.feed),gain&&x.feed?(x.feed/x.gain).toFixed(2):"—"];
    if(finance)row.push(gain&&x.cost?money(x.cost/x.gain):"—");
    if(sales)row.push(money(x.net),!x.complete?"Cost pending":x.net||x.released?money(x.net-x.released):"—");
    return row;
  });
  const sections=[["Performance to date",headers,rows]];
  const targets=harvestRows.filter(r=>r.planned).sort((a,b)=>a.targetDate.localeCompare(b.targetDate));
  const plan=["Target date","Batch","Status","Original target kg","Caught kg","Lower kg left","Expected kg left","Projected gap kg"];
  if(sales)plan.push("Estimated gross");
  sections.push(["Catch outlook",plan,targets.map(r=>{
    const original=Math.floor(r.stocked*r.expectedSurvival/100)*r.targetWeight/1000;
    const row=[r.targetDate,r.name,fishPlanStatus(r),num(original),num(r.harvestedKg),num(r.downsideKg),num(r.expectedKg),num(r.harvestedKg+r.expectedKg-original)];
    if(sales)row.push(r.expectedGrossPaise!=null?money(r.expectedGrossPaise):"—");
    return row;
  })]);
  const months=new Set([...targets.map(r=>r.targetDate.slice(0,7)),...list("harvests").map(r=>r.date.slice(0,7))]);
  if(finance)for(const j of list("journal"))months.add(j.date.slice(0,7));
  sections.push(["Monthly activity",["Month","Caught kg","Remaining target kg",...(finance?["Income","Expenses","Profit / loss"]:[])],[...months].sort().reverse().map(m=>{
    const row=[m,num(totals(list("harvests").filter(h=>h.date.startsWith(m)),"weight")),num(totals(targets.filter(t=>t.targetDate.startsWith(m)),"expectedKg"))];
    if(finance){
      const p=profitTotals(m+"-31",m+"-01");
      row.push(money(p.income),money(p.costs),money(p.net));
    }
    return row;
  })]);
  if(finance)sections.push(["Assigned farms",["Farm","Units","Live fish","Revenue","Expenses"],portfolioRows.map(f=>[f.name,f.pondCount??"—",f.liveStock??"—",...["revenuePaise","expensesPaise"].map(k=>f[k]==null?"—":money(f[k]))])]);
  return sections;
}
function productionReport(){
  const finance=hasPermission("finance.read");
  const allowed=["production",...(finance?["finance","sales"]:[])].every(r=>hasPermission(r+".export"));
  return `<section class="panel bi"><div class="bi-tools"><label>Compare by <select id="compare-by"><option value="batch">Batch</option><option value="unit">Pond or cage</option><option value="species">Species</option></select></label>
    ${allowed?'<button id="bi-export">Download CSV</button><button id="bi-print">Print report</button>':""}</div>
    <details><summary>How to read this report</summary><p>Survival includes fish already caught. Feed conversion ratio (FCR) divides feed by estimated weight gain using the latest sample and catch weights. Missing samples or nonpositive gain leave ratios blank.</p>
    ${finance?"<p>Input costs cover recorded feed and treatments. Sales exclude credit notes. Released costs may be partial. Monthly profit uses posted journal entries.</p>":""}
    <p>Projected gap compares caught plus expected weight with the stocking target from the current plan. A negative value means a shortfall.</p></details><div id="report-body"></div></section>`;
}
function bindInsights(k){
  updateForecast();
  if(k==="incidents")document.querySelectorAll("[data-event]").forEach(b=>b.onclick=()=>incidentForm(b));
  const group=document.querySelector("#compare-by");
  if(k!=="insights"||!group)return;
  let sections;
  group.onchange=()=>{
    sections=reportData(group.value);
    document.querySelector("#report-body").innerHTML=sections.map(([name,headers,rows])=>`<h2>${name}</h2>${rows.length?`<div class="bi-scroll" tabindex="0"><table><thead><tr>${headers.map(h=>`<th>${esc(h)}</th>`).join("")}</tr></thead><tbody>${rows.map(r=>`<tr>${r.map((v,i)=>`<td data-label="${esc(headers[i])}">${esc(String(v))}</td>`).join("")}</tr>`).join("")}</tbody></table></div>`:"<p>No matching records yet.</p>"}`).join("");
  };
  group.onchange();
  document.querySelector("#bi-print")?.addEventListener("click",()=>window.print());
  document.querySelector("#bi-export")?.addEventListener("click",()=>{
    const csv=sections.flatMap(([title,h,rows])=>[[title],h,...rows,[]]).map(row=>row.map(v=>{
      const s=String(v);
      return '"'+(/^\s*[=+@-]/.test(s)?"'":"")+s.replaceAll('"','""')+'"';
    }).join(",")).join("\r\n");
    download("\uFEFF"+csv,"text/csv;charset=utf-8","production-"+today()+".csv");
  });
}
