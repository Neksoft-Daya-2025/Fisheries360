"use strict";
let data = null,
  user = null,
  farms = [],
  users = [],
  portfolioRows = [],
  selectedFarm = null,
  requestPending = false,
  search = "",
  fromDate = "",
  toDate = "",
  pageNumber = 1,
  formPage = "",
  editingId = null,
  formMode = "view";
const pageSize = 20;
const esc = (v) =>
  String(v ?? "").replace(
    /[&<>"']/g,
    (c) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[
        c
      ],
  );
const num = (v) =>
  Number(v || 0).toLocaleString("en-IN", { maximumFractionDigits: 2 });
const today = () => {
  const d = new Date();
  return [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, "0"),
    String(d.getDate()).padStart(2, "0"),
  ].join("-");
};
const badge = (text, type = "") =>
  `<span class="badge ${type}">${esc(text)}</span>`;
function uiIcon(name = "grid") {
  const paths = {
    bell:'<path d="M5 10a7 7 0 0 1 14 0v4l2 4H3l2-4zM10 21h4"/>',
    signal:'<circle cx="12" cy="12" r="2"/><path d="M8 7a6.5 6.5 0 0 0 0 10M16 7a6.5 6.5 0 0 1 0 10M5 4a10.5 10.5 0 0 0 0 16M19 4a10.5 10.5 0 0 1 0 16"/>',
    checklist:'<path d="m3 6 2 2 4-4m-6 9 2 2 4-4m-6 9 2 2 4-4M13 6h8m-8 7h8m-8 7h8"/>',
    bank:'<path d="m2 9 10-6 10 6H2Zm3 3v6m7-6v6m7-6v6M2 21h20"/>',
    download:'<path d="M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"/>',
    refresh:'<path d="M20 7a8 8 0 1 0 1 7M20 3v5h-5"/>',
    plus:'<path d="M12 5v14M5 12h14"/>',
    grid:'<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
    water:'<path d="M12 3C9 7 5 11 5 15a7 7 0 0 0 14 0c0-4-4-8-7-12Z"/><path d="M8 16a4 4 0 0 0 4 3"/>',
    fish:'<path d="M3 12c4-7 10-7 15 0-5 7-11 7-15 0Z"/><path d="m18 12 4-5v10l-4-5ZM10 7c2 3 2 7 0 10"/><circle cx="6.5" cy="11" r=".7"/>',
    weather:'<path d="M8 17a4 4 0 1 1 2-7 5 5 0 0 1 9 3 3 3 0 0 1-1 6H8"/><path d="M5 3v2M1 7l2 1M9 4l1-2"/>',
    chart:'<path d="M4 3v17h17M8 15v-4M13 15V7M18 15V4"/>',
    users:'<circle cx="9" cy="8" r="3"/><path d="M3 21v-2a6 6 0 0 1 12 0v2M16 5a3 3 0 0 1 0 6M18 15a5 5 0 0 1 3 4v2"/>',
    shield:'<path d="m12 3 8 3v6c0 5-8 9-8 9S4 17 4 12V6l8-3Z"/><path d="m8 12 3 3 5-6"/>',
    box:'<path d="m3 7 9-4 9 4v10l-9 4-9-4V7Zm0 0 9 4 9-4M12 11v10M7 5l10 4"/>',
    document:'<path d="M14 3H5v18h14V8l-5-5Z"/><path d="M14 3v5h5M8 12h8M8 16h5"/>',
    money:'<path d="M6 4h12M6 8h12M8 4c8 0 8 8 0 8H6l9 9"/>',
    menu:'<path d="M4 6h16M4 12h16M4 18h16"/>',
    trend:'<path d="m3 17 6-6 4 4 8-10M15 5h6v6"/>',
    settings:'<circle cx="12" cy="12" r="3"/><path d="m9 3-1 3-3 1-2 5 2 5 3 1 1 3h6l1-3 3-1 2-5-2-5-3-1-1-3H9Z"/>'
  };
  return `<svg class="ui-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${paths[name] || paths.grid}</svg>`;
}
function table(headers, rows) {
  const numeric = headers.map(h=>/amount|balance|weight|count|gross|unpaid|income|net|expenses|rate|price|quantity|biomass|kg|survival|debit|credit|total|paise/i.test(h));
  return `<div class="table-wrap" tabindex="0" role="region" aria-label="Scrollable data table"><table><thead><tr>${headers.map((h,n)=>`<th scope="col" class="${numeric[n]?'numeric':''}">${esc(h)}</th>`).join('')}</tr></thead><tbody>${rows.length?rows.map(r=>`<tr>${r.map((c,n)=>`<td data-heading="${esc(headers[n])}" class="${numeric[n]?'numeric':''}">${c}</td>`).join('')}</tr>`).join(''):`<tr><td colspan="${headers.length}" class="empty"><strong>No records to display</strong><span>Add a record or adjust the current filters.</span></td></tr>`}</tbody></table></div>`;
}

function toast(message) {
  const el = document.querySelector("#toast");
  el.textContent = message;
  el.style.display = "block";
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => (el.style.display = "none"), 5000);
}
const current = () => {
  const k = location.hash.slice(1).split("?")[0];
  return k === "reports" || definitions[k] ? k : "overview";
};
const canWrite = (k) => {
  if (["users", "farms"].includes(k)) return user?.role === "admin";
  if(k==="fieldRounds"&&!hasPermission("production.read"))return false;
  const resource = permissionResource[k];
  return !!resource && hasPermission(resource + ".create");
};
async function api(path, method = "GET", body, farm = selectedFarm, requestKey = formRequestKey, actor = user?.id) {
  const headers = { "Content-Type": "application/json" };
  if (method === "POST" && (path.startsWith("/api/records/") || path === "/api/onboarding/cycle") && requestKey)
    headers["Idempotency-Key"] = requestKey;
  if (actor && path.startsWith("/api/records/")) headers["X-Record-Actor"] = String(actor);
  if (farm) headers["X-Farm-Id"] = String(farm);
  const response = await fetch(path, {
    method,
    headers,
    credentials: "same-origin",
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  }).catch(error => {
    error.connectionFailed = true;
    throw error;
  });
  const value = await response.json().catch(() => ({}));
  if (!response.ok) {
    const error = new Error(
      value.error || `Request failed (${response.status}).`,
    );
    error.status = response.status;
    throw error;
  }
  return value;
}
function authScreen(setup = false, message = "") {
  if(centreWeather)resetCentre();
  document.querySelector("#field-sheet")?.close();
  fieldIdentity=null; reminderKey=""; accountData={profile:{},farms:[],history:[]}; teamData={invites:[],history:[]};
  stopWaterPreview();
  mfaEnrollment=null; mfaRecovery=[]; mfaStatus={};
  forecastKey=""; weatherSnapshot=null; weatherFarm=null; monitoringPond="";
  onboardingData={steps:[],currentStep:0,version:0};harvestRows=[];fishCycleDraft=null;
  document.querySelector("#record-dialog").close();
  document.querySelector("#fields").innerHTML="";
  user = null;
  data = null;
  document.querySelector("#app").innerHTML =
    `<main class="auth-page"><section class="auth-story"><div class="brand"><span class="brand-icon">${uiIcon("water")}</span><span>fisheries<b>360</b></span></div><div class="eyebrow">AQUACULTURE, CONNECTED</div><h1>Every farm.<br>One clear view.</h1><p>From the first stocking to the final harvest.<br>Operations, people and accounts in one workspace.</p><div class="auth-pills"><span>Multi-farm</span><span>Water & fish monitoring</span><span>INR accounting</span></div></section><section class="auth-panel"><div class="eyebrow">FISHERIES 360 ERP</div><h2>${setup ? "Set up your administrator" : "Welcome back"}</h2><p class="subtitle">${setup ? "Create the first account. Your first farm contains clearly identified legacy demo records." : "Sign in to your assigned farm workspaces."}</p><form id="auth-form"><label for="username">Username</label><input id="username" name="name" required maxlength="120" autocomplete="username"><label for="password">Password</label><input id="password" name="password" type="password" required ${setup ? 'minlength="12"' : ""} maxlength="128" autocomplete="${setup ? "new-password" : "current-password"}">${setup ? "" : '<label for="auth-code">Authenticator or recovery code (if enabled)</label><input id="auth-code" name="code" maxlength="64" autocomplete="one-time-code">'}<p id="auth-error" role="alert">${esc(message)}</p><button class="primary" type="submit">${setup ? "Create administrator" : "Sign in"} →</button></form><div id="sso-login"></div><p class="chart-caption">Local workspace · No public sign-up · Farm access is managed by your administrator.</p></section></main>`;
  document.querySelector("#auth-form").onsubmit = async (e) => {
    e.preventDefault();
    const submit = e.target.querySelector("button");
    submit.disabled = true;
    try {
      const payload = Object.fromEntries(new FormData(e.target));
      const result = await api(
        setup ? "/api/setup" : "/api/login",
        "POST",
        payload,
        null,
      );
      user = result.user;
      await loadWorkspace();
    } catch (error) {
      document.querySelector("#auth-error").textContent = error.message;
    } finally {
      submit.disabled = false;
    }
  };
}
async function initialize() {
  if(location.hash.startsWith("#join="))return acceptInvite();
  document.querySelector("#app").textContent = "Connecting to Fisheries 360…";
  try {
    const session = await api("/api/session");
    if (session.setupRequired) {
      authScreen(true);
      return;
    }
    user = session.user;
    await loadWorkspace();
  } catch (error) {
    if (error.status === 401) {
      authScreen();
      return;
    }
    document.querySelector("#app").innerHTML =
      '<main><h1>Unable to connect to Fisheries 360</h1><p>Start the Rust application, then open http://127.0.0.1:3600.</p><p id="load-error"></p><button id="retry">Retry connection</button></main>';
    document.querySelector("#load-error").textContent = error.message;
    document.querySelector("#retry").onclick = initialize;
  }
}
async function loadWorkspace() {
  farms = await api("/api/farms");
  if (!farms.some((f) => f.id === selectedFarm)) selectedFarm = (farms.find(f=>f.demo)||farms[0])?.id;
  if (!selectedFarm)
    throw new Error(
      "No farms are assigned to your account. Contact your administrator.",
    );
  const linkedFarm=unitTarget()?.farm;
  if(farms.some(f=>f.id===linkedFarm))selectedFarm=linkedFarm;
  data = await api("/api/state");
  users = user.role === "admin" ? await api("/api/users") : [];
  portfolioRows = await api("/api/portfolio");
  await loadEnterprise();
  if(!data.demo && !(data.batches||[]).length && !location.hash && hasPermission("setup.create") && !onboardingData.dismissed && !onboardingData.tourCompleted) location.hash="#onboarding";
  render();
}
async function switchFarm(id) {
  if (requestPending) return;
  requestPending = true;
  const previous = selectedFarm;
  const previousData = data;
  try {
    const next = await api("/api/state", "GET", undefined, Number(id));
    selectedFarm = Number(id);
    data = next;
    await loadEnterprise();
    search = "";
    fromDate = "";
    toDate = "";
    pageNumber = 1;
    render();
  } catch (error) {
    selectedFarm = previous;
    data = previousData;
    render();
    toast(error.message);
    document.querySelector("#farm-select").value = String(previous);
  } finally {
    requestPending = false;
  }
}
// Navigation follows farm workflows. The original register keys and permissions stay authoritative.
const workspaceSections = [
  ["Daily work", [
    ["Farm overview","grid","overview"],
    ["Water quality","water","monitoring"],
    ["Fish health","fish","fishMonitoring"],
    ["Weather","weather","weather"],
    ["IoT command centre","signal","iot"],
    ["Tasks","checklist","tasks"],
    ["Approvals","document","documents"]
  ]],
  ["Farm operations", [
    ["Ponds & fish stock","fish","ponds batches speciesPlans samples mortality biosecurity"],
    ["Rounds & shifts","checklist","fieldRounds handover oversight"],
    ["Feed & treatments","box","feed treatments fishObservations"],
    ["Water & weather logs","water","readings incidents waterActions monitoringProfiles weatherReadings weatherSettings"],
    ["Sensors & gateways","signal","devices deviceProfiles sensorMappings calibrations"],
    ["Catch planning","trend","harvestPlanner harvests insights"],
    ["Stockroom","box","stockDesk inventory stockAdjustments"],
    ["Equipment","settings","assets serviceBoard maintenance depreciationSchedules depreciationEntries"]
  ]],
  ["Buying & selling", [
    ["Supplier relationships","users","supplierDesk"],
    ["Customer relationships","users","customerDesk"],
    ["Purchasing","box","suppliers purchaseRequisitions purchaseOrders goodsReceipts purchases payments supplierDebitNotes supplierRefunds"],
    ["Catch traceability","fish","catchDesk"],
    ["Sales & delivery","document","customers salesOrders salesReservations sales dispatches deliveries receipts"],
    ["Customer returns","refresh","customerCreditNotes customerRefunds returnsReport"]
  ]],
  ["Finance", [
    ["General ledger","money","accounts accountStatuses journal journalAdjustments periods reversals"],
    ["Expenses & funds","money","expenses funds"],
    ["Banking","bank","bankAccounts bankStatementImports bankStatements bankReconciliations bankStatementVoids bankReport"],
    ["Projects & budgets","chart","costCentres projects budgets budgetAmendments budgetReport costReport"],
    ["Fish costing","fish","biologicalPolicies batchCostAllocations harvestCostTransfers saleCostReleases biologicalReport"],
    ["Tax & withholding","document","legalEntities taxRules invoiceTaxes taxRemittances taxWorkbench taxReturnReviews"],
    ["Management reports","chart","reportDesk"],
    ["Financial reports","trend","reports financialStatements ageing"]
  ]],
  ["People", [
    ["Staff & leave","users","myWorkspace employees attendance leaveReview"],
    ["Payroll","money","payrollRuns payrollSettlements payrollRemittances payslips payroll payrollRuleSets payrollRules"]
  ]],
  ["Account", [["My account","users","myAccount"]]],
  ["Administration", [
    ["Account management","users","accountManagement users memberships roleMatrix"],
    ["Farms & setup","grid","onboarding farmProfiles farms portfolio"],

    ["Security & audit","shield","securityCenter securityEvents audit"]
  ]],
  ["Help", [
    ["Documentation","document","documentation"],
    ["Changelog","checklist","changelog"]
  ]]
];
const navigationGroups = workspaceSections.flatMap(([section, groups]) =>
  groups.map(([title, icon, routes]) => ({section, title, icon, keys:routes.split(" ")}))
);
const navigationIndex = new Map(navigationGroups.flatMap(group => group.keys.map(key => [key, group])));
const menuKeywords = {
  myAccount:"profile password settings photo appearance language notifications account security",
  accountManagement:"team invite login access users reset password devices",
  ponds:"pond tank cage unit layout qr label map",
  monitoring:"oxygen dissolved oxygen do ph ammonia turbidity temperature clarity water quality",
  fishMonitoring:"camera sonar fish count location tracking health",
  iot:"iot sensors gateway simulation simulator mqtt telemetry",
  samples:"growth weight sampling", feed:"feeding ration", weather:"rain forecast wind",
  documents:"approvals inbox", harvestPlanner:"yield forecast", inventory:"stock supplies",
  myWorkspace:"my wages payslip leave", onboarding:"getting started setup",
  documentation:"team guide terminology glossary definitions manual training",
  changelog:"release notes updates what’s new changes history"
};
function smartIcon(key) {
  const icons = {
    grid:"layout-dashboard", water:"droplet", fish:"fish", signal:"antenna",
    checklist:"checklist", document:"files", box:"box", settings:"settings",
    trend:"trending-up", refresh:"refresh", money:"currency-rupee", bank:"building-bank",
    chart:"chart-bar", users:"users", shield:"shield-lock"
  };
  return icons[key] ? `<i class="ti ti-${icons[key]}" aria-hidden="true"></i>` : uiIcon(key);
}
function nav(query = "") {
  const terms=query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const matches=(key,group="")=>{
    if(!canReadModule(key))return false;
    const name=key==="reports"?"Performance & reports":definitions[key]?.title||"";
    const words=[group,name,menuKeywords[key]||""].join(" ").toLowerCase();
    return terms.every(term=>words.includes(term));
  };
  const active=current();
  const link=(key,title,icon)=>`<a href="#${key}" class="sidebar-item ${active===key?'active':''}" ${active===key?'aria-current="page"':''}>${icon ? `<span class="nav-icon">${smartIcon(icon)}</span>` : ""}<span class="nav-text">${esc(title)}</span></a>`;
  const sections=workspaceSections.map(([section])=>{
    const groups=navigationGroups.filter(g=>g.section===section).map(group=>{
      const keys=group.keys.filter(k=>(definitions[k]||k==="overview"||k==="reports")&&matches(k,group.title+" "+section));
      if(!keys.length)return "";
      if(section==="Daily work"||section==="Help"||section==="Account")return link(keys[0],group.title,group.icon);
      const open=terms.length>0||keys.includes(active);
      return `<details class="nav-group" ${open?"open":""}><summary><span class="nav-icon">${smartIcon(group.icon)}</span><span>${esc(group.title)}</span></summary><div class="nav-children">${keys.map(k=>link(k,definitions[k]?.title||"Performance & reports")).join("")}</div></details>`;
    }).join("");
    return groups ? `<div class="nav-section"><div class="nav-label">${esc(section)}</div>${groups}</div>` : "";
  }).join("");
  // Keep future registers reachable until assigned to a workflow.
  const extra=Object.keys(definitions).filter(k=>!navigationIndex.has(k)&&matches(k));
  if(!sections&&!extra.length)return '<p class="menu-empty" role="status">No matching pages. Try a shorter search.</p>';
  return sections+(extra.length?`<div class="nav-label">Other tools</div>${extra.map(k=>link(k,definitions[k].title,"grid")).join("")}`:"");
}

function allRecords(k) {
  if (k === "ponds") return list(k);
  return k === "farms"
    ? farms
    : k === "users"
      ? users
      : k === "portfolio"
        ? portfolioRows
        : data?.[k] || [];
}
function filteredRecords(k) {
  return allRecords(k)
    .filter((r) => {
      const on = r.date || r.dueDate || r.at?.slice(0, 10) || "";
      return (
        (!fromDate || on >= fromDate) &&
        (!toDate || on <= toDate) &&
        (!search ||
          definitions[k].columns.some((c) =>
            String(valueFor(k, r, c))
              .toLowerCase()
              .includes(search),
          ))
      );
    })
    .slice()
    .reverse();
}
function registerSummary(k, rows) {
  const posted=rows.filter(r=>!r.reversed);
  const sum=key=>posted.reduce((n,r)=>n+Number(r[key]||0),0);
  const facts=[];
  if(k==="batches")facts.push(["Live fish",num(posted.reduce((n,r)=>n+liveCount(r),0))]);
  if(k==="ponds")facts.push(["Species",num(new Set(posted.map(r=>r.species).filter(Boolean)).size)]);
  if(k==="inventory")facts.push(["Below minimum",num(posted.filter(r=>r.quantity<r.minimum).length)]);
  if(k==="tasks"||k==="maintenance")facts.push(["Open",num(posted.filter(r=>r.status!=="Completed").length)]);
  if(k==="sales"||k==="purchases")facts.push(["Outstanding",money(posted.reduce((n,r)=>n+outstanding(k,r),0))]);
  if(k==="harvests")facts.push(["Harvested",num(sum("weight"))+" kg"]);
  if(k==="feed")facts.push(["Feed used",num(sum("quantity"))+" kg"]);
  if(k==="mortality")facts.push(["Recorded losses",num(sum("count"))]);
  if(k==="payrollRuns")facts.push(["Net wages",money(sum("netPaise"))]);
  if(["expenses","payments","receipts","sales","purchases","invoiceTaxes"].includes(k))facts.push(["Posted amount",money(sum("amountPaise"))]);
  return `<div class="register-summary" role="status"><strong>${num(rows.length)} ${search||fromDate||toDate?"matching ":""}${rows.length===1?"record":"records"}</strong>${facts.map(([label,value])=>`<span>${label} <b>${esc(value)}</b></span>`).join("")}</div>`;
}
function register(k) {
  if (!canReadModule(k))
    return '<section class="panel"><h2>Access restricted</h2><p>Your farm role does not grant this register.</p></section>';
  if (["farms", "users"].includes(k) && user.role !== "admin")
    return '<section class="panel"><h2>Administrator access required</h2></section>';
  const dated=definitions[k].fields?.some(f=>["date","dueDate"].includes(f.key))||
    allRecords(k).some(r=>r.date||r.dueDate||r.at);
  return `<section class="panel card register-panel"><div class="toolbar register-tools"><input id="search" type="search" maxlength="120" placeholder="Search ${esc(definitions[k].title.toLowerCase())}…" aria-label="Search register" value="${esc(search)}"><div class="date-filters" ${dated?"":"hidden"}><label>From <input id="from-date" type="date" value="${fromDate}"></label><label>To <input id="to-date" type="date" value="${toDate}"></label></div><button type="button" id="clear-register" hidden>Clear filters</button></div><div id="register-results"></div></section>`;
}
function updateResults() {
  const k = current();
  if (definitions[k]?.control || !canReadModule(k)) return;
  const target = document.querySelector("#register-results");
  if (!target) return;
  const rows = filteredRecords(k);
  const clear=document.querySelector("#clear-register");
  if(clear){
    clear.hidden=!(search||fromDate||toDate);
    clear.onclick=()=>{
      search=fromDate=toDate="";
      pageNumber=1;
      for(const id of ["search","from-date","to-date"])document.querySelector("#"+id).value="";
      updateResults();
      document.querySelector("#search").focus();
    };
  }
  const max = Math.max(1, Math.ceil(rows.length / pageSize));
  pageNumber = Math.min(pageNumber, max);
  target.innerHTML =
    registerSummary(k, rows) + rowsTable(
      k,
      rows.slice((pageNumber - 1) * pageSize, pageNumber * pageSize),
      definitions[k].columns,
    ) +
    `<div class="pagination"><span>${rows.length} records · page ${pageNumber} of ${max}</span><div><button id="previous" ${pageNumber === 1 ? "disabled" : ""}>← Previous</button><button id="next" ${pageNumber === max ? "disabled" : ""}>Next →</button></div></div>`;
  const wrap=target.querySelector(".table-wrap");
  const summary=target.querySelector(".register-summary");
  if(wrap && summary && typeof ResizeObserver!=="undefined"){
    summary.insertAdjacentHTML("beforeend",'<span class="column-controls" hidden><button type="button" aria-label="Scroll to previous columns">←</button> Columns <button type="button" aria-label="Scroll to next columns">→</button></span>');
    const controls=summary.querySelector(".column-controls");
    const [back,next]=controls.querySelectorAll("button");
    const sync=()=>{
      const limit=wrap.scrollWidth-wrap.clientWidth;
      controls.hidden=limit<2;
      back.disabled=wrap.scrollLeft<1;
      next.disabled=wrap.scrollLeft>=limit-1;
    };
    back.onclick=()=>wrap.scrollBy({left:-wrap.clientWidth*.65});
    next.onclick=()=>wrap.scrollBy({left:wrap.clientWidth*.65});
    wrap.onscroll=sync;
    const observer=new ResizeObserver(()=>wrap.isConnected?sync():observer.disconnect());
    observer.observe(wrap);
    sync();
  }
  document.querySelector("#previous").onclick = () => {
    pageNumber--;
    updateResults();
  };
  document.querySelector("#next").onclick = () => {
    pageNumber++;
    updateResults();
  };
  document
    .querySelectorAll("[data-view]")
    .forEach((b) => (b.onclick = () => viewRecord(k, b.dataset.view)));
  document
    .querySelectorAll("[data-access]")
    .forEach((b) => (b.onclick = () => changeAccess(Number(b.dataset.access))));
  document
    .querySelectorAll("[data-edit]")
    .forEach((b) => (b.onclick = () => openForm(k, b.dataset.edit)));
  document
    .querySelectorAll("[data-status]")
    .forEach((b) => (b.onclick = () => changeStatus(k, b.dataset.status)));
  document.querySelectorAll("[data-device-key]").forEach((b) => {
    b.onclick = () => provisionDevice(b.dataset.deviceKey);
  });
}
function render() {
  if (!data || !user) return;
  const extrasOpen = document.querySelector("#overview-tools")?.dataset.farm === selectedFarm &&
    document.querySelector("#overview-tools")?.open;
  const railPosition=document.querySelector(".farm-home .unit-grid")?.scrollLeft||0;
  const k = current(),
    def = definitions[k],
    farm = farms.find((f) => f.id === selectedFarm),
    admin = user.role === "admin";
  const title =
    k === "overview"
      ? "Farm overview"
      : k === "reports"
        ? "Performance & reports"
        : def.title;
  document.querySelector("#app").innerHTML =
    `<div class="shell"><button class="skip-link" id="skip-content" type="button">Skip to main content</button><aside class="sidebar" id="workspace-sidebar"><div class="sidebar-heading sidebar-brand sidebar-logo"><a class="brand" href="#overview" aria-label="Fisheries 360 overview"><span class="brand-icon">${smartIcon("fish")}</span><span>Fisheries<b>360</b></span></a><button id="toggle-nav" class="nav-toggle" type="button" aria-label="Toggle workspace navigation" aria-controls="workspace-navigation" aria-expanded="false">${uiIcon("menu")}</button></div><div class="sidebar-live"><strong>${data.demo ? "DEMO WORKSPACE" : "FARM WORKSPACE"}</strong><span>${num(list("ponds").length)} units</span></div><nav class="sidebar-menu" id="workspace-navigation" aria-label="Workspace navigation"><div class="menu-filter"><i class="ti ti-search" aria-hidden="true"></i><input id="menu-search" type="search" aria-label="Find a workspace page" aria-controls="menu-results" placeholder="Find a page…" autocomplete="off"></div><div id="menu-results">${nav()}</div></nav><div class="sidebar-bottom"><span class="connection">${esc(data.access?.role || user.role)} · INR (₹)</span></div></aside><div class="workspace page-wrapper"><header class="header"><div class="breadcrumb"><a href="#overview" aria-label="Farm overview"><i class="ti ti-smart-home" aria-hidden="true"></i></a><span aria-hidden="true">/</span>${esc(navigationIndex.get(k)?.section === "Daily work" ? "Daily work" : navigationIndex.get(k)?.title || def?.group || "Workspace")}<span aria-hidden="true"> / </span><strong>${esc(title)}</strong></div><div class="header-right"><label class="farm-picker"><span>FARM</span><select id="farm-select" aria-label="Select farm">${farms.map((f) => `<option value="${f.id}" ${f.id === selectedFarm ? "selected" : ""}>${esc(f.name)}</option>`).join("")}</select></label>${accountMenu()}<button id="logout" class="text-button">Sign out</button></div></header><button id="field-sync" hidden></button><main id="workspace-content" class="${k==="overview"?"farm-home":"module-page"}" tabindex="-1">${data.demo ? '<div class="demo-notice" role="status"><strong>DEMONSTRATION WORKSPACE</strong><span>Sample records and simulated readings. Live forecasts are labelled.</span></div>' : ""}<div class="page-head page-header"><div>${k==="overview"?"":`<div class="module-context">${uiIcon(navigationIndex.get(k)?.icon||"grid")}${esc(navigationIndex.get(k)?.section||def?.group||"Workspace")} <span aria-hidden="true">/</span> ${esc(farm?.name)}</div>`}<h1>${esc(title)}</h1><p class="subtitle">${def?.description || (k==="reports" ? "Review income, expenses, balances and production for the selected farm." : "Review pond conditions, growth and catch plans.")}</p></div><div class="actions">${k==="overview" && canReadModule("harvestPlanner") ? '<a class="btn harvest-shortcut" href="#harvestPlanner"><i class="ti ti-calendar-stats" aria-hidden="true"></i>Catch planner</a>' : ""}${def && !def.control && canReadModule(k) && canExport(k) ? `<button class="btn" id="export">${uiIcon("download")}Export CSV</button>` : `<button class="btn" id="refresh">${uiIcon("refresh")}Refresh</button>`}${def?.fields && canReadModule(k) && canWrite(k) ? `<button class="primary btn" id="add">${uiIcon("plus")}${k==="ponds"?"Add unit":"Add record"}</button>` : ""}${k === "reports" && canBackupFarm() ? `<button id="backup">${uiIcon("download")}Farm backup</button>` : ""}</div></div>${k==="ponds"&&canReadModule(k)?farmBoard(true):""}${!canReadModule(k) ? '<section class="panel"><h2>Access restricted</h2></section>' : def?.control ? enterpriseContent(k) : k === "overview" ? dashboard() : k === "reports" ? reports() : register(k)}<div class="footer-note"><span>Fisheries 360 · ${esc(farm?.name)} · INR</span><span>Local workspace · Data sources labelled</span></div></main></div>${fieldDock(k)}</div>`;
  // Contextual shortcuts must follow the same farm permissions as the sidebar.
  document.querySelectorAll('main a[href^="#"]').forEach(link => {
    if (link.hash && !canReadModule(link.hash.slice(1))) link.remove();
  });
  const menuSearch=document.querySelector("#menu-search");
  const menuResults=document.querySelector("#menu-results");
  menuSearch.oninput=()=>{menuResults.innerHTML=nav(menuSearch.value)};
  menuSearch.onkeydown=e=>{
    if(e.key==="Escape"&&menuSearch.value){
      e.preventDefault();
      menuSearch.value="";
      menuSearch.oninput();
    }else if(e.key==="Enter"&&menuSearch.value.trim()){
      e.preventDefault();
      menuResults.querySelector("a")?.click();
    }
  };
  document.querySelector("#skip-content").onclick=()=>document.querySelector("#workspace-content").focus();
  const sidebar=document.querySelector("#workspace-sidebar");
  const toggle=document.querySelector("#toggle-nav");
  const revealCurrent=()=>{
    const navigation=document.querySelector("#workspace-navigation");
    const link=menuResults.querySelector('[aria-current="page"]');
    if(!link?.getBoundingClientRect || !navigation.clientHeight)return;
    const bounds=navigation.getBoundingClientRect(), pos=link.getBoundingClientRect();
    if(pos.bottom>bounds.bottom || pos.top<bounds.top+60)
      navigation.scrollTop+=Math.max(
        (link.closest("details")||link).getBoundingClientRect().top-bounds.top-66,
        pos.bottom-bounds.bottom+12
      );
  };
  revealCurrent();
  sidebar.onkeydown=e=>{
    if(e.key==="Escape"&&!e.defaultPrevented&&sidebar.classList.contains("nav-open")){
      toggle.click();
      toggle.focus();
    }
  };
  sidebar.querySelector(".sidebar-logo a")?.addEventListener("click", () => {
    if (sidebar.classList.contains("nav-open")) toggle.click();
  });
  menuResults.onclick=e=>{
    const link=e.target.closest("a");
    if(link&&sidebar.classList.contains("nav-open")){
      toggle.click();
      if(link.hash==="#"+current())toggle.focus();
    }
  };
  toggle.onclick=()=>{
    const open=document.querySelector("#workspace-sidebar").classList.toggle("nav-open");
    toggle.setAttribute("aria-expanded",String(open));
    if(open)revealCurrent();
  };
  document.querySelector("#farm-select").onchange = (e) =>
    switchFarm(e.target.value);
  document.querySelector("#logout").onclick = async () => {
    if (requestPending) return;
    try {
      await api("/api/logout", "POST", {});
      authScreen();
    } catch (error) {
      toast(error.message);
    }
  };
  document.querySelector("#add")?.addEventListener("click", () => openForm(k));
  document.querySelector("#export")?.addEventListener("click", exportCSV);
  document.querySelector("#refresh")?.addEventListener("click", refresh);
  document.querySelector("#backup")?.addEventListener("click", downloadBackup);
  for (const [selector, key] of [
    ["#search", "search"],
    ["#from-date", "from"],
    ["#to-date", "to"],
  ])
    document.querySelector(selector)?.addEventListener("input", (e) => {
      if (key === "search") search = e.target.value.toLowerCase();
      else if (key === "from") fromDate = e.target.value;
      else toDate = e.target.value;
      pageNumber = 1;
      updateResults();
    });
  updateResults();
  bindEnterprise();
  bindAccounts(k);
  bindCommerce();
  bindManagement();
  bindFinance();
  bindMonitoring();
  bindIot();
  bindWaterPreview();
  bindField();
  bindFarmBoard(k);
  bindInsights(k);
  bindRounds(k);
  bindSupply(k);
  bindCare(k);
  bindBusinessDesk(k);
  const toolsPanel = document.querySelector("#overview-tools");
  if (toolsPanel && extrasOpen) toolsPanel.open = true;
  const rail=document.querySelector(".farm-home .unit-grid");
  if(rail&&railPosition)rail.scrollLeft=railPosition;
  bindOnboarding();
  if(k==="documentation"||k==="changelog")bindTeamHelp(k);
}
function selectable(source, k) {
  let rows = list(source);
  if(!editingId&&["costCentres","projects"].includes(source))rows=rows.filter(r=>r.status==="Active");
  if (source === "purchaseOrders" && k !== "purchases")
    rows = rows.filter(
      (r) =>
        orderRemaining(r,"purchaseOrders") >
        0,
    );
  if(source==="goodsReceipts")rows=rows.filter(r=>receiptUninvoiced(r)>0);
  if(source==="purchaseRequisitions")rows=rows.filter(r=>Number(r.quantity)-sumBy("purchaseOrders","requisitionId",r.id,"quantity")>0);
  if (source === "salesOrders")
    rows = rows.filter(
      (r) => orderRemaining(r,"salesOrders") > 0,
    );
  if(source==="accounts"&&["journalAdjustments"].includes(k))rows=rows.filter(a=>a.active);
  if(source==="accounts"&&k==="accountStatuses")rows=rows.filter(a=>!a.system);
  if(source==="bankStatements")rows=rows.filter(s=>!list("bankReconciliations").some(m=>m.statementId===s.id));
  if(source==="journal")rows=rows.filter(j=>j.account?.startsWith("Bank / ")&&!list("bankReconciliations").some(m=>m.journalLineId===j.id));
  if (source === "batches")
    rows = rows.filter((b) => !b.closed && liveCount(b) > 0);
  if (source === "inventory" && k === "feed")
    rows = rows.filter((i) => i.category === "Feed" && i.unit === "kg");
  if (source === "purchases" && k === "payments")
    rows = rows.filter((r) => outstanding("purchases", r) > 0);
  if(source==="sales"&&k==="dispatches")rows=rows.filter(r=>Number(r.weight)-sumBy("dispatches","saleId",r.id,"weight")-sumBy("customerCreditNotes","saleId",r.id,"weight")>0);
  if(source==="dispatches")rows=rows.filter(r=>Number(r.weight)-sumBy("deliveries","dispatchId",r.id,"weight")>0);
  if (source === "sales" && k === "receipts")
    rows = rows.filter((r) => outstanding("sales", r) > 0);
  if (source === "harvests")
    rows = rows.filter(
      (r) => r.weight - sumBy("sales", "harvestId", r.id, "weight") > 0,
    );
  return rows;
}
function openForm(k, id = null) {
  if (requestPending) return;
  formMode = "edit";
  resetEnterpriseForm();
  const def = definitions[k];
  formPage = k;
  editingId = id;
  const editing = id
    ? allRecords(k).find((r) => String(r.id) === String(id))
    : null;
  document.querySelector("#dialog-title").textContent =
    (editing ? "Edit " : "Add ") + def.title.toLowerCase();
  document.querySelector("#form-error").textContent = "";
  document.querySelector("#submit-record").hidden = false;
  document.querySelector("#submit-record").disabled = false;
  document.querySelector("#submit-record").textContent = "Save record";
  document.querySelector("#fields").innerHTML =
    def.fields
      .map((f) => {
        const sections = k === "readings" ? {temperature:"Core water conditions",turbidity:"Clarity & transparency",ammonia:"Nutrients",salinity:"Minerals & dissolved solids",orp:"System readings",note:"Sampling context"} : k === "monitoringProfiles" ? {temperatureMin:"Temperature & oxygen",phMin:"Acidity & water clarity",ammoniaMin:"Nutrients",salinityMin:"Minerals",orpMin:"System limits"} : {};
        const label = `${sections[f.key] ? `<h3 class="form-section">${esc(sections[f.key])}</h3>` : ""}<label for="f-${f.key}">${esc(f.label)}${!f.optional && !(editing && f.type === "password") ? '<span class="required-mark" aria-hidden="true">*</span>' : ""}</label>`;
        if (f.type === "farms")
          return (
            label +
            `<select id="f-${f.key}" name="${f.key}" multiple required>${farms.map((r) => `<option value="${r.id}" ${r.id === selectedFarm ? "selected" : ""}>${esc(r.name)}</option>`).join("")}</select><small>Choose one or more farms. On desktop, hold Ctrl or Command to select several.</small>`
          );
        if (f.type === "relation") {
          const rows = selectable(f.source, k);
          return (
            label +
            `<select id="f-${f.key}" name="${f.key}" ${f.optional?"":"required"}><option value="">${f.optional ? (f.source === "bankAccounts" ? "Cash / bank (unallocated)" : "Not assigned (optional)") : rows.length ? "Select a record" : "Add " + definitions[f.source].title.toLowerCase() + " first"}</option>${rows.map((r) => `<option value="${esc(r.id)}">${esc(referenceName(f.source, r.id))}${f.source === "inventory" ? " · " + num(r.quantity) + " " + esc(r.unit) : f.source === "purchases" || f.source === "sales" ? " · outstanding " + money(outstanding(f.source, r)) : ""}</option>`).join("")}</select>`
          );
        }
        if (f.type === "select")
          return (
            label +
            `<select id="f-${f.key}" name="${f.key}" ${(k==="fieldRounds"||f.key==="unitType")?'required><option value="">Choose…</option>':'>'}${f.source.map((v) => `<option>${esc(v)}</option>`).join("")}</select>`
          );
        return (
          label +
          `<input id="f-${f.key}" name="${f.key}" type="${f.type === "integer" ? "number" : f.type}" ${f.type === "date" ? `value="${today()}"` : ""} ${["number", "integer"].includes(f.type) ? `min="${f.min ?? 0}" max="${f.max ?? 1000000000}" step="${f.step ?? (f.type === "integer" ? "1" : "0.01")}"` : ""} ${f.type === "password" ? 'minlength="12" maxlength="128" autocomplete="new-password"' : 'maxlength="240"'} ${f.optional?"":"required"}>`
        );
      })
      .join("") + payrollFormExtras(k) +
    ([
      "sales",
      "purchases",
      "expenses",
      "payroll",
      "assets",
      "payments",
      "receipts",
      "feed",
      "treatments",
      "funds",
      "inventory",
    ].includes(k)
      ? '<p class="form-note">Financial entries are saved as drafts and require independent approval before posting. Operational consumption is posted immediately. Check quantities and dates before saving.</p>'
      : "");
  if(k==="users"&&!editing)document.querySelector("#f-role").value="viewer";
  if (editing) {
    for (const f of def.fields) {
      const input = document.querySelector("#f-" + f.key);
      if (f.type === "farms") {
        for (const o of input.options)
          o.selected = editing.farms.includes(Number(o.value));
      } else if (f.type === "password") {
        input.required = false;
        input.minLength = 0;
        input.placeholder = "Leave empty to keep current password";
      } else
        input.value =
          f.key === "unitType" ? editing.unitType||"" : f.key === "dailyRate"
            ? Number(editing.dailyRatePaise) / 100
            : (editing[f.key] ?? "");
    }
  }
  if (!editingId && (controlledKinds.includes(k) || k === "inventory")) {
    document.querySelector("#submit-record").textContent =
      "Save draft for approval";
  }
  bindOrderForm(k);
  bindBankMatch(k);
  bindDimensionForm();
  bindPayrollForm(k);
  bindPostedSource(k);
  document.querySelector("#record-dialog").showModal();
}
async function submitRecord(e) {
  e.preventDefault();
  if (formMode === "enterprise") return enterpriseModalSubmit(e);
  if (requestPending || formMode !== "edit") return;
  const form = e.target,
    record = Object.fromEntries(new FormData(form));
  for (const key in record)
    if (key !== "password" && typeof record[key] === "string") record[key] = record[key].trim();
  for (const f of definitions[formPage].fields) {
    if (["number", "integer"].includes(f.type))
      record[f.key] = f.optional && record[f.key] === "" ? null : Number(record[f.key]);
    if (f.type === "datetime-local" && record[f.key]) { record[f.key]=new Date(record[f.key]).toISOString(); if(f.key==="measuredAt")record.date=record[f.key].slice(0,10); }
    if (f.type === "farms")
      record.farms = Array.from(
        form.querySelector('[name="farms"]').selectedOptions,
        (o) => Number(o.value),
      );
  }
  if(formPage==="stockAdjustments"){
    const countId=editingDocument?.payload?.countId||form.querySelector("#f-itemId")?.dataset.countId;
    if(countId)record.countId=countId;
  }
  requestPending = true;
  const submit = document.querySelector("#submit-record");
  submit.disabled = true;
  let drafted = false;
  try {
    if (editingDocument) {
      await api("/api/documents/" + editingDocument.id + "/edit", "POST", {
        expectedVersion: editingDocument.version,
        payload: record,
      });
      drafted = true;
    } else if (!editingId && isControlled(formPage, record)) {
      await api("/api/documents", "POST", {
        kind: formPage,
        payload: record,
        idempotencyKey: formRequestKey,
      });
      drafted = true;
    } else if (formPage === "farms") {
      const f = await api(
        "/api/farms" + (editingId ? "/" + editingId : ""),
        editingId ? "PATCH" : "POST",
        record,
      );
      farms = await api("/api/farms");
      const next = await api("/api/state", "GET", undefined, f.id);
      selectedFarm = f.id;
      data = next;
    } else if (formPage === "users") {
      const updated = await api(
        "/api/users" + (editingId ? "/" + editingId : ""),
        editingId ? "PATCH" : "POST",
        record,
      );
      if (Number(editingId) === user.id) {
        if (record.password) {
          document.querySelector("#record-dialog").close();
          authScreen(
            false,
            "Password changed. Sign in with your new password.",
          );
          return;
        }
        user = updated;
      }
      users = await api("/api/users");
    } else {
      if (editingId)
        record.expectedVersion = allRecords(formPage).find(
          (r) => String(r.id) === String(editingId),
        )?.version;
      data = await api(
        "/api/records/" +
          formPage +
          (editingId ? "/" + encodeURIComponent(editingId) : ""),
        editingId ? "PATCH" : "POST",
        record,
      );
    }
    if (drafted) {
      documentPage = 1;
      documentStatus = "";
      data = await api("/api/state");
      await loadEnterprise();
    }
    document.querySelector("#record-dialog").close();
    render();
    if (drafted) {
      location.hash = "#documents";
    }
    toast(
      drafted
        ? "Draft saved. Submit it for independent approval."
        : "Record saved successfully.",
    );
  } catch (error) {
    if (!editingId && !editingDocument && error.connectionFailed && fieldChoices().includes(formPage)) {
      try {
        savePending(formPage,record);
        document.querySelector("#record-dialog").close();
        toast("Saved on this device. Pending server sync.");
      } catch {
        document.querySelector("#form-error").textContent="Unable to save on this device. Keep this form open and retry online.";
      }
      return;
    }
    document.querySelector("#form-error").textContent = error.message;
    if (error.status === 401)
      toast("Your session expired. Sign in again after closing the form.");
  } finally {
    requestPending = false;
    submit.disabled = false;
  }
}
async function changeAccess(id) {
  if (requestPending) return;
  requestPending = true;
  try {
    await api("/api/users/" + id, "PATCH", {
      disabled: !users.find((u) => u.id === id).disabled,
    });
    users = await api("/api/users");
    render();
    toast("User access updated.");
  } catch (error) {
    toast(error.message);
  } finally {
    requestPending = false;
  }
}
async function changeStatus(k, id) {
  if (requestPending) return;
  const record = list(k).find((r) => r.id === id);
  requestPending = true;
  try {
    data = await api(
      "/api/records/" + k + "/" + encodeURIComponent(id),
      "PATCH",
      {
        status: record.status === "Completed" ? "Pending" : "Completed",
        expectedVersion: record.version,
      },
    );
    render();
    toast("Status updated.");
  } catch (error) {
    toast(error.message);
  } finally {
    requestPending = false;
  }
}
function waterReadingGrid(record, fields) {
  const summary = new Set(["pondId", "date", "measuredAt", "source", "note"]);
  const metrics = waterMetrics.filter(([key]) => record[key] != null && record[key] !== "");
  const details = fields.filter(key => !summary.has(key) && !waterMetrics.some(([metric]) => metric === key));
  const rows = metrics.map(([key, label, unit]) =>
    `<tr><th scope="row">${esc(label)}</th><td>${esc(record[key])}</td><td>${key === "ph" ? "—" : esc(unit)}</td></tr>`
  ).join("");
  const timestamp = record.measuredAt ? readingTime(record.measuredAt) : record.date;
  return `<div class="water-record">
    <div class="water-record-meta">
      <strong>${esc(valueFor("readings", record, "pondId"))}</strong>
      <span title="${esc(record.measuredAt || "")}">${esc(timestamp || "Time unavailable")}</span>
      ${record.source ? `<small>${esc(record.source)}</small>` : ""}
    </div>
    <div class="water-record-scroll" tabindex="0" role="region" aria-label="Water measurements">
      <table aria-label="Water quality readings">
        <thead><tr><th scope="col">Parameter</th><th scope="col">Reading</th><th scope="col">Unit</th></tr></thead>
        <tbody>${rows || '<tr><td colspan="3">No measurements recorded.</td></tr>'}</tbody>
      </table>
    </div>
    ${record.note ? `<p><strong>Notes</strong> ${esc(record.note)}</p>` : ""}
    <details><summary>Record details and IDs</summary>
      ${recordGrid("readings", record, [...(record.measuredAt ? ["date","measuredAt"] : []), ...details])}
    </details>
  </div>`;
}
function recordGrid(k, record, fields) {
  const rows = fields.map(key => {
    const value = valueFor(k, record, key);
    const numeric = typeof record[key] === "number" && !key.endsWith("Id");
    return `<tr><th scope="row">${esc(columnLabel(key))}</th><td class="${numeric ? "grid-number" : ""}">${esc(value ?? "—")}</td></tr>`;
  });
  const wide = k !== "readings" && rows.length > 6;
  const header = '<th scope="col">Field</th><th scope="col">Value</th>';
  return `<div class="record-grid${wide ? " record-grid-wide" : ""}" role="region" aria-labelledby="dialog-title" tabindex="0">
    <table aria-labelledby="dialog-title">
      <thead><tr>${header}${wide ? '<th aria-hidden="true">Field</th><th aria-hidden="true">Value</th>' : ""}</tr></thead>
      <tbody>${rows.join("")}</tbody>
    </table>
  </div>`;
}
function viewRecord(k, id) {
  formMode = "view";
  const r = allRecords(k).find((r) => String(r.id) === id);
  if (!r) return;
  document.querySelector("#dialog-title").textContent =
    definitions[k].title + " · record";
  document.querySelector("#form-error").textContent = "";
  document.querySelector("#submit-record").hidden = true;
  const fields = [
    ...new Set([...definitions[k].columns, ...Object.keys(r)]),
  ].filter((c) => !["password","calculationSnapshot","ruleIds"].includes(c));
  document.querySelector("#fields").innerHTML =
    (k === "readings" ? waterReadingGrid(r, fields) : recordGrid(k, r, fields)) +
    (r.calculationSnapshot ? payrollCalculationPanel(r.calculationSnapshot) : "") +
    (["sales", "purchases"].includes(k) ? '<button type="button" id="print-record">Print record</button><p class="chart-caption">Operational record only; this is not a statutory tax invoice.</p>' : "");
  document
    .querySelector("#print-record")
    ?.addEventListener("click", () => window.print());
  document.querySelector("#record-dialog").showModal();
}
function download(content, type, name) {
  const url = URL.createObjectURL(new Blob([content], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
async function exportCSV() {
  const k = current(),
    def = definitions[k];
  if (!def) return;
  if (!canExport(k)) {
    toast("Export permission is required.");
    return;
  }
  const farm=selectedFarm, account=user;
  let exportRows=filteredRecords(k);
  try {
    if(permissionResource[k]){
      // The server stores relation IDs. Match its authorised export against the
      // displayed rows so searching by pond name or formatted value also works.
      const result=await api("/api/exports/"+k,"GET",undefined,farm);
      if(farm!==selectedFarm||account!==user||k!==current())return;
      const allowed=new Map(result.rows.map(r=>[String(r.id),r]));
      exportRows=exportRows.map(r=>allowed.get(String(r.id))).filter(Boolean);
    }
  } catch (error) {
    toast(error.message);
    return;
  }
  const cell = (v) =>
    '"' +
    String(v ?? "")
      .replace(/^[\s]*[=+@-]/, "'$&")
      .replace(/"/g, '""') +
    '"';
  const rows = [
    def.columns.map(columnLabel),
    ...exportRows.map((r) => def.columns.map((c) => valueFor(k, r, c))),
  ];
  download(
    "\uFEFF" + rows.map((r) => r.map(cell).join(",")).join("\r\n"),
    "text/csv;charset=utf-8",
    `fisheries360-farm-${selectedFarm}-${k}.csv`,
  );
  toast("Filtered register exported.");
}
async function downloadBackup() {
  try {
    const snapshot = await api("/api/backup");
    download(
      JSON.stringify(snapshot, null, 2),
      "application/json",
      `fisheries360-farm-${selectedFarm}-${today()}.json`,
    );
    toast(
      "Farm records exported. For a full system backup, stop the app and copy the SQLite database.",
    );
  } catch (error) {
    toast(error.message);
  }
}
async function refresh({ silent = false } = {}) {
  if (requestPending) return;
  requestPending = true;
  try {
    const session = await api("/api/session");
    if (session.user.role !== user.role || session.user.name !== user.name ||
        session.user.id !== user.id || JSON.stringify(session.user.farms) !== JSON.stringify(user.farms)) {
      user = session.user;
      await loadWorkspace();
      return;
    }
    if (user.role === "admin" && ["memberships", "users", "accountManagement"].includes(current()))
      users = await api("/api/users");
    data = await api("/api/state");
    if (["portfolio","insights"].includes(current())) portfolioRows = await api("/api/portfolio");
    await loadEnterprise();
    render();
    if (!silent) toast("Farm records refreshed.");
  } catch (error) {
    if (error.status === 401) authScreen(false, "Your session expired.");
    else toast(error.message);
  } finally {
    requestPending = false;
  }
}
document.querySelector("#close-dialog").onclick = () =>
  document.querySelector("#record-dialog").close();
document.querySelector("#record-form").onsubmit = submitRecord;
window.addEventListener("hashchange", () => {
  document.querySelector("#field-sheet")?.close();
  window.scrollTo?.(0,0);
  search = "";
  fromDate = "";
  toDate = "";
  pageNumber = 1;
  if (location.hash.startsWith("#join="))return location.reload();
  const linked=unitTarget();
  if(linked&&data&&linked.farm!==selectedFarm&&farms.some(f=>f.id===linked.farm))return switchFarm(linked.farm);
  if ((linked || current() === "portfolio") && user) refresh({silent:true});
  else render();
});
initialize();
async function provisionDevice(id) {
  if (requestPending) return;
  formMode = "view";
  requestPending = true;
  try {
    const issued = await api(
      "/api/device-keys/" + encodeURIComponent(id),
      "POST",
      {},
    );
    document.querySelector("#dialog-title").textContent =
      "Gateway access token";
    document.querySelector("#submit-record").hidden = true;
    document.querySelector("#form-error").textContent = "";
    document.querySelector("#fields").innerHTML =
      '<p>Save this token in your local sensor gateway. It is shown only now. Any previous token for this device has been revoked.</p><label for="gateway-token">Bearer token</label><input id="gateway-token" readonly><p>Endpoint: <code>http://127.0.0.1:3600/api/telemetry</code></p><p class="chart-caption">Configure the relay on your gateway. Physical sensor protocols require an adapter. See the setup guide for the JSON format.</p>';
    document.querySelector("#gateway-token").value = issued.token;
    document.querySelector("#record-dialog").showModal();
    data = await api("/api/state");
  } catch (error) {
    toast(error.message);
  } finally {
    requestPending = false;
  }
}
