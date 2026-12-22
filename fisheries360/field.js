"use strict";
const fieldKinds = {feed:"Feeding",mortality:"Mortality",samples:"Growth sample",readings:"Water test",fieldRounds:"Shift round"};
function fieldChoices(){
  return Object.keys(fieldKinds).filter(k=>canReadModule(k)&&canWrite(k));
}
const phoneLayout=window.matchMedia?.("(max-width:800px)");
phoneLayout?.addEventListener?.("change",()=>{if(data&&user)render()});
function fieldDock(k){
  if(phoneLayout&&!phoneLayout.matches)return "";
  const link=(key,icon,label)=>canReadModule(key)?
    `<a href="#${key}" ${k===key?'aria-current="page"':""}>${uiIcon(icon)}${label}</a>`:"";
  const alerts=canReadModule("monitoring")?waterAlerts():null;
  return `<nav class="field-dock" aria-label="Field navigation">
    ${link("overview","grid","Overview")}${link("ponds","fish","Farms")}
    ${fieldChoices().length?`<button id="field-add">${uiIcon("plus")}Add</button>`:""}
    ${alerts?`<button id="field-alerts">${uiIcon("bell")}Alerts${alerts.length?`<b>${alerts.length}</b>`:""}</button>`:""}
    <button id="field-menu">${uiIcon("menu")}More</button></nav>`;
}
function openQuickRecord(){
    const sheet=fieldSheet("Record activity",fieldChoices().map(k=>`<button data-kind="${k}">${uiIcon({feed:"box",mortality:"fish",samples:"trend",readings:"water",fieldRounds:"checklist"}[k])}${fieldKinds[k]}</button>`).join(""));
    sheet.querySelectorAll("[data-kind]").forEach(b=>b.onclick=()=>{
      sheet.close();
      if(fieldChoices().includes(b.dataset.kind))openForm(b.dataset.kind);
    });
  }
function fieldSheet(title,html){
  const dialog=document.querySelector("#field-sheet");
  dialog.innerHTML=`<div class="section-head"><h2 id="sheet-title">${esc(title)}</h2><button aria-label="Close" type="button">×</button></div>${html}`;
  dialog.querySelector("button").onclick=()=>dialog.close();
  dialog.showModal();
  return dialog;
}
function bindField(){
  if(!document.querySelector("#field-sheet")?.showModal)return;
  const on=(id,fn)=>document.querySelector("#"+id)?.addEventListener("click",fn);
  on("field-menu",()=>{document.querySelector("#toggle-nav").click();document.querySelector("#menu-search").focus()});
  on("field-add",openQuickRecord);
  on("field-alerts",()=>{
    const rows=waterAlerts();
    fieldSheet("Water alerts · "+rows.length,'<a href="#incidents" id="alert-log">Open alert centre</a>'+(rows.map(a=>`<a href="#monitoring" data-pond="${esc(a.pond.id)}" data-metric="${a.key}"><strong>${esc(a.pond.name)} · ${esc(a.label)}</strong><span>${esc(a.status)}${a.r?" · "+num(a.value)+" "+esc(a.unit):""}</span></a>`).join("")||"<p>No active water alerts.</p>"));
    document.querySelector("#alert-log").onclick=()=>document.querySelector("#field-sheet").close();
  });
  on("theme-toggle",async()=>{
    const theme=document.documentElement.dataset.theme==="dark"?"light":"dark";
    const previous=accountData;
    try{
      const saved=await api("/api/account","POST",{language:"en",...previous.profile,theme});
      if(previous!==accountData)return;
      accountData.profile=saved;
      setFieldTheme(theme);
      const select=document.querySelector('#profile-settings [name="theme"]');
      if(select)select.value=theme;
    }catch(error){toast(error.message)}
  });
  setFieldTheme(document.documentElement.dataset.theme||"light");
  const identity=user.id+"/"+selectedFarm;
  if(fieldIdentity!==identity){fieldIdentity=identity;fieldWarnings=null}
  if(phoneLayout?.matches&&canReadModule("monitoring")){
    const alerts=waterAlerts();
    const signature=a=>JSON.stringify([a.pond.id,a.key,a.status]);
    const fresh=alerts.filter(a=>fieldWarnings&&!fieldWarnings.has(signature(a)));
    if(accountData.profile.waterAlerts!==false&&fresh.length&&phoneLayout?.matches)toast(fresh[0].pond.name+" · "+fresh[0].label+" · "+fresh[0].status+(fresh.length>1?" +"+(fresh.length-1):""));
    fieldWarnings=new Set(alerts.map(signature));
  }
  if(accountData.profile.taskAlerts!==false&&canReadModule("tasks")&&current()==="overview"){
    const due=list("tasks").filter(t=>t.dueDate&&t.dueDate<=today()&&!t.completed&&t.status!=="Completed");
    const key=identity+"/"+today()+"/"+due.map(t=>t.id).join(",");
    if(due.length&&reminderKey!==key)toast(accountText(due.length+" tasks due or overdue",due.length+" कार्य आज या पहले देय हैं"));
    reminderKey=key;
  }
  updateQueue();
  if(fieldQueue().length&&!syncingField)setTimeout(syncField,250);
}
let fieldWarnings=null,fieldIdentity=null;
function setFieldTheme(theme){
  document.documentElement.dataset.theme=theme;
  const button=document.querySelector("#theme-toggle");
  if(button)button.textContent=theme==="dark"?"Light mode":"Dark mode";
  try{localStorage.setItem("f360-theme",theme)}catch{}
}
if(typeof document.addEventListener==="function"){
  try{setFieldTheme(localStorage.getItem("f360-theme")==="dark"?"dark":"light")}catch{}
  document.addEventListener("click",e=>{
    const a=e.target.closest("[data-pond][href='#monitoring']");
    if(!a||e.ctrlKey||e.metaKey)return;
    monitoringPond=a.dataset.pond;
    monitorMetric=a.dataset.metric||"temperature";
    document.querySelector("#field-sheet").close();
    if(location.hash==="#monitoring"){e.preventDefault();render();window.scrollTo(0,0)}
  });
  if("serviceWorker" in navigator)navigator.serviceWorker.register("/sw.js").catch(()=>{});
}

// Each entry has a separate key so another tab cannot overwrite the queue.
let syncingField=false;
function fieldQueue(){
  if(!user||!selectedFarm)return [];
  try{
    const prefix="f360-pending/"+user.id+"/"+selectedFarm+"/";
    return Object.keys(localStorage).filter(key=>key.startsWith(prefix)).map(key=>{
      const entry=JSON.parse(localStorage.getItem(key));
      return {...entry,key};
    }).filter(e=>Object.hasOwn(fieldKinds,e.kind)).sort((a,b)=>a.created-b.created);
  }catch{return []}
}
function savePending(kind,record){
  const key="f360-pending/"+user.id+"/"+selectedFarm+"/"+formRequestKey;
  localStorage.setItem(key,JSON.stringify({kind,record,created:Date.now()}));
  updateQueue();
}
function updateQueue(){
  const el=document.querySelector("#field-sync");
  if(!el)return;
  const rows=fieldQueue();
  el.hidden=!rows.length&&navigator.onLine;
  el.textContent=(navigator.onLine?"":"Offline · ")+(rows.length?
    rows.length+" pending · "+(syncingField?"Syncing…":"Review"):"Field entries will wait for connection");
  el.onclick=()=>{
    const sheet=fieldSheet("Pending records",`<p>Stored on this device until accepted by this farm. Totals exclude pending entries.</p>
      ${rows.map((r,i)=>`<article><strong>${fieldKinds[r.kind]} · ${esc(r.record.date)}</strong>
      <p>${esc(Object.entries(r.record).filter(([k,v])=>v!=null&&v!==""&&k!=="date").map(([k,v])=>k+" "+v).join(" · "))}</p>
      <p role="alert">${esc(r.error)}</p><button data-discard="${i}">Discard pending copy</button></article>`).join("")}
      <button id="sync-now">Retry sync</button>`);
    sheet.querySelectorAll("[data-discard]").forEach(b=>b.onclick=()=>{
      if(!syncingField&&window.confirm("Remove this unsynced record from this device?")){
        localStorage.removeItem(rows[Number(b.dataset.discard)].key);
        sheet.close();updateQueue();
      }
    });
    sheet.querySelector("#sync-now").onclick=()=>{sheet.close();syncField(true)};
  };
}
async function syncField(manual=false){
  if(!user||!data||syncingField||requestPending||!navigator.onLine||document.querySelector("dialog[open]"))return;
  const entries=fieldQueue();
  if(!entries.length)return;
  const actor=user.id,farm=selectedFarm;
  syncingField=true;
  updateQueue();
  let saved=0;
  try{
    for(const entry of entries){
      if(actor!==user?.id||farm!==selectedFarm||requestPending||!localStorage.getItem(entry.key))break;
      if(entry.error&&!manual)continue;
      try{
        if(!fieldChoices().includes(entry.kind))throw Object.assign(new Error("Create permission required."),{status:403});
        await api("/api/records/"+entry.kind,"POST",entry.record,farm,entry.key.split("/").pop(),actor);
        localStorage.removeItem(entry.key);
        saved++;
      }catch(error){
        if(!error.status||error.status>=500||error.status===401)break;
        localStorage.setItem(entry.key,JSON.stringify({...entry,error:error.message}));
      }
    }
  }finally{
    syncingField=false;
    if(actor===user?.id&&farm===selectedFarm){
      updateQueue();
      if(saved&&!document.querySelector("dialog[open]"))await refresh({silent:true});
      if(user?.id===actor&&selectedFarm===farm)toast(fieldQueue().length?"Some records are pending. Tap Review.":saved+" field records synced.");
    }
  }
}
window.addEventListener("offline",updateQueue);
window.addEventListener("online",()=>{updateQueue();syncField()});
if(typeof setInterval==="function")setInterval(()=>{if(user&&fieldQueue().length)syncField()},30000);

const roundChecks=[
  ["fishCheck","Fish behaviour"],["waterCheck","Water condition"],
  ["equipmentCheck","Equipment"],["barrierCheck","Nets, banks or barriers"]
];
Object.assign(labels,Object.fromEntries(roundChecks),{shift:"Shift",flagged:"Exception logged",actorId:"Recorder ID"});
const roundShifts=["Morning","Afternoon","Night"];
Object.assign(definitions,{
  fieldRounds:{title:"Shift round",group:"Farm operations",icon:"✓",
    description:"Record what you observed. Choose Not checked for anything you could not inspect. Save measured values separately in Water quality.",
    fields:[when,relation("pondId","Pond, cage or tank","ponds"),field("shift","Shift","select",roundShifts),
      ...roundChecks.map(([key,label])=>field(key,label,"select",["Checked","Issue","Not checked"])),
      field("note","Handover note or next action")],
    columns:["date","shift","pondId","createdBy","note"]},
  handover:{title:"Shift handover",group:"Daily work",icon:"✓",control:true,
    description:"Check the latest notes before walking the farm. Only synced rounds count towards coverage."},
  oversight:{title:"Operations review",group:"Daily work",icon:"✓",control:true,
    description:"Review submitted rounds and follow up on corrections. A second person must sign off."}
});
Object.assign(permissionResource,{fieldRounds:"work",handover:"work",oversight:"work"});

function roundsPage(k){
  const review=k==="oversight";
  return `<section class="panel bi rounds">
    <div class="bi-tools">
      ${review?'<label>Review status<select id="round-state"><option>Open</option><option>Awaiting review</option><option>Correction pending</option><option>Recheck</option><option>Verified</option><option>All</option></select></label>':`<label>Round date<input type="date" id="round-date" value="${today()}"></label>`}
      <label>Shift<select id="round-shift"><option value="">All shifts</option>${roundShifts.map(s=>`<option>${s}</option>`).join("")}</select></label>
      <label>Unit<select id="round-unit"><option value="">All units</option>${list("ponds").map(p=>`<option value="${esc(p.id)}">${esc(p.name)}</option>`).join("")}</select></label>
      ${!review&&canWrite("fieldRounds")?'<button data-round-add="">Record round</button>':""}
      ${review&&hasPermission("work.export")?'<button id="round-csv">Export selection</button>':""}
    </div>
    <div class="unit-links"><a href="#${review?"handover":"oversight"}">${review?"Shift handover":"Operations review"}</a><a href="#fieldRounds">Round log</a><a href="#tasks">Tasks</a></div>
    <div id="round-results"></div>
  </section>`;
}
function roundRows(){
  const history=new Map(),tasks=new Map(list("tasks").map(t=>[t.id,t]));
  for(const h of list("roundReviews")){
    if(!history.has(h.roundId))history.set(h.roundId,[]);
    history.get(h.roundId).push(h);
  }
  return list("fieldRounds").reverse().map(r=>{
    const events=history.get(r.id)||[],last=events.at(-1),task=tasks.get(last?.taskId);
    const state=!last?"Awaiting review":last.status==="Verified"?"Verified":task?.status==="Completed"?"Recheck":"Correction pending";
    return {r,events,last,task,state,unit:referenceName("ponds",r.pondId),late:state==="Correction pending"&&task?.dueDate<today()};
  });
}
function roundCard(row,review){
  const {r,state,events,task,late,unit}=row;
  const needsReview=review&&["Awaiting review","Recheck"].includes(state)&&hasPermission("work.approve");
  return `<article class="bi-card">
    <small class="${late||r.flagged&&state!=="Verified"?"bi-warn":""}">${state}${late?" · Overdue":""}${r.flagged?" · Exception logged":""}</small>
    <h3>${esc(unit)}</h3><small>${esc(r.date)} · ${esc(r.shift)} · ${esc(r.createdBy)}</small>
    <p>${esc(r.note)}</p>
    <dl>${roundChecks.map(([key,label])=>`<div><dt>${label}</dt><dd class="${r[key]==="Checked"?"":"bi-warn"}">${esc(r[key])}</dd></div>`).join("")}</dl>
    ${events.length?`<details ${state==="Verified"?"":"open"}><summary>Review history (${events.length})</summary>
      ${events.map(h=>`<p><b>${esc(h.status)}</b> · ${esc(h.createdBy)}<br>${esc(new Date(h.createdAt).toLocaleString())}<br>${esc(h.note)}</p>`).join("")}</details>`:""}
    ${task?`<p>${esc(task.owner)} · Due ${esc(task.dueDate)} · ${esc(task.status)}</p>`:""}
    <div class="bi-tools">
      ${state==="Correction pending"&&hasPermission("work.update")?`<button data-finish="${esc(task.id)}">Mark correction complete</button>`:""}
      ${needsReview?r.actorId===user.id?"<small>Waiting for another reviewer</small>":`<button data-review="${esc(r.id)}">Review round</button>`:""}
    </div>
  </article>`;
}
function bindRounds(k){
  if(!["handover","oversight"].includes(k))return;
  const review=k==="oversight",panel=document.querySelector(".rounds");
  if(!panel)return;
  const find=id=>panel.querySelector("#round-"+id),results=find("results");
  let selected=[];
  function paint(){
    const unit=find("unit").value,shift=find("shift").value,date=find("date")?.value||today();
    const rows=roundRows().filter(({r})=>(!unit||unit===r.pondId)&&(!shift||shift===r.shift)&&(review||r.date===date));
    const open=rows.filter(x=>x.state!=="Verified"),filter=find("state")?.value;
    selected=!review||filter==="All"?rows:filter==="Open"?open:rows.filter(x=>x.state===filter);
    const units=list("ponds").filter(p=>!unit||p.id===unit);
    const missing=units.filter(p=>!rows.some(x=>x.r.pondId===p.id));
    const overdue=list("tasks").filter(t=>t.status==="Pending"&&t.dueDate<today()&&(!unit||t.pondId===unit));
    const stats=review?[[open.length,"Open rounds"],[open.filter(x=>x.r.flagged).length,"With exceptions"],[open.filter(x=>x.late).length,"Late corrections"]]:
      [[units.length-missing.length,"Units visited"],[missing.length,"Without a round"],[rows.filter(x=>x.r.flagged).length,"Exceptions logged"]];
    results.innerHTML=`<div class="round-summary">${stats.map(([n,text])=>`<div><strong>${n}</strong>${text}</div>`).join("")}</div>
      ${review&&overdue.length?`<details><summary>Overdue tasks for selected units · All shifts (${overdue.length})</summary>${overdue.map(t=>`<p>${esc(t.name)} · ${esc(t.owner)} · ${esc(t.dueDate)}</p>`).join("")}</details>`:""}
      ${!review&&missing.length?`<h3>Without a round</h3><div class="bi-tools">${missing.map(p=>canWrite("fieldRounds")?`<button data-round-add="${esc(p.id)}">+ ${esc(p.name)}</button>`:`<span>${esc(p.name)}</span>`).join("")}</div>`:""}
      <h2>${selected.length} ${review?"review record":"round"}${selected.length===1?"":"s"}</h2>
      <div class="bi-grid">${selected.map(x=>roundCard(x,review)).join("")||"<p>No matching rounds.</p>"}</div>`;
    if(find("csv"))find("csv").disabled=!selected.length;
  }
  panel.onchange=paint;
  panel.onclick=e=>{
    const b=e.target.closest("button");
    if(!b)return;
    if(b.hasAttribute("data-round-add")){
      openForm("fieldRounds");
      document.querySelector("#f-pondId").value=b.dataset.roundAdd||find("unit").value;
      document.querySelector("#f-date").value=find("date").value||today();
      document.querySelector("#f-shift").value=find("shift").value;
    }
    if(b.dataset.finish&&confirm("Has the corrective work been completed?"))changeStatus("tasks",b.dataset.finish);
    if(b.dataset.review)reviewRound(selected.find(x=>x.r.id===b.dataset.review));
    if(b===find("csv")&&hasPermission("work.export")){
      const rows=[["Unit","Date","Shift","Recorder","Status","Handover",...roundChecks.map(x=>x[1]),"Reviewer","Decision note","Owner","Due","Task status"],
        ...selected.map(({r,state,unit,last,task})=>[unit,r.date,r.shift,r.createdBy,state,r.note,...roundChecks.map(([key])=>r[key]),last?.createdBy,last?.note,task?.owner,task?.dueDate,task?.status])];
      const csv=rows.map(row=>row.map(v=>'"'+String(v??"").replace(/^(\s*[=+@-])/,"'$1").replaceAll('"','""')+'"').join(",")).join("\r\n");
      download("\uFEFF"+csv,"text/csv;charset=utf-8","rounds-"+today()+".csv");
    }
  };
  paint();
}
function reviewRound({r,last,unit}){
  const farm=selectedFarm,actor=user.id,key=crypto.randomUUID();
  const dialog=fieldSheet("Review · "+unit,`<form class="bi-form" id="round-decision">
    <p>${esc(r.shift)} · ${esc(r.date)}<br>${esc(r.note)}</p>
    <label>Decision<select name="status" required><option value="">Choose…</option><option>Correction required</option><option>Verified</option></select></label>
    <fieldset hidden disabled><label>Assign to<input name="owner" required maxlength="120"></label><label>Due date<input name="dueDate" type="date" min="${esc(r.date)}" value="${today()}" required></label></fieldset>
    <label>Verification evidence or corrective action<textarea name="note" maxlength="240" required></textarea></label>
    <p role="alert"></p><button>Save decision</button></form>`);
  const form=dialog.querySelector("form"),fields=form.querySelector("fieldset");
  form.elements.status.onchange=()=>fields.hidden=fields.disabled=form.elements.status.value!=="Correction required";
  form.onsubmit=async e=>{
    e.preventDefault();
    const button=form.querySelector("button");
    button.disabled=true;
    try{
      await api("/api/records/roundReviews","POST",{...Object.fromEntries(new FormData(form)),roundId:r.id,previousId:last?.id||null},farm,key,actor);
      dialog.close();
      await refresh({silent:true});
    }catch(error){form.querySelector("[role=alert]").textContent=error.message;button.disabled=false}
  };
}
