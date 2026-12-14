const fs = require("node:fs");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const nodes = new Map();
function node(id) {
  if (!nodes.has(id))
    nodes.set(id, {
      innerHTML: "",
      textContent: "",
      value: "",
      hidden: false,
      disabled: false,
      style: {},
      options: [],
      selectedOptions: [],
      addEventListener() {},
      showModal() {
        this.open = true;
      },
      close() {
        this.open = false;
      },
      querySelector() {
        return node("#submit-record");
      },
    });
  return nodes.get(id);
}
const permanent = new Set([
  "#app",
  "#toast",
  "#record-dialog",
  "#record-form",
  "#fields",
  "#form-error",
  "#dialog-title",
  "#close-dialog",
  "#submit-record",
]);
function query(selector) {
  if (permanent.has(selector)) return node(selector);
  const id = selector.slice(1);
  const html = [
    node("#app").innerHTML,
    node("#fields").innerHTML,
    node("#register-results").innerHTML,
  ].join("");
  return html.includes(`id="${id}"`) ? node(selector) : null;
}
const seed = JSON.parse(fs.readFileSync("seed.json", "utf8"));
const registers = [
  "costCentres",
  "projects",
  "sensorMappings",
  "deviceProfiles",
  "ponds",
  "inventory",
  "feed",
  "tasks",
  "batches",
  "samples",
  "mortality",
  "readings",
  "treatments",
  "harvests",
  "suppliers",
  "customers",
  "purchases",
  "payments",
  "sales",
  "receipts",
  "expenses",
  "funds",
  "employees",
  "attendance",
  "payroll",
  "assets",
  "maintenance",
  "devices",
  "journal",
  "audit",
  "stockAdjustments",
  "farmProfiles","speciesPlans","monitoringProfiles","waterActions","fishObservations","calibrations","weatherSettings","weatherReadings","payrollRuns", "payrollSettlements", "payrollRemittances", "accounts","accountStatuses","journalAdjustments","bankAccounts","bankStatements","bankStatementImports","bankStatementVoids","bankReconciliations","depreciationSchedules","depreciationEntries","customerCreditNotes","supplierDebitNotes","customerRefunds","supplierRefunds",
  "reversals",
  "purchaseRequisitions",
  "goodsReceipts",
  "purchaseOrders",
  "salesOrders",
  "salesReservations","dispatches","deliveries",
  "budgets",
  "budgetAmendments",
];
function normalize(input) {
  const d = structuredClone(input);
  for (const k of registers) {
    d[k] ??= [];
    d[k].forEach((r, i) => {
      r.id ??= `${k}-${i}`;
      r.version ??= 1;
      if (k === "ponds") r.oxygenMin = 5;
      if (k === "inventory") r.valuePaise = 0;
      if (k === "feed" && !r.batchId) r.legacy = true;
    });
  }
  return d;
}
let documents = { 1: normalize(seed), 2: normalize({}) };
const assigned = [
  { id: 1, name: "Demo Farm", location: "Andhra Pradesh" },
  { id: 2, name: "East Farm", location: "Odisha" },
];
const account = { id: 1, name: "Admin", role: "admin", farms: [1, 2] };
let calls = [],
  failure = null,
  setup = false,
  counter = 0;
async function fetchMock(path, options) {
  calls.push({ path, options });
  if (path.startsWith("/api/documents?"))
    return {
      ok: true,
      status: 200,
      async json() {
        return [];
      },
    };
  const farm = Number(options.headers["X-Farm-Id"] || 1);
  if (failure && failure(path, options))
    return {
      ok: false,
      status: 503,
      async json() {
        return { error: "Storage unavailable" };
      },
    };
  let result;
  if (path === "/api/session")
    result = setup
      ? { setupRequired: true }
      : { setupRequired: false, user: account };
  else if (path === "/api/account") result={profile:{},farms:[],history:[]};
  else if (path === "/api/users/invitations") result={invites:[],history:[]};
  else if (path === "/api/farms") result = assigned;
  else if (path === "/api/users") result = [{ ...account, disabled: false }];
  else if (path === "/api/portfolio")
    result = assigned.map((f) => ({
      ...f,
      pondCount: documents[f.id].ponds.length,
    }));
  else if (path === "/api/documents" && options.method === "POST") {
    const v = JSON.parse(options.body);
    result = {
      id: "draft-test",
      status: "Draft",
      kind: v.kind,
      payload: v.payload,
      version: 1,
      makerId: 1,
    };
  } else if (
    [
      "/api/documents",
      "/api/sessions",
      "/api/periods",
      "/api/memberships",
    ].includes(path)
  )
    result = [];
  else if (path === "/api/onboarding/cycle") result={state:documents[farm],replayed:false};
  else if (path === "/api/onboarding") result={steps:[],currentStep:0,version:0,dismissed:true};
  else if (path === "/api/harvest-outlook") result=[];
  else if (path === "/api/sso/status") result={enabled:false};
  else if (path === "/api/employee/own") result={linked:false};
  else if (path === "/api/employee/leave") result=[];
  else if (path === "/api/mfa") result = {enabled:false,recoveryCodesRemaining:0};
  else if (path === "/api/roles") result = { roles: [], catalog: [] };
  else if (path === "/api/security-events")
    result = { events: [], chainValid: true, verifiedCount: 0 };
  else if (path.startsWith("/api/exports/")) {
    result = { rows: documents[farm][path.split("/")[3].split("?")[0]] };
  } else if (path === "/api/state") result = documents[farm];
  else if (path.startsWith("/api/device-keys/"))
    result = { token: "test-token-not-a-real-secret" };
  else if (path === "/api/logout") result = { ok: true };
  else if (path.startsWith("/api/records/")) {
    const [, , , kind, id] = path.split("/");
    const input = JSON.parse(options.body);
    if (options.method === "POST") {
      const record = {
        ...input,
        id: `new-${++counter}`,
        version: 1,
        createdAt: new Date().toISOString(),
      };
      if (kind === "ponds")
        Object.assign(record, { oxygen: null, ph: null, temp: null });
      documents[farm][kind].push(record);
    } else
      Object.assign(
        documents[farm][kind].find((r) => r.id === id),
        input,
      );
    result = documents[farm];
  } else throw Error("Unexpected API route " + path);
  return {
    ok: true,
    status: 200,
    async json() {
      return structuredClone(result);
    },
  };
}
const context = vm.createContext({
  console,
  crypto: require("node:crypto").webcrypto,
  Intl,
  Date,
  Map,
  Set,
  URL,
  URLSearchParams,
  Blob,
  location: { hash: "#overview" },
  navigator: { onLine:true },
  document: {
    addEventListener() {},
    getElementById(id) { return query("#"+id); },
    querySelector: query,
    querySelectorAll() {
      return [];
    },
    createElement() {
      return { click() {} };
    },
  },
  window: { addEventListener() {}, print() {} },
  fetch: fetchMock,
  setInterval() { return 1; },
  clearInterval() {},
  setTimeout() {
    return 1;
  },
  clearTimeout() {},
  FormData: class {
    constructor(form) {
      return Object.entries(form.values);
    }
  },
});
const run = (code) => vm.runInContext(code, context);
async function submit(values) {
  await node("#record-form").onsubmit({
    preventDefault() {},
    target: {
      values,
      querySelector() {
        return node("#submit-record");
      },
    },
  });
}
async function main() {
  run(fs.readFileSync("erp.js", "utf8"));
  run(fs.readFileSync("enterprise.js", "utf8"));
  run(fs.readFileSync("commerce.js", "utf8"));
  run(fs.readFileSync("finance.js", "utf8"));
  run(fs.readFileSync("monitoring.js", "utf8"));
  run(fs.readFileSync("onboarding.js", "utf8"));
  run(fs.readFileSync("management.js", "utf8"));
  run(fs.readFileSync("field.js","utf8"));
  run(fs.readFileSync("help.js","utf8"));
  run(fs.readFileSync("account.js","utf8"));
  run(fs.readFileSync("app.js", "utf8"));
  await new Promise(setImmediate);
  assert.match(node("#app").innerHTML, /Farm overview/);
  assert.equal(
    calls.find((c) => c.path === "/api/state").options.headers["X-Farm-Id"],
    "1",
  );
  const modules = run("Object.keys(definitions)");
  for(const route of ["documentation","changelog"]){
    assert(modules.includes(route));
    assert(run(`nav().includes('href="#${route}"')`));
  }
  assert.deepEqual(Array.from(run(`Object.values(teamGuide).flat()
    .map(entry=>entry[3]).filter(k=>!["overview","reports"].includes(k)&&!definitions[k])`)),[]);
  assert.ok(modules.length >= 29);
  for (const k of [...modules, "reports"]) {
    context.location.hash = "#" + k;
    run("render()");
    assert.match(node("#app").innerHTML, /Local workspace/);
    if(k==="documentation")assert.match(node("#app").innerHTML,/Feed conversion ratio/);
    if(k==="changelog")assert.match(node("#app").innerHTML,/Radar moved to Overview/);
    if (k !== "reports" && !run(`definitions["${k}"]?.control`))
      assert.match(node("#register-results").innerHTML, /<table>/);
  }
  // Exercise the guide filters with two representative groups in the mock DOM.
  const entries=[{textContent:"Dissolved oxygen (DO)"},{textContent:"Feed conversion ratio (FCR)"}];
  const groups=entries.map((entry,i)=>({
    dataset:{helpGroup:String(i)},
    querySelector:()=>({textContent:i?"Fish & feeding":"Water & weather"}),
    querySelectorAll:()=>[entry],
  }));
  context.location.hash="#documentation";
  const originalQuery=context.document.querySelectorAll;
  context.document.querySelectorAll=selector=>selector===".help-section"?groups:[];
  node("#help-query").focus=()=>{};
  run("render()");
  node("#help-query").value="fcr";
  node("#help-query").oninput();
  assert(groups[0].hidden && !groups[1].hidden && entries[1].open);
  node("#help-topic").value="0";
  node("#help-topic").onchange();
  assert.match(node("#help-count").textContent,/No matches/);
  node("#help-clear").onclick();
  assert(groups.every(g=>!g.hidden));
  context.document.querySelectorAll=originalQuery;
  run("openForm('ponds')");
  await submit({
    name: "New pond",
    species: "Rohu",
    area: "1.5",
    oxygenMin: "5",
  });
  assert.equal(documents[1].ponds.at(-1).area, 1.5);
  assert.equal(node("#record-dialog").open, false);
  run("openForm('ponds','new-1')");
  await submit({
    name: "Renamed pond",
    species: "Rohu",
    area: "2",
    oxygenMin: "4.5",
  });
  assert.equal(documents[1].ponds.at(-1).oxygenMin, 4.5);
  assert.equal(calls.at(-1).options.method, "PATCH");
  failure = (path) =>
    path.startsWith("/api/records/") || path === "/api/documents";
  run("openForm('expenses')");
  await submit({
    date: "2026-12-04",
    category: "Fuel",
    description: "Fuel delivery",
    amount: "100",
  });
  assert.equal(node("#record-dialog").open, true);
  assert.match(node("#form-error").textContent, /Storage unavailable/);
  assert.equal(documents[1].expenses.length, 0);
  assert.equal(node("#submit-record").disabled, false);
  failure = null;
  node("#record-dialog").close();
  run("openForm('expenses')");
  await submit({
    date: "2026-12-04",
    category: "Fuel",
    description: "Draft only",
    amount: "100",
  });
  assert.equal(documents[1].expenses.length, 0);
  assert.match(node("#toast").textContent, /Draft saved/);
  await run("switchFarm(2)");
  assert.equal(run("selectedFarm"), 2);
  assert.equal(run("data.ponds.length"), 0);
  failure = (path) => path === "/api/state";
  await run("switchFarm(1)");
  assert.equal(run("selectedFarm"), 2);
  assert.equal(run("data.ponds.length"), 0);
  failure = null;
  await run("switchFarm(1)");
  run(
    "user.role='operator';data.access={permissions:['production.read','production.create']}",
  );
  assert.equal(run("canWrite('feed')"), true);
  assert.equal(run("canWrite('payments')"), false);
  assert.match(run("fieldDock('overview')"), /field-add/);
  assert.match(run("pondDeck('overview')"), /pond-cover/);
  run("data.access.permissions=['production.read']");
  assert.doesNotMatch(run("fieldDock('overview')"), /field-add/);
  run("data.access.permissions=['production.read','production.create']");
  context.navigator = {onLine:false};
  context.localStorage = {
    getItem(k){return this[k]??null},
    setItem(k,v){this[k]=v},
    removeItem(k){delete this[k]},
  };
  context.fetch = async()=>{throw new TypeError("Disconnected")};
  run("openForm('mortality')");
  await submit({batchId:"test-offline",count:"2",date:"2026-12-01",reason:"Test"});
  assert.equal(run("fieldQueue().length"),1);
  const offlineKey = run("formRequestKey");
  run("selectedFarm=2");
  assert.equal(run("fieldQueue().length"),0);
  run("selectedFarm=1; user.id=9");
  assert.equal(run("fieldQueue().length"),0);
  run("user.id=1");
  context.fetch=fetchMock;
  context.navigator.onLine=true;
  failure=path=>path==="/api/records/mortality";
  await run("syncField()");
  assert.equal(run("fieldQueue().length"),1);
  failure=null;
  await run("syncField()");
  assert.equal(run("fieldQueue().length"),0);
  const attempts=calls.filter(c=>c.path==="/api/records/mortality");
  assert.equal(attempts.length,2);
  for(const attempt of attempts){
    assert.equal(attempt.options.headers["Idempotency-Key"],offlineKey);
    assert.equal(attempt.options.headers["X-Record-Actor"],"1");
    assert.equal(attempt.options.headers["X-Farm-Id"],"1");
  }
  assert.equal(documents[1].mortality.pop().count,2);
  // The mock session and state endpoints restore the admin fixture on refresh.
  run("user.role='operator';data.access={permissions:['production.read','production.create']}");
  assert(run('canReadModule("documentation") && canReadModule("changelog")'));
  assert.match(run('teamHelpContent("documentation")'),/href="#readings"/);
  assert.doesNotMatch(run('teamHelpContent("documentation")'),/href="#(?:journal|iot|payrollRuns|audit)"/);
  context.location.hash = "#expenses";
  run("render()");
  assert.ok(!node("#app").innerHTML.includes('id="add"'));
  run("user.role='admin'");
  run(
    "data.batches.push({id:'batch1',name:'Batch1',pondId:data.ponds[0].id,stock:1000,initialWeight:10,date:'2026-12-01',closed:false})",
  );
  assert.equal(run("liveCount(data.batches[0])"), 1000);
  assert.match(run("reports()"), /Trial balance/);
  run("data.tasks.push({id:'task1',name:'Inspect',status:'Pending'})");
  documents[1].tasks.push({ id: "task1", name: "Inspect", status: "Pending" });
  await run("changeStatus('tasks','task1')");
  assert.equal(documents[1].tasks.at(-1).status, "Completed");
  await run("provisionDevice('device1')");
  assert.equal(node("#gateway-token").value, "test-token-not-a-real-secret");
  assert.equal(node("#submit-record").hidden, true);
  assert.equal(run("esc('<script>')"), "&lt;script&gt;");
  assert.equal(
    run(
      'documentResource({kind:"reversal",sourceKind:"purchases",payload:{documentId:"older-than-inbox"}})',
    ),
    "procurement",
  );
  assert.ok(
    !run(
      'documentButtons({id:"own",status:"Submitted",kind:"expenses",makerId:1,payload:{}})',
    ).includes('data-doc-action="approve"'),
  );
  assert.ok(
    run(
      'documentButtons({id:"other",status:"Submitted",kind:"expenses",makerId:2,payload:{}})',
    ).includes('data-doc-action="approve"'),
  );
  run(
    'data.sales=[{id:"age-invoice",date:"2026-12-01",dueDate:"2026-12-10",amountPaise:10000}];data.receipts=[{id:"age-receipt",saleId:"age-invoice",date:"2026-12-15",amountPaise:4000}];data.reversals=[]',
  );
  assert.equal(run('ageingRows("sales","2026-12-12")[0].outstanding'), 10000);
  assert.equal(run('ageingRows("sales","2026-12-20")[0].outstanding'), 6000);
  run(
    'data.receipts[0].reversed=true;data.reversals=[{sourceId:"age-receipt",date:"2026-12-18"}]',
  );
  assert.equal(run('ageingRows("sales","2026-12-16")[0].outstanding'), 6000);
  assert.equal(run('ageingRows("sales","2026-12-20")[0].outstanding'), 10000);
  context.csvText=["date,direction,amount,reference","2020-01-01,Credit,100,REF1"].join("\n");assert.equal(run("parseBankCSV(csvText)[0].amount"),100);
  run('data.purchases=[{id:"ret-p",purchaseOrderId:"po",quantity:10}];data.supplierDebitNotes=[{id:"ret-d",purchaseId:"ret-p",type:"Return",quantity:3}];data.sales=[{id:"ret-s",salesOrderId:"so",weight:10}];data.customerCreditNotes=[{id:"ret-c",saleId:"ret-s",type:"Return",weight:2}]');
  assert.equal(run('orderRemaining({id:"po",quantity:10},"purchaseOrders")'),3);
  assert.equal(run('orderRemaining({id:"so",weight:10},"salesOrders")'),2);
  run('mfaEnrollment={secret:"SENSITIVE"};mfaRecovery=["RECOVERY"]');
  run('authScreen(false)');
  assert.equal(run('mfaEnrollment'),null);
  assert.equal(run('mfaRecovery.length'),0);
  run('user={id:1,name:"Admin",role:"operator"};data={access:{permissions:["production.read"]},payrollRuns:[],payrollSettlements:[],payrollRemittances:[]}');
  assert.equal(run('canReadModule("payslips")'),false);
  run('user.role="admin"');
  assert.match(run('financeContent("payslips")'),/Approved payroll statement/);
  run('data.ponds=[{id:"monitor-p",name:"Monitor pond",species:"Rohu",oxygenMin:5}];data.monitoringProfiles=[{pondId:"monitor-p",staleMinutes:60,turbidityMax:20,oxygenMin:5}];data.readings=[{id:"m1",pondId:"monitor-p",date:"2020-01-01",measuredAt:"2020-01-01T01:00:00Z",turbidity:10},{id:"m2",pondId:"monitor-p",date:"2020-01-01",measuredAt:"2020-01-01T02:00:00Z",turbidity:30},{id:"m3",pondId:"monitor-p",date:"2020-01-01",measuredAt:"2020-01-01T03:00:00Z",turbidity:40},{id:"m4",pondId:"monitor-p",date:"2020-01-01",measuredAt:"2020-01-01T04:00:00Z",temperature:25}];data.devices=[];data.waterActions=[];data.fishObservations=[];data.batches=[];data.weatherSettings=[];data.weatherReadings=[]');
  assert.equal(run('metricState(data.ponds[0],"oxygen").status'),'Not measured');
  assert.equal(run('metricState(data.ponds[0],"turbidity",Date.parse("2020-01-01T03:30:00Z")).since'),'2020-01-01T02:00:00Z');
  assert.equal(run('metricState(data.ponds[0],"turbidity",Date.parse("2020-01-01T03:30:00Z")).status'),'Above limit');
  assert.equal(run('metricState(data.ponds[0],"turbidity",Date.parse("2020-01-01T05:00:00Z")).status'),'Stale reading');
  assert.match(run('monitoringContent("monitoring")'),/Turbidity/);
  assert.match(run('monitoringContent("fishMonitoring")'),/Latest detections and locations/);
  assert.match(run('monitoringContent("weather")'),/Forecast not loaded/);
  run('user.role="operator";data.access={permissions:["finance.read"]}');
  assert.equal(run('canReadModule("monitoring")'),false);
  assert.equal(run('canReadModule("weather")'),false);
  run('user.role="admin"');
  run('data.demo=true;render()');
  assert.match(node('#app').innerHTML,/DEMONSTRATION WORKSPACE/);
  run('data.fishObservations=[{deviceId:"simulated-device",createdAt:new Date().toISOString(),demo:true}]');
  assert.equal(run('monitoringValue("devices",{id:"simulated-device"},"status")'),'Demo simulation');
  run('data.demo=true;data.farmProfiles=[];data.ponds=[];data.batches=[];data.access={permissions:["*"]};harvestRows=[];user.role="admin";startFishCycle()');
  assert.match(node('#fields').innerHTML,/Rohu/);
  assert.equal(run('fishCycleDraft.step'),0);
  const cyclesBefore=calls.filter(c=>c.path==='/api/onboarding/cycle').length;
  await run('submitFishCycle({values:{species:"Rohu",pondId:"",pondName:"Demo new pond",area:"1",oxygenMin:"5"}})');
  assert.equal(run('fishCycleDraft.step'),1);
  assert.equal(calls.filter(c=>c.path==='/api/onboarding/cycle').length,cyclesBefore);
  await run('submitFishCycle({values:{batchName:"Demo test cycle",stockDate:"2026-12-01",stock:"5000",initialWeight:"25",stage:"Grow-out",strain:"Demo",seedSource:"Demo seed lot"}})');
  assert.equal(run('fishCycleDraft.step'),2);
  assert.equal(calls.filter(c=>c.path==='/api/onboarding/cycle').length,cyclesBefore);
  await run('submitFishCycle({values:{targetDate:"2027-03-01",targetWeight:"800",downsideWeight:"600",expectedSurvival:"92",downsideSurvival:"85",saleBasis:"Per kg",expectedPrice:"180",downsidePrice:"150",budget:"90000",marketNotes:"Demo buyer"}})');
  const cycleCall=calls.filter(c=>c.path==='/api/onboarding/cycle').at(-1);
  assert.ok(cycleCall.options.headers['Idempotency-Key']);
  assert.equal(JSON.parse(cycleCall.options.body).batch.stock,5000);
  assert.equal(JSON.parse(cycleCall.options.body).plan.downsideSurvival,85);
  assert.equal(run('fishCycleDraft'),null);
  run('harvestRows=[{batchId:"p-b",pondId:"p-p",species:"Rohu",name:"Demo Rohu",liveCount:900,currentWeight:450,weightSource:"Growth sample",weightDate:"2026-12-01",planned:true,sampled:true,targetWeight:800,targetDate:"2027-01-01",expectedKg:720,downsideKg:480,downsideCount:800,harvestedKg:0,saleBasis:"Per kg",expectedGrossPaise:12960000,marketNotes:"Demo estimates"}]');
  assert.match(run('harvestHome()'),/Your fish. Your next harvest./);
  assert.match(run('harvestCards()'),/Lower scenario/);
  assert.match(run('onboardingContent()'),/Let’s build a farm/);
  run('harvestRows[0].saleBasis="Per fish";harvestRows[0].expectedCount=900;harvestRows[0].downsideCount=800');
  assert.match(run('harvestCards()'),/900 <small>fish<\/small>/);
  assert.match(run('harvestHome()'),/900 <span>fish<\/span>/);
  setup = true;
  await run("initialize()");
  assert.match(node("#app").innerHTML, /Set up your administrator/);
  console.log(
    `Passed: ${modules.length} module screens, reports, farm-scoped API requests, creation, master editing, failed-save handling, farm switching/isolation, permissions, task updates, gateway token display, first-run setup and HTML escaping. API responses are mocked; no browser visual QA.`,
  );
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
