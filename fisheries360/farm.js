"use strict";
function unitTarget(){
  if(!location.hash.startsWith("#ponds?"))return null;
  const params=new URLSearchParams(location.hash.slice(7));
  return {farm:Number(params.get("farm")),id:params.get("unit")};
}

function roleHome(){
  const role=data.access?.role||user.role;
  const views=[
    [/account|financ|bookkeep/i,"Accounts",["ageing","bankReport","expenses","reports"]],
    [/audit/i,"Audit review",["audit","journal","periods","documents"]],
    [/approv/i,"Approval desk",["documents","budgetReport","purchaseOrders"]],
    [/operator|field/i,"Field rounds",["tasks","monitoring","feed","samples"]],
    [/vet|health/i,"Fish health",["fishMonitoring","treatments","mortality"]],
    [/iot|engineer|sensor/i,"Device operations",["iot","devices","calibrations"]],
    [/store|inventory/i,"Stockroom",["inventory","stockAdjustments","purchaseOrders"]],
    [/admin|owner/i,"Business overview",["portfolio","reports","documents","harvestPlanner"]],
    [/manager/i,"Farm management",["tasks","documents","inventory","harvestPlanner"]],
    [/water/i,"Water checks",["monitoring","readings","weather"]]
  ];
  const [,title,keys]=views.find(([match])=>match.test(role))||[null,"Daily overview",["monitoring","tasks","fishMonitoring","myWorkspace"]];
  const links=[...new Set([...keys,"myAccount","documentation"])].filter(k=>(definitions[k]||k==="reports")&&canReadModule(k)).slice(0,4);
  const tasks=canReadModule("tasks")?list("tasks").filter(r=>!r.completed&&r.status!=="Completed"&&r.dueDate&&r.dueDate<=today()).sort((a,b)=>a.dueDate.localeCompare(b.dueDate)):[];
  const due=tasks[0];
  const shortcuts=["weather","fishMonitoring","iot","harvestPlanner"].filter(k=>canReadModule(k)&&!links.includes(k));
  const special=canReadModule("devices")&&/iot|engineer|sensor/i.test(role)
    ? `<a href="#devices">${list("devices").length} registered devices</a>`
    : canReadModule("mortality")&&/health|vet/i.test(role)
    ? `<a href="#mortality">${num(list("mortality").filter(m=>m.date===today()).reduce((n,m)=>n+m.count,0))} losses today</a>`
    : "";
  const summary=hasPermission("finance.read")?farmSummary():null;
  const low=canReadModule("inventory")?list("inventory").filter(i=>i.quantity<i.minimum).length:null;
  return `<section class="panel day-plan"><div class="unit-line"><div><small>${esc(role)} · ${esc(today())}</small><h2>${title}</h2></div>
   ${fieldChoices().length?'<button class="primary" id="desk-add">+ Record activity</button>':""}</div>
   <div class="unit-links">${links.map(k=>`<a href="#${k}">${esc(definitions[k]?.title||"Reports")} ↗</a>`).join("")}</div>
   ${shortcuts.length?`<div class="unit-links phone-tools">${shortcuts.map(k=>`<a href="#${k}">${({weather:"Weather",fishMonitoring:"Health",iot:"Devices",harvestPlanner:"Catch plan"})[k]}</a>`).join("")}</div>`:""}
   <div class="day-notes">${special}
   ${summary?`<a href="#reports">Net result <strong>${money(summary.net)}</strong> · Cash & bank <strong>${money(summary.cash)}</strong></a>`:""}
   ${canReadModule("tasks")?`<a href="#tasks"><strong>${tasks.length} due or overdue</strong>${due?" · "+esc(due.name)+" · "+esc(due.owner):""}</a>`:""}
   ${low!==null?`<a href="#inventory">${low} below reorder level</a>`:""}
   ${role==="approver"?`<a href="#documents">${approvalDocs.filter(d=>d.status==="Submitted").length} submitted on this page</a>`:""}
   </div></section>`;
}

function unitStock(p){
  const batches=list("batches").filter(b=>b.pondId===p.id);
  const active=batches.filter(b=>!b.closed&&liveCount(b)>0);
  let count=0,kg=0;
  const lines=active.map(b=>{
    const sample=list("samples").filter(r=>r.batchId===b.id).sort((a,b)=>b.date.localeCompare(a.date)||String(b.createdAt).localeCompare(String(a.createdAt)))[0];
    const weight=sample?.averageWeight??b.initialWeight,n=liveCount(b);
    count+=n;kg+=n*weight/1000;
    return `<li><strong>${esc(b.name)} · ${esc(b.species)}</strong> · ${num(n)} fish · ${num(weight)} g average · ${sample?"Sample "+esc(sample.date):"Stocking weight"}</li>`;
  });
  return {batches,active,count,kg,lines,species:[...new Set(active.map(b=>b.species))].join(", ")||(active.length?"Species unknown":"No active batch")};
}

function farmBoard(full){
  if(!canReadModule("ponds") || (!full && !list("ponds").length))return "";
  const alerts=waterAlerts(), rows=list("ponds").map(p=>{
    const issues=alerts.filter(a=>a.pond.id===p.id),isolated=unitIsolated(p.id);
    return {p,issues,isolated,stock:unitStock(p)};
  });
  const total=rows.reduce((sum,r)=>sum+r.stock.kg,0), flagged=rows.filter(r=>r.issues.length).length;
  rows.sort((a,b)=>full?(a.p.layoutSlot||"~").localeCompare(b.p.layoutSlot||"~","en",{numeric:true}):Number(b.isolated)-Number(a.isolated)||b.issues.length-a.issues.length);
  let zone="";
  const cards=(full?rows:rows.slice(0,3)).map(({p,issues,isolated,stock})=>{
    const type=unitTypeLabel(p),temp=metricState(p,"temperature"),oxygen=metricState(p,"oxygen");
    const band=p.layoutSlot?.[0]||"Unplaced",group=full&&zone!==band;
    zone=band;
    const reading=(s,unit)=>s.r?num(s.value)+unit+(s.stale?" (old)":""):"—";
    return `${group?`<h3>${band==="Unplaced"?band:"Row "+esc(band)}</h3>`:""}
    <button type="button" class="unit-card" data-unit-id="${esc(p.id)}" data-type="${esc(type)}" data-alert="${isolated||issues.length>0}">
      <span class="unit-line">${type==="Type not set"?"":'<span class="unit-shape"></span>'}${esc(p.layoutSlot)} ${esc(type)}<small>${isolated?"Isolated":issues.length?issues.length+(issues.length===1?" alert":" alerts"):oxygen.r?"No alerts":"No oxygen data"}</small></span>
      <strong>${esc(p.name)}</strong><span>${esc(stock.species)} · ${num(stock.count)} fish</span>
      <b>≈ ${num(stock.kg)} kg</b>
      <span>O₂ ${reading(oxygen," mg/L")} · Temp ${reading(temp," °C")}</span>
    </button>`;
  }).join("");
  const target=unitTarget();
  return `<section class="panel unit-board"><div class="unit-line"><div><h2>${full?"Farm map":"Stock & water"}</h2>
    <small>${rows.length} units · ≈ ${num(total)} kg estimated · ${flagged} flagged</small></div>
    ${full?"":`<a href="#ponds">View all ${rows.length} units →</a>`}</div>
    ${full&&target&&(target.farm!==selectedFarm||!rows.some(r=>r.p.id===target.id))?'<p role="alert">This label is unavailable for your current farm or account.</p>':""}
    ${full?`<p>Positions follow row and number. Edit a unit to set its position, for example A1.</p><div class="unit-links" id="map-filter">${["All",...new Set(rows.map(({p})=>unitTypeLabel(p))),"Alerts"].map((v,i)=>`<button aria-pressed="${i===0}">${v}</button>`).join("")}</div>`:""}
    <div class="unit-grid">${cards}</div><p id="unit-empty" ${cards?"hidden":""}>${cards?"No matching units.":"No units yet. Add a pond, square cage or tank to begin."}</p>
    <small>Weight uses the latest sample or initial stocking weight. Open a unit for measurements and history.</small></section>`;
}

function unitProfile(p){
  if(!canReadModule("ponds")||!list("ponds").includes(p))return;
  const stock=unitStock(p),ids=new Set(stock.batches.map(b=>b.id));
  const kinds=["speciesPlans","batchCostAllocations","batches","samples","feed","mortality","readings","treatments","harvests","fishObservations","waterActions","fieldRounds","tasks","devices","expenses","sales"];
  const catches=new Set(list("harvests").filter(r=>ids.has(r.batchId)).map(r=>r.id));
  const history=kinds.filter(k=>definitions[k]?.columns&&canReadModule(k)).flatMap(k=>list(k).filter(r=>r.pondId===p.id||ids.has(r.batchId)||catches.has(r.harvestId)).map(r=>({k,r,date:r.measuredAt||r.date||r.createdAt||""}))).sort((a,b)=>String(b.date).localeCompare(String(a.date)));
  const plans=harvestRows.filter(r=>r.pondId===p.id&&r.planned);
  const url=new URL(location.pathname,location.origin);
  url.hash="ponds?"+new URLSearchParams({farm:selectedFarm,unit:p.id});
  const code=qrcode(0,"M");code.addData(url.href);code.make();
  const actions=fieldChoices().filter(k=>["readings","fieldRounds"].includes(k)||stock.active.length);
  const sheet=fieldSheet(p.name,`<div class="unit-detail"><small>${esc(farms.find(f=>f.id===selectedFarm)?.name)} · ${esc(unitTypeLabel(p))} ${esc(p.layoutSlot)} · ${num(p.area*10000)} m²</small>
    <h3>${num(stock.count)} fish · ≈ ${num(stock.kg)} kg</h3><ul>${stock.lines.join("")||"<li>No active batches</li>"}</ul>
    ${plans.map(r=>`<p>${esc(r.species)} · Target ${esc(r.targetDate)} · ${num(r.targetWeight)} g · ${esc(fishPlanStatus(r))}</p>`).join("")}
    <div class="unit-links">${actions.map(k=>`<button data-log="${k}">${fieldKinds[k]}</button>`).join("")}
    ${canUpdate("ponds")?'<button id="edit-unit">Edit unit</button>':""}<button id="unit-qr">QR label</button></div>
    <h3>Water quality</h3>${waterMetrics.filter(([key],i)=>i<4||metricState(p,key).r).map(([key,label,unit])=>{
      const s=metricState(p,key);
      return `<a href="#monitoring" data-pond="${esc(p.id)}" data-metric="${key}"><b>${esc(label)} · ${s.r?num(s.value)+" "+esc(unit):"—"}</b><small>${esc(s.status)} ${s.r?" · "+esc(new Date(measurementTime(s.r)).toLocaleString("en-IN")):""}</small></a>`;
    }).join("")}
    ${hasPermission("finance.read")?`<h3>Linked costs & sales</h3><p>Feed and treatment costs · ${money(history.filter(e=>["feed","treatments"].includes(e.k)).reduce((n,e)=>n+Number(e.r.costPaise||0),0))}</p>${canReadModule("sales")?`<p>Catch invoices · ${money(history.filter(e=>e.k==="sales").reduce((n,e)=>n+Number(e.r.amountPaise||0),0))}</p>`:""}<small>Direct records only. Shared costs, returns and tax adjustments are excluded.</small>`:""}
    <h3>Activity · ${history.length}</h3><div id="unit-events"></div><button id="unit-more">Show more</button></div>`);
  const more=sheet.querySelector("#unit-more");
  let start=0;
  more.onclick=()=>{
    for(const {k,r,date} of history.slice(start,start+15)){
      const button=document.createElement("button");
      button.textContent=String(date).slice(0,10)+" · "+definitions[k].title+" · "+(r.name||r.note||r.species||r.status||"Details");
      button.onclick=()=>{sheet.close();viewRecord(k,r.id)};
      sheet.querySelector("#unit-events").append(button);
    }
    start+=15;more.hidden=start>=history.length;
  };
  more.onclick();
  sheet.querySelector("#edit-unit")?.addEventListener("click",()=>{sheet.close();openForm("ponds",p.id)});
  sheet.querySelectorAll("[data-log]").forEach(button=>button.onclick=()=>{
    sheet.close();openForm(button.dataset.log);
    const pond=document.querySelector("#f-pondId"),batch=document.querySelector("#f-batchId");
    if(pond)pond.value=p.id;
    if(batch){
      for(const opt of [...batch.options])if(opt.value&&!ids.has(opt.value))opt.remove();
      if(stock.active.length===1)batch.value=stock.active[0].id;
    }
  });
  sheet.querySelector("#unit-qr").onclick=()=>{
    const label=fieldSheet("Scan with phone camera",`<div class="unit-label"><strong>${esc(farms.find(f=>f.id===selectedFarm)?.name)}</strong>${code.createSvgTag(5,20,"Unit QR code")}<h2>${esc(p.name)}</h2>${esc(unitTypeLabel(p))} · ${esc(p.layoutSlot)}<p>Fisheries 360 · Sign-in required</p></div><button id="print-label">Print label</button><button id="back-unit">Back to unit</button>`);
    label.querySelector("#print-label").onclick=()=>window.print();
    label.querySelector("#back-unit").onclick=()=>unitProfile(p);
  };
}

function bindFarmBoard(k){
  document.querySelector("#desk-add")?.addEventListener("click",openQuickRecord);
  const cards=[...document.querySelectorAll("[data-unit-id]")];
  cards.forEach(b=>b.onclick=()=>unitProfile(list("ponds").find(p=>p.id===b.dataset.unitId)));
  const filters=document.querySelectorAll("#map-filter button");
  filters.forEach(b=>b.onclick=()=>{
    const type=b.textContent;
    filters.forEach(x=>x.setAttribute("aria-pressed",String(x===b)));
    cards.forEach(c=>c.hidden=!(type==="All"||c.dataset.type===type||type==="Alerts"&&c.dataset.alert==="true"));
    document.querySelectorAll(".unit-grid h3").forEach(h=>{
      let n=h.nextElementSibling;
      while(n?.hidden&&n.tagName==="BUTTON")n=n.nextElementSibling;
      h.hidden=n?.tagName!=="BUTTON";
    });
    document.querySelector("#unit-empty").hidden=cards.some(c=>!c.hidden);
  });
  const target=unitTarget();
  if(k==="ponds"&&target&&target.farm===selectedFarm){
    const card=cards.find(c=>c.dataset.unitId===target.id);
    if(card){
      history.replaceState(null,"","#ponds");
      card.click();
    }
  }
}
