"use strict";
const fieldKinds = {feed:"Feeding",mortality:"Mortality",samples:"Growth sample",readings:"Water test"};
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
    ${link("overview","grid","Home")}${link("ponds","fish","Farms")}
    ${fieldChoices().length?`<button id="field-add">${uiIcon("plus")}Add</button>`:""}
    ${alerts?`<button id="field-alerts">${uiIcon("bell")}Alerts${alerts.length?`<b>${alerts.length}</b>`:""}</button>`:""}
    <button id="field-menu">${uiIcon("menu")}More</button></nav>`;
}
function openQuickRecord(){
    const sheet=fieldSheet("Record activity",fieldChoices().map(k=>`<button data-kind="${k}">${uiIcon({feed:"box",mortality:"fish",samples:"trend",readings:"water"}[k])}${fieldKinds[k]}</button>`).join(""));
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
