"use strict";
const trackedCostKinds = ["expenses", "feed", "treatments", "payroll", "payrollRuns", "assets"];
Object.assign(permissionResource,{costCentres:"finance",projects:"finance",costReport:"finance"});
Object.assign(relationSources,{costCentreId:"costCentres",projectId:"projects"});
Object.assign(labels,{costCentreId:"Cost centre",projectId:"Project"});
Object.assign(definitions,{
 costCentres:{title:"Cost centres",group:"Finance",description:"Organise farm costs by responsibility. Closed centres reject new allocations; historic postings remain unchanged.",fields:[when,field("code","Centre code"),field("name","Centre name"),field("description","Responsibility / purpose"),field("status","Status","select",["Active","Closed"])],columns:["code","name","description","status"]},
 projects:{title:"Projects & production programmes",group:"Finance",description:"Track a cycle or investment programme within an optional cost centre. A used project's centre cannot be reassigned.",fields:[when,field("code","Project code"),field("name","Project name"),{...relation("costCentreId","Assigned cost centre","costCentres"),optional:true},field("description","Project purpose"),field("status","Status","select",["Active","Closed"])],columns:["code","name","costCentreId","description","status"]},
 costReport:{title:"Costs by centre & project",group:"Finance",control:true,description:"Posted operating expenses, feed/treatment consumption, payroll costs and capital acquisitions. Reclassification and stock purchases are excluded to prevent double counting."}
});
const budgetCostCategories=[...expenseCategories,"Feed","Treatment","Payroll","Capital","All costs"];
definitions.budgets.fields.find(f=>f.key==="category").source=budgetCostCategories;
definitions.budgets.description="Approved monthly category or all-cost ceilings. Every applicable farm, cost-centre and project limit is checked when posting; unbudgeted scopes remain unrestricted.";
definitions.budgetReport.description="Approved limits versus posted costs across farms, cost centres and projects. All applicable limits are enforced together.";
for(const kind of [...trackedCostKinds,"batches","budgets"]){
 definitions[kind].fields.push({...relation("costCentreId","Cost centre (optional)","costCentres"),optional:true},{...relation("projectId","Project (optional)","projects"),optional:true});
 definitions[kind].columns.push("costCentreId","projectId");
}
let managementMonth="";
function costEntries(){
 return trackedCostKinds.flatMap(kind=>list(kind).map(r=>({...r,category:kind==="expenses"?r.category:({feed:"Feed",treatments:"Treatment",payroll:"Payroll",payrollRuns:"Payroll",assets:"Capital"})[kind],amountPaise:Number(["feed","treatments"].includes(kind)?r.costPaise||0:r.amountPaise||0)})));
}
function costScopeMatches(b,r){return (!b.costCentreId||b.costCentreId===r.costCentreId)&&(!b.projectId||b.projectId===r.projectId)}
function managementContent(k){
 if(k!=="costReport")return "";
 const month=managementMonth||today().slice(0,7),entries=(data.costSummary?.costs||[]).filter(r=>r.month===month),total=entries.reduce((s,r)=>s+Number(r.amountPaise),0);
 return `<section class="panel"><div class="section-head"><div><h2>Where farm costs are going</h2><p class="subtitle">${esc(month)} · ${money(total)} posted cost and capital usage</p></div><label>Month <input id="cost-report-month" type="month" value="${esc(month)}"></label></div>${table(["Category","Cost centre","Project","Posted cost"],entries.map(r=>[esc(r.category),r.costCentreId?esc(referenceName("costCentres",r.costCentreId)):"Unallocated",r.projectId?esc(referenceName("projects",r.projectId)):"Unallocated",money(r.amountPaise)]))}<p class="chart-caption">Totals are calculated by the server across cost registers, including aggregate payroll costs without disclosing employee identities to finance-only readers. Stock acquisitions are excluded because consumption is counted when feed/treatment is issued. Capital acquisitions are shown in full; depreciation and reclassification are excluded.</p></section>`;
}
function bindManagement(){
 document.querySelector("#cost-report-month")?.addEventListener("change",e=>{if(/^\d{4}-\d{2}$/.test(e.target.value)){managementMonth=e.target.value;render()}});
}
function bindDimensionForm(){
 document.querySelector("#f-projectId")?.addEventListener("change",e=>{
  const p=list("projects").find(p=>p.id===e.target.value),input=document.querySelector("#f-costCentreId");
  if(p?.costCentreId&&input)input.value=p.costCentreId;
 });
}
Object.assign(permissionResource,{payrollRuleSets:"people",payrollRules:"people"});
controlledKinds.push("payrollRuleSets","payrollRules");
relationSources.ruleSetId="payrollRuleSets";labels.ruleSetId="Payroll policy";
const payrollOptional=(key,label,type="number")=>({...field(key,label,type),optional:true});
Object.assign(definitions,{
 payrollRuleSets:{title:"Payroll policy versions",group:"People & assets",description:"Effective-dated schedules require independent approval. Enter reviewed policy references; example rates are not statutory advice.",fields:[when,field("name","Policy version name"),field("effectiveFrom","Effective from","date"),field("effectiveTo","Effective through","date"),field("reference","Reviewed policy reference"),field("rounding","Rounding","select",["Paise","Nearest rupee","Ceiling rupee"])],columns:["name","effectiveFrom","effectiveTo","reference","rounding"]},
 payrollRules:{title:"Payroll calculation rules",group:"People & assets",description:"Approve capped monthly deductions or contributions and annual withholding schedules. Annual slabs must cover the whole income range without gaps. Bounds are lower-inclusive and upper-exclusive; blank upper means unlimited. Annual adjustments run in sequence order.",fields:[when,relation("ruleSetId","Policy version","payrollRuleSets"),field("code","Unique rule code (same code for annual slabs)"),field("name","Component name"),field("component","Component","select",["Employee deduction","Employer contribution"]),field("method","Calculation","select",["Percent","Fixed","Annual slab","Annual tax percent","Annual rebate","Annual marginal relief"]),field("basis","Monthly calculation basis","select",["Basic","Gross"]),payrollOptional("rate","Percentage rate"),payrollOptional("fixedAmount","Fixed amount / annual relief amount (INR)"),payrollOptional("baseCeiling","Monthly contribution base ceiling (INR; 0 = unlimited)"),payrollOptional("lower","Eligibility / slab lower bound (INR)"),payrollOptional("upper","Eligibility / slab upper bound (INR; blank = unlimited)"),payrollOptional("sequence","Annual adjustment sequence","integer"),field("rounding","Rounding","select",["Paise","Nearest rupee","Ceiling rupee"]),field("reference","Reviewed calculation reference")],columns:["ruleSetId","code","name","component","method","rate","fixedAmountPaise","reference"]}
});
definitions.payrollRuns.fields.push({...relation("ruleSetId","Approved payroll policy (optional)","payrollRuleSets"),optional:true},payrollOptional("taxableAnnualPay","Projected annual taxable earnings (INR)"),payrollOptional("taxAlreadyWithheld","Tax already withheld this year (INR)"),{...payrollOptional("remainingTaxPeriods","Remaining withholding periods","integer"),min:1,max:12});
definitions.payrollRuns.description="Approve earnings with manual documented deductions or an approved calculation policy. Rule versions and calculated components are frozen in the approval document; later policy additions cannot alter it.";
function payrollFormExtras(k){return k==="payrollRuns"?'<section class="panel"><button type="button" id="payroll-preview">Preview approved policy calculation</button><div id="payroll-calculation" aria-live="polite"></div></section>':""}
function payrollCalculationPanel(s){
 return `<section class="panel"><h3>${esc(s.ruleSetName||"Payroll calculation")}</h3><p>Gross ${money(s.grossPaise)} · Employee deductions ${money(s.deductionPaise)} · Net wages ${money(s.netPaise)} · Employer contributions ${money(s.employerContributionPaise)}</p>${table(["Component","Type","Calculation base","Amount","Reference"],(s.components||[]).map(c=>[esc(c.name),esc(c.component),money(c.basisPaise),money(c.amountPaise),esc(c.reference)]))}<p class="chart-caption">${esc(s.reference||"")} · Annual tax ${money(s.annualTaxPaise||0)} · Prior over-withholding ${money(s.annualOverWithheldPaise||0)}. Calculated amounts are frozen when the approval draft is saved.</p></section>`;
}
function bindPayrollForm(k){
 if(k!=="payrollRuns")return;
 const policy=document.querySelector("#f-ruleSetId"),button=document.querySelector("#payroll-preview"),panel=document.querySelector("#payroll-calculation");
 if(!policy||!button||!panel)return;
 const sync=()=>{for(const key of ["deduction","employerContribution"]){const input=document.querySelector("#f-"+key);if(input){input.readOnly=!!policy.value;if(policy.value)input.value="0"}}panel.innerHTML=""};
 policy.addEventListener("change",sync);
 const payload=()=>Object.fromEntries(definitions.payrollRuns.fields.map(f=>{const raw=document.querySelector("#f-"+f.key)?.value||"";return [f.key,["number","integer"].includes(f.type)?(raw===""?null:Number(raw)):raw]}));
 button.addEventListener("click",async()=>{
  if(!policy.value){panel.textContent="Select an approved policy first. Manual deductions use your documented amounts.";return}
  const farm=selectedFarm,body=payload(),fingerprint=JSON.stringify(body);button.disabled=true;panel.textContent="Calculating…";
  try{const result=await api("/api/payroll/preview","POST",body,farm);if(selectedFarm===farm&&document.querySelector("#payroll-calculation")===panel&&JSON.stringify(payload())===fingerprint)panel.innerHTML=payrollCalculationPanel(result)}catch(e){if(document.querySelector("#payroll-calculation")===panel)panel.textContent=e.message}finally{button.disabled=false}
 });
}
let ownEmployeeWorkspace={linked:false},leaveReviewRows=[];
definitions.myWorkspace={title:"My farm workspace",group:"People & assets",control:true,description:"Your linked employee profile, attendance, wages and leave requests. Account links are assigned explicitly by an administrator."};
definitions.leaveReview={title:"Leave approvals",group:"People & assets",control:true,description:"Review submitted leave independently. Approval records leave entitlement decisions; it does not silently change attendance or payroll."};
permissionResource.leaveReview="people";
function employeeWorkspaceContent(k){
 if(k==="leaveReview")return `<section class="panel"><h2>Leave review queue</h2>${table(["Employee","From","Through","Reason","Status","Review"],leaveReviewRows.map(r=>[esc(referenceName("employees",r.employeeId)),esc(r.start),esc(r.end),esc(r.reason),esc(r.status),r.status==="Submitted"&&r.userId!==user.id&&hasPermission("people.approve")?`<button data-leave-review="${esc(r.id)}" data-decision="Approved">Approve</button><button data-leave-review="${esc(r.id)}" data-decision="Rejected">Reject</button>`:esc(r.reviewNote)]))}</section>`;
 const w=ownEmployeeWorkspace,link=user?.role==="admin"?'<form id="employee-link-form"><h3>Link employee account</h3><label>Account ID <input name="userId" type="number" min="1" required></label><label>Employee <select name="employeeId"><option value="">Remove link</option>'+list("employees").map(r=>`<option value="${esc(r.id)}">${esc(r.name)}</option>`).join("")+'</select></label><button>Save identity link</button><small>Use the numeric account ID shown in User management. Accounts must already have access to this farm.</small></form>':"";
 if(!w.linked)return `<section class="panel"><h2>Connect your employee profile</h2><p>An administrator must link your account to this farm’s employee record before private records become visible.</p>${link}</section>`;
 return `<section class="panel"><h2>${esc(w.employee.name)}</h2><p>${esc(w.employee.jobTitle)} · ${esc(w.employee.contact)}</p><h3>My attendance</h3>${table(["Date","Status"],(w.attendance||[]).map(r=>[esc(r.date),esc(r.status)]))}<h3>My wage accruals</h3>${table(["Period","Gross","Deductions","Net wages","Paid","Statement"],(w.payrollRuns||[]).map(r=>[esc(r.periodStart+" to "+r.periodEnd),money(r.grossPaise),money(r.deductionPaise),money(r.netPaise),money((w.settlements||[]).filter(s=>s.runId===r.id).reduce((s,r)=>s+r.amountPaise,0)),`<button data-own-wage="${esc(r.id)}">Download statement</button>`]))}<h3>My leave requests</h3>${table(["From","Through","Reason","Status","Review note"],(w.leave||[]).map(r=>[esc(r.start),esc(r.end),esc(r.reason),esc(r.status),esc(r.reviewNote)]))}<form id="own-leave-form"><label>From <input name="start" type="date" required></label><label>Through <input name="end" type="date" required></label><label>Reason <input name="reason" maxlength="1000" required></label><button>Request leave</button></form>${link}</section>`;
}
function bindEmployeeWorkspace(){
 document.querySelectorAll("[data-own-wage]").forEach(button=>button.addEventListener("click",()=>downloadOwnWageStatement(button.dataset.ownWage)));
 for(const [selector,path] of [["#employee-link-form","/api/employee/links"],["#own-leave-form","/api/employee/leave"]])document.querySelector(selector)?.addEventListener("submit",async e=>{e.preventDefault();const body=Object.fromEntries(new FormData(e.target));if(body.userId)body.userId=Number(body.userId);try{await api(path,"POST",body);await refresh();toast("Saved")}catch(error){toast(error.message)}});
 document.querySelectorAll("[data-leave-review]").forEach(button=>button.addEventListener("click",()=>{const row=leaveReviewRows.find(r=>r.id===button.dataset.leaveReview);if(!row)return;openControlDialog("Review leave","<label>Review note<input name=\"note\" maxlength=\"1000\" required></label>",async form=>{await api("/api/employee/leave/review","POST",{id:row.id,version:row.version,status:button.dataset.decision,note:new FormData(form).get("note")});await refresh()})}));
}
for(const k of ["biologicalPolicies","batchCostAllocations","harvestCostTransfers","saleCostReleases"]){permissionResource[k]="finance";controlledKinds.push(k)}
permissionResource.biologicalReport="finance";
relationSources.policyId="biologicalPolicies";labels.policyId="Biological costing policy";
Object.assign(definitions,{
 biologicalPolicies:{title:"Biological costing policies",group:"Finance",description:"Approve the reviewed actual-cost capitalization policy. This is an accounting policy configuration, not an automatic fair-value valuation.",fields:[when,field("name","Policy version"),field("effectiveFrom","Effective from","date"),field("effectiveTo","Effective through","date"),field("basis","Cost basis","select",["Reviewed actual cost"]),field("reference","Reviewed accounting policy reference")],columns:["name","effectiveFrom","effectiveTo","reference"]},
 batchCostAllocations:{title:"Batch cost capitalization",group:"Finance",description:"Reclassify existing posted feed, treatment or operating expenses into biological work in progress. The original expense cannot be allocated twice. This creates no new cash payment.",fields:[when,relation("policyId","Approved policy","biologicalPolicies"),relation("batchId","Fish batch","batches"),field("sourceKind","Posted cost register","select",["feed","treatments","expenses"]),field("sourceId","Posted source record ID"),field("amount","Cost to capitalize (INR)","number"),field("reason","Allocation rationale")],columns:["date","batchId","sourceKind","sourceId","amountPaise","reason"]},
 harvestCostTransfers:{title:"Harvest cost transfers",group:"Finance",description:"Move reviewed cost from batch work in progress to harvested inventory. Transfers cannot exceed the batch’s remaining capitalized cost.",fields:[when,relation("harvestId","Harvest","harvests"),field("amount","Cost transferred (INR)","number"),field("reason","Cost allocation basis")],columns:["date","harvestId","batchId","amountPaise","reason"]},
 saleCostReleases:{title:"Fish cost of sales",group:"Finance",description:"Release harvested inventory cost against an invoice. The amount cannot exceed its proportional weight share or the remaining harvest pool. Reverse the cost release before returning produce; re-release the reviewed net cost afterwards.",fields:[when,relation("saleId","Sales invoice","sales"),field("amount","Cost released (INR)","number"),field("reason","Reviewed cost basis")],columns:["date","saleId","harvestId","amountPaise","reason"]},
 biologicalReport:{title:"Fish valuation & cost reconciliation",group:"Finance",control:true,description:"Reconcile approved actual-cost capitalization with batch WIP, harvested inventory and released cost of sales."}
});
function biologicalReportContent(){
 const sum=(kind,key,id)=>list(kind).filter(r=>!r.reversed&&(!key||r[key]===id)).reduce((s,r)=>s+Number(r.amountPaise||0),0),allocated=sum("batchCostAllocations"),transferred=sum("harvestCostTransfers"),released=sum("saleCostReleases");
 return `<section class="panel"><h2>Fish costs from pond to sale</h2>${table(["Capitalized from existing expenses","Growing fish WIP","Harvest inventory","Released to cost of sales"],[[money(allocated),money(allocated-transferred),money(transferred-released),money(released)]])}<h3>By fish batch</h3>${table(["Batch","Capitalized","Harvested cost","Remaining WIP"],list("batches").map(b=>{const a=sum("batchCostAllocations","batchId",b.id),t=sum("harvestCostTransfers","batchId",b.id);return [esc(referenceName("batches",b.id)),money(a),money(t),money(a-t)]}))}<h3>By harvest</h3>${table(["Harvest","Transferred cost","Released cost","Inventory cost"],list("harvests").map(h=>{const t=sum("harvestCostTransfers","harvestId",h.id),r=sum("saleCostReleases","harvestId",h.id);return [esc(referenceName("harvests",h.id)),money(t),money(r),money(t-r)]}))}<p class="chart-caption">Reviewed actual costs only. Mortality, impairments and final cycle close-out require an approved accounting decision; this report does not infer market fair value.</p></section>`;
}
for(const k of ["legalEntities","taxRules","invoiceTaxes","taxRemittances","taxReturnReviews"]){permissionResource[k]="finance";controlledKinds.push(k)}
Object.assign(relationSources,{entityId:"legalEntities",taxRuleId:"taxRules",assessmentId:"invoiceTaxes"});
Object.assign(labels,{entityId:"Legal entity",taxRuleId:"Tax rule",assessmentId:"Tax assessment"});
Object.assign(definitions,{
 legalEntities:{title:"Legal entity profiles",group:"Finance",description:"Versioned employer/taxpayer identity reviewed through approvals. Demo registration references are not verified government registrations.",fields:[when,field("name","Profile version"),field("legalName","Registered legal name"),field("address","Registered address"),field("stateCode","State code"),field("registration","Registration / GSTIN reference"),field("reference","Verification reference")],columns:["name","legalName","stateCode","registration","reference"]},
 taxRules:{title:"Tax & withholding rules",group:"Finance",description:"Reviewed effective-dated rates, separately configured per component. No taxability, exemption, place-of-supply or input-credit eligibility is inferred. Configure separate CGST/SGST/IGST rules as appropriate to the reviewed transaction.",fields:[when,relation("entityId","Legal entity profile","legalEntities"),field("name","Rule version"),field("treatment","Posting treatment","select",["Output tax","Recoverable input tax","Supplier withholding"]),field("component","Component / section code"),field("rate","Reviewed percentage rate","number"),field("effectiveFrom","Effective from","date"),field("effectiveTo","Effective through","date"),field("reference","Reviewed rule reference")],columns:["name","entityId","treatment","component","rate","effectiveFrom","effectiveTo"]},
 invoiceTaxes:{title:"Invoice tax supplements",group:"Finance",description:"Calculated additions to operational invoice balances. Taxable base cannot exceed invoice value. Source IDs come from posted sales/purchase registers. Supplements carry separate approved references; reverse them before issuing a credit/debit note, then reassess the net tax.",fields:[when,relation("taxRuleId","Approved tax rule","taxRules"),field("sourceKind","Invoice register","select",["sales","purchases"]),field("sourceId","Posted invoice ID"),field("taxableBase","Reviewed taxable base (INR)","number"),field("reference","Tax supplement reference")],columns:["date","sourceKind","sourceId","component","rate","taxableBasePaise","amountPaise","reference"]},
 taxRemittances:{title:"Tax remittances",group:"Finance",description:"Approved cash settlement of an assessed output tax or supplier withholding liability. Input-credit netting and government submission require the entity’s reviewed external filing process.",fields:[when,relation("assessmentId","Tax assessment","invoiceTaxes"),field("amount","Payment (INR)","number"),{...relation("bankAccountId","Bank account (blank for cash)","bankAccounts"),optional:true},field("reference","Challan / payment reference")],columns:["date","assessmentId","entityId","amountPaise","reference"]},
 taxReturnReviews:{title:"Tax return draft reviews",group:"Finance",description:"Freeze the assessment IDs reviewed for an entity/month. These internal review records are not government returns, portal upload schemas or filing acknowledgements. Export the reconciled register for your accountant.",fields:[when,relation("entityId","Legal entity profile","legalEntities"),field("month","Return month (YYYY-MM)","month"),field("reference","Accountant review reference")],columns:["date","entityId","month","reference","status"]}
});
function bindSSOLogin(){
 const host=document.querySelector("#sso-login");if(!host)return;
 api("/api/sso/status","GET",undefined,null).then(s=>{if(document.querySelector("#sso-login")!==host||user||!s.enabled)return;host.innerHTML='<button type="button" id="sso-start">Sign in with organisation SSO</button>';document.querySelector("#sso-start").onclick=async()=>{try{const r=await api("/api/sso/start","POST",{},null);window.location.assign(r.url)}catch(e){document.querySelector("#auth-error").textContent=e.message}}}).catch(()=>{});
}
function ssoSettingsPanel(){return `<section class="panel"><h3>Organisation SSO</h3><p>Provider issuer and client credentials are configured on the server. SSO identities must be linked explicitly to existing accounts; email claims do not grant access. SSO sessions still need local authenticator verification for privileged actions.</p>${user?.role==="admin"?'<form id="sso-link-form"><label>Existing account ID<input name="userId" type="number" min="1" required></label><label>Exact provider subject<input name="subject" maxlength="512" required></label><label>Action<select name="action"><option value="link">Link identity</option><option value="remove">Remove identity link</option></select></label><button>Save SSO identity link</button><small>Identity changes revoke the affected account’s sessions.</small></form>':""}</section>`}
function bindSSOSettings(){document.querySelector("#sso-link-form")?.addEventListener("submit",async e=>{e.preventDefault();const body=Object.fromEntries(new FormData(e.target));try{await api("/api/sso/link","POST",{userId:Number(body.userId),subject:body.subject,remove:body.action==="remove"});await refresh();toast("Identity link saved; affected sessions revoked.")}catch(error){toast(error.message)}})}

for(const k of ["batchCostAllocations","invoiceTaxes"]){const f=definitions[k].fields.find(f=>f.key==="sourceId");Object.assign(f,{type:"relation",source:k==="invoiceTaxes"?"sales":"feed",label:"Posted source record"})}
function bindPostedSource(k){
 if(!["batchCostAllocations","invoiceTaxes"].includes(k))return;
 const kind=document.querySelector("#f-sourceKind"),source=document.querySelector("#f-sourceId");if(!kind||!source)return;
 kind.addEventListener("change",()=>{source.innerHTML='<option value="">Select a posted record</option>'+list(kind.value).filter(r=>!r.reversed).map(r=>`<option value="${esc(r.id)}">${esc(referenceName(kind.value,r.id))} · ${esc(r.date||"")} · ${money(r.amountPaise??r.costPaise??0)}</option>`).join("")});
}
permissionResource.taxWorkbench="finance";
definitions.taxWorkbench={title:"Tax reconciliation workbench",group:"Finance",control:true,description:"Review and export posted invoice tax supplements and their liability settlements. Accountant working papers only; no portal submission or government acceptance is implied."};
let taxMonth="";
function taxWorkingRows(){return list("invoiceTaxes").filter(r=>!r.reversed&&r.date.startsWith(taxMonth||today().slice(0,7))).map(r=>({...r,remittedPaise:list("taxRemittances").filter(p=>!p.reversed&&p.assessmentId===r.id).reduce((s,p)=>s+Number(p.amountPaise),0)}))}
function taxWorkbenchContent(){const rows=taxWorkingRows();return `<section class="panel"><div class="section-head"><h2>Tax accountant working paper</h2><label>Assessment month <input id="tax-work-month" type="month" value="${esc(taxMonth||today().slice(0,7))}"></label>${hasPermission("finance.export")?'<button id="tax-work-export">Export working paper CSV</button>':""}</div>${table(["Entity","Date","Invoice","Component","Treatment","Taxable base","Tax","Remitted","Unpaid liability"],rows.map(r=>[esc(referenceName("legalEntities",r.entityId)),esc(r.date),esc(referenceName(r.sourceKind,r.sourceId)),esc(r.component),esc(r.treatment),money(r.taxableBasePaise),money(r.amountPaise),money(r.remittedPaise),r.treatment==="Recoverable input tax"?"Input credit":money(r.amountPaise-r.remittedPaise)]))}<p class="chart-caption">Input credits, output liabilities and supplier withholding stay separate. Review place of supply, exemptions, credit eligibility and return-period adjustments before external filing. A remittance payment reference does not establish portal acceptance.</p></section>`}
function bindTaxWorkbench(){document.querySelector("#tax-work-month")?.addEventListener("change",e=>{taxMonth=e.target.value;render()});document.querySelector("#tax-work-export")?.addEventListener("click",()=>{if(!hasPermission("finance.export"))return;const rows=[["Internal working paper - NOT A FILED RETURN","Entity","Date","Invoice register","Invoice reference","Component","Treatment","Taxable base INR","Tax INR","Remitted INR"],...taxWorkingRows().map(r=>[r.id,referenceName("legalEntities",r.entityId),r.date,r.sourceKind,referenceName(r.sourceKind,r.sourceId),r.component,r.treatment,(r.taxableBasePaise/100).toFixed(2),(r.amountPaise/100).toFixed(2),(r.remittedPaise/100).toFixed(2)])];download(rows.map(row=>row.map(cell=>'"'+String(cell).replace(/^[=+@-]/,"'$&").replaceAll('"','""')+'"').join(',')).join('\r\n'),"text/csv;charset=utf-8",`tax-working-paper-farm-${selectedFarm}-${taxMonth||today().slice(0,7)}.csv`)})}

function setPostedSource(k,id){
 if(!["batchCostAllocations","invoiceTaxes"].includes(k))return;
 const kind=document.querySelector("#f-sourceKind"),source=document.querySelector("#f-sourceId");if(!kind||!source)return;
 source.innerHTML='<option value="">Select a posted record</option>'+list(kind.value).filter(r=>!r.reversed).map(r=>`<option value="${esc(r.id)}">${esc(referenceName(kind.value,r.id))} · ${esc(r.date||"")} · ${money(r.amountPaise??r.costPaise??0)}</option>`).join("");if(id)source.value=id;
}
function downloadOwnWageStatement(id){
 const w=ownEmployeeWorkspace,r=(w.payrollRuns||[]).find(r=>r.id===id);if(!w.linked||!r)return;
 const paid=(w.settlements||[]).filter(p=>p.runId===id).reduce((s,p)=>s+Number(p.amountPaise),0),farm=farms.find(f=>f.id===selectedFarm);
 download(`<!doctype html><html lang="en"><meta charset="utf-8"><title>Wage statement</title><style>body{font:15px system-ui;max-width:900px;margin:40px auto;padding:20px;color:#142f32}table{border-collapse:collapse;width:100%;margin:20px 0}th,td{border:1px solid #bbb;padding:10px;text-align:left}small{color:#555}</style><h1>${esc(farm?.name||"Farm")} · Wage statement</h1><p>${esc(w.employee.name)} · ${esc(w.employee.jobTitle)}</p><p>Period ${esc(r.periodStart)} through ${esc(r.periodEnd)} · Posting date ${esc(r.date)}</p>${table(["Basic earnings","Allowances","Gross","Employee deductions","Net wages","Employer contribution"],[[money(r.basicPaise),money(r.allowancePaise),money(r.grossPaise),money(r.deductionPaise),money(r.netPaise),money(r.employerContributionPaise)]])}<p>Paid ${money(paid)} · Remaining ${money(r.netPaise-paid)}</p>${r.calculationSnapshot?payrollCalculationPanel(r.calculationSnapshot):`<p>Calculation reference: ${esc(r.deductionReference||"Manual approved calculation")}</p>`}<small>Approved operational wage statement. Government-prescribed employer details and statutory formats require the entity’s reviewed configuration. Record ${esc(r.id)}.</small></html>`,"text/html;charset=utf-8",`wage-statement-${r.periodEnd}.html`);
}
if(!definitions.users.columns.includes("id"))definitions.users.columns.unshift("id");

Object.assign(definitions,{
  biosecurity:{title:"Biosecurity",group:"Daily work",control:true,icon:"✓",
    description:"Schedule screenings, record findings and manage isolation for each pond, cage or tank."},
  serviceBoard:{title:"Service board",group:"Daily work",control:true,icon:"⚙",
    description:"Schedule equipment checks, escalate delayed jobs and record repairs, downtime and parts."}
});
Object.assign(permissionResource,{biosecurity:"production",serviceBoard:"assets"});
labels.intervalDays="Repeat interval (days)";
function unitIsolated(id){
  return list("healthEvents").filter(e=>e.pondId===id).at(-1)?.isolated===true;
}
function carePage(k){
  const health=k==="biosecurity";
  const filters=health?["Isolated","Awaiting clearance","Scheduled","Follow-up","Not scheduled","Closed"]:["Pending","Started","Escalated","Completed"];
  return `<section class="panel bi supply care-panel"><div class="bi-tools">
    <label>Search<input type="search" id="care-query" placeholder="${health?"Unit or owner":"Asset, tag or owner"}"></label>
    <label>Status<select id="care-status"><option>All</option><option>Overdue</option>${filters.map(x=>`<option>${x}</option>`).join("")}</select></label>
    ${!health&&canWrite("maintenance")?'<button id="plan-service">Schedule service</button>':""}
    ${canExport(k)?'<button id="care-export">Export selection</button>':""}</div>
    <div class="unit-links">${(health?["fishMonitoring","fishObservations","mortality","treatments","catchDesk"]:["assets","maintenance","stockDesk","stockAdjustments"]).filter(canReadModule).map(key=>`<a href="#${key}">${esc(definitions[key].title)}</a>`).join("")}</div>
    <details><summary>${health?"How isolation works":"How recurring jobs work"}</summary><p>${health?"Isolation blocks stocking, catching, reservations, invoices and dispatches for this unit, including earlier catches. Record a recheck before an independent reviewer clears it. Individual catch holds remain in effect. Follow your farm’s physical isolation and veterinary procedures separately.":"Escalation assigns the job to another person in this workspace. Completion schedules the next visit from the completion date in UTC. Record the actual downtime in minutes. Link an existing consumables issue to avoid counting stock twice."}</p></details>
    <div id="care-output"></div></section>`;
}
function careRows(health){
  const events=new Map();
  for(const e of list(health?"healthEvents":"serviceEvents")){
    const key=health?e.pondId:e.jobId;
    if(!events.has(key))events.set(key,[]);
    events.get(key).push(e);
  }
  return list(health?"ponds":"maintenance").map(item=>{
    const history=events.get(item.id)||[],last=history.at(-1);
    const asset=health?null:list("assets").find(a=>a.id===item.assetId);
    const title=health?item.name:`${asset?.name||"Equipment"} · ${item.name}`;
    let status,actions=[];
    if(health){
      status=!last?"Not scheduled":last.closed?"Closed":last.action==="Recheck"?"Awaiting clearance":last.isolated?"Isolated":last.action==="Schedule"?"Scheduled":"Follow-up";
      if(hasPermission("production.create")){
        actions=last?.isolated?["Recheck"]:!last||last.closed?["Schedule","Isolate"]:["Follow-up","Finish","Isolate"];
      }
      if(last?.action==="Recheck"&&hasPermission("production.approve")&&![last.actorId,last.isolator].includes(user.id))actions.push("Clear");
    }else{
      status=item.status==="Completed"?"Completed":last?.action==="Escalate"?"Escalated":last?.started?"Started":"Pending";
      if(status!=="Completed"&&(canUpdate("maintenance")||hasPermission("assets.service"))){
        actions=last?.started?["Escalate","Complete"]:["Start","Escalate","Complete"];
      }
    }
    const owner=health?last?.owner:item.owner,due=health?last?.dueDate:item.dueDate;
    const overdue=!!due&&due<today()&&status!=="Completed";
    const priority=last?.isolated?0:overdue?1:status==="Escalated"?2:status==="Completed"||last?.closed?4:3;
    return {item,title,tag:asset?.serial,history,last,status,owner,due,overdue,priority,actions};
  }).sort((a,b)=>a.priority-b.priority||(a.due||"9999").localeCompare(b.due||"9999"));
}
function careCard(x,health){
  const {item,title,tag,history,last,status,due,owner,overdue,actions}=x;
  return `<article class="bi-card">
    <small class="${x.priority<3?"bi-warn":""}">${esc(status)}${overdue?" · Overdue":""}${status==="Awaiting clearance"?" · Still isolated":""}</small>
    <h3>${esc(title)}</h3>
    ${health?"":`<small>${esc(tag)} · ${item.intervalDays?`Every ${num(item.intervalDays)} days`:"One-off"}</small>`}
    ${due?`<p>${esc(owner)} · ${status==="Completed"?"Planned":"Due"} ${esc(due)}</p>`:""}
    ${last?`<p>${esc(last.note)}</p>`:""}
    ${last?.action==="Complete"?`<p>${num(last.downtimeMinutes)} min downtime · ${esc(last.parts)}${last.nextDue?`<br>Next visit ${esc(last.nextDue)}`:""}</p>`:""}
    ${history.length?`<details><summary>History (${history.length})</summary>${history.slice().reverse().map(e=>`<p><b>${esc(e.action)}</b> · ${esc(e.createdBy)} · ${esc(new Date(e.createdAt).toLocaleString())}<br>${esc(e.note)}${e.owner?`<br>${esc(e.owner)} ${esc(e.dueDate||"")}`:""}${e.issueId?`<br>Issue ${esc(e.issueId)}`:""}</p>`).join("")}</details>`:""}
    <div class="bi-tools">${actions.map(a=>`<button data-care="${a}" data-target="${esc(item.id)}">${esc(({Schedule:"Plan screening",Finish:"Finish screening",Clear:"Clear isolation","Follow-up":"Record follow-up"})[a]||a)}</button>`).join("")}</div></article>`;
}
function careDialog(x,action,health){
  const farm=selectedFarm,actor=user.id,key=crypto.randomUUID();
  const plan=health&&!["Finish","Clear"].includes(action);
  const issues=action==="Complete"&&canReadModule("inventory")?list("stockAdjustments").filter(a=>a.direction==="Decrease"&&list("inventory").some(i=>i.id===a.itemId&&i.category==="Consumables")&&!list("serviceEvents").some(e=>e.issueId===a.id)):[];
  const modal=fieldSheet(action+" · "+x.title,`<form class="bi-form" id="care-form">
    ${action==="Isolate"?"<p>Saving immediately blocks new stocking, catch and sales activity for this unit.</p>":""}
    ${action==="Clear"?"<p>Confirm that you independently reviewed the recheck. This will lift the unit restriction.</p>":""}
    ${plan||action==="Escalate"?`<label>${action==="Escalate"?"Escalate to":"Responsible person"}<input name="owner" maxlength="120" required value="${esc(plan?x.owner||user.name:"")}"></label>`:""}
    ${plan?`<label>${action==="Schedule"?"Screening date":"Next review date"}<input type="date" name="dueDate" value="${today()}" required></label>`:""}
    ${action==="Complete"?`<label>Downtime in minutes<input type="number" min="0" step="1" name="downtimeMinutes" required></label>
      <label>Parts used and quantities<input name="parts" required maxlength="240" placeholder="Enter None if no parts were used"></label>
      ${issues.length?`<label>Posted parts issue (optional)<select name="issueId"><option value="">No linked issue</option>${issues.map(i=>`<option value="${esc(i.id)}">${esc(i.date)} · ${esc(referenceName("inventory",i.itemId))} × ${num(i.quantity)} · ${esc(i.reason)}</option>`).join("")}</select></label>`:""}`:""}
    <label>${esc(({Clear:"Clearance evidence",Schedule:"Screening plan",Isolate:"Reason and containment steps",Recheck:"Recheck findings",Complete:"Work performed and outcome",Escalate:"Reason and next action"})[action]||"Findings and next steps")}<textarea required name="note" maxlength="240"></textarea></label>
    <p role="alert"></p><button>Save ${esc(action.toLowerCase())}</button></form>`);
  const form=modal.querySelector("form");
  form.onsubmit=async e=>{
    e.preventDefault();
    const button=form.querySelector("button"),body=Object.fromEntries(new FormData(form));
    button.disabled=true;
    if(action==="Complete")body.downtimeMinutes=Number(body.downtimeMinutes);
    try{
      await api("/api/records/"+(health?"healthEvents":"serviceEvents"),"POST",{...body,action,
        [health?"pondId":"jobId"]:x.item.id,previousId:x.last?.id||null},farm,key,actor);
      modal.close();
      await refresh({silent:true});
    }catch(error){button.disabled=false;form.querySelector("[role=alert]").textContent=error.message}
  };
}
function bindCare(k){
  const panel=document.querySelector(".care-panel");
  if(!panel)return;
  const health=k==="biosecurity",rows=careRows(health),pick=id=>panel.querySelector("#care-"+id);
  let selected=[];
  function paint(){
    const term=pick("query").value.trim().toLowerCase(),state=pick("status").value;
    selected=rows.filter(x=>[x.title,x.owner,x.tag,x.last?.note].join(" ").toLowerCase().includes(term)&&(state==="All"||state===x.status||state==="Overdue"&&x.overdue));
    const stats=health?[[rows.length,"Units"],[rows.filter(x=>x.last?.isolated).length,"Isolated"]]:
      [[rows.filter(x=>x.status!=="Completed").length,"Open jobs"],[rows.reduce((n,x)=>n+(x.last?.downtimeMinutes||0),0),"Downtime (min)"]];
    stats.push([rows.filter(x=>x.overdue).length,"Overdue"]);
    pick("output").innerHTML=`<div class="round-summary">${stats.map(([n,label])=>`<div><strong>${num(n)}</strong>${label}</div>`).join("")}</div><div class="bi-grid">${selected.map(x=>careCard(x,health)).join("")||`<p>${rows.length?"No matching records.":health?"Register a farm unit first.":"No service jobs yet. Schedule a visit for a registered asset."}</p>`}</div>`;
    if(pick("export"))pick("export").disabled=!selected.length;
  }
  pick("query").oninput=paint;
  pick("status").onchange=paint;
  panel.onclick=e=>{
    const b=e.target.closest("button");
    if(!b)return;
    if(b.id==="plan-service")openForm("maintenance");
    if(b.dataset.care)careDialog(rows.find(x=>x.item.id===b.dataset.target),b.dataset.care,health);
    if(b===pick("export")&&canExport(k)){
      const dataRows=selected.map(x=>[x.title,x.status,x.owner,x.due,x.last?.note,x.last?.createdBy,...(health?[x.last?.isolated?"Yes":"No"]:[x.tag,x.last?.downtimeMinutes,x.last?.parts,x.last?.nextDue])]);
      const headings=["Record","Status","Owner","Due","Last note","Recorder",...(health?["Isolated"]:["Asset tag","Downtime minutes","Parts","Next visit"])];
      const csv=[headings,...dataRows].map(row=>row.map(v=>'"'+String(v??"").replace(/^(\s*[=+@-])/,"'$1").replaceAll('"','""')+'"').join(",")).join("\r\n");
      download("\uFEFF"+csv,"text/csv;charset=utf-8",k+"-"+today()+".csv");
    }
  };
  paint();
}

Object.assign(permissionResource,{supplierDesk:"procurement",customerDesk:"sales",reportDesk:"finance"});
for(const [key,title,description] of [
  ["supplierDesk","Supplier relationships","Manage supplier contacts, purchasing agreements and renewal dates."],
  ["customerDesk","Customer relationships","Track customer contacts, sales agreements and follow-up notes."],
  ["reportDesk","Management reports","Compare farm finances and schedule snapshots for the selected farm."]
]) definitions[key]={title,description,control:true,group:key==="reportDesk"?"Finance":"Buying & selling",icon:"▦"};

function deskDownload(rows,name){
  const csv=rows.map(row=>row.map(value=>{
    const s=String(value??"");
    return '"'+(typeof value==="string"&&/^\s*[=+@-]/.test(s)?"'":"")+s.replaceAll('"','""')+'"';
  }).join(",")).join("\r\n");
  download("\uFEFF"+csv,"text/csv;charset=utf-8",name+"-"+today()+".csv");
}
function partnerDesk(k){
  const suppliers=k==="supplierDesk",register=suppliers?"suppliers":"customers";
  return `<section class="panel bi supply business" id="partner-desk">
    <div class="bi-tools"><label>Search<input type="search" id="partner-query" placeholder="Name or reference"></label>
    <label>Contracts<select id="partner-state"><option>All</option><option>Renewal due</option><option>Expired</option><option>Active</option><option>Upcoming</option><option>No open contracts</option></select></label>
    ${canWrite(k)?`<button id="partner-new">Add ${suppliers?"supplier":"customer"}</button>`:""}
    ${canExport(k)?'<button id="partner-csv">Export selection</button>':""}</div>
    <div class="unit-links">${[register,...(suppliers?["purchaseOrders","purchases","payments"]:["salesOrders","sales","receipts"])].filter(canReadModule).map(key=>`<a href="#${key}">${esc(definitions[key].title)}</a>`).join("")}</div>
    <div id="partner-results"></div></section>`;
}
function contractStatus(c){
  return c.end<today()?"Expired":c.reminder<=today()?"Renewal due":c.start>today()?"Upcoming":"Active";
}
function partnerEdit(kind,party,action,prev){
  const farm=selectedFarm,actor=user.id,key=crypto.randomUUID();
  const input=(name,label,type="text",value="")=>`<label>${label}<input required name="${name}" type="${type}" maxlength="240" value="${esc(value)}"></label>`;
  const contact=["Contact","Update"].includes(action),contract=["Contract","Renew"].includes(action);
  const sheet=fieldSheet(action+" · "+party.name,`<form class="bi-form" id="partner-form">
    ${contact?input("name","Contact name","text",prev?.name)+input("role","Position or team","text",prev?.role)+input("contact","Phone or email","text",prev?.contact):""}
    ${contract?(prev?`<p>${esc(prev.reference)} · Previous expiry ${esc(prev.end)}</p>`:input("reference","Agreement reference"))+
      input("owner","Renewal owner","text",prev?.owner||user.name)+input("start","Effective date","date",today())+
      input("end","Expiry date","date")+input("reminder","Show reminder from","date"):""}
    <label>${["End","Archive"].includes(action)?"Reason":"Notes"}<textarea required name="note" maxlength="240"></textarea></label>
    <p role="alert"></p><button>Save ${esc(action.toLowerCase())}</button></form>`);
  const form=sheet.querySelector("form");
  form.onsubmit=async e=>{
    e.preventDefault();
    const button=form.querySelector("button");
    button.disabled=true;
    try{
      await api("/api/records/"+kind,"POST",{...Object.fromEntries(new FormData(form)),action,previousId:prev?.id||null,partyId:party.id},farm,key,actor);
      sheet.close();await refresh({silent:true});
    }catch(error){form.querySelector("[role=alert]").textContent=error.message;button.disabled=false}
  };
}
function bindPartners(k){
  const supplier=k==="supplierDesk",kind=supplier?"supplierActivity":"customerActivity";
  const register=supplier?"suppliers":"customers",invoices=supplier?"purchases":"sales",relation=supplier?"supplierId":"customerId";
  const panel=document.querySelector("#partner-desk"),get=id=>panel.querySelector("#partner-"+id);
  const events=list(kind),past=new Set(events.map(e=>e.previousId));
  const rows=list(register).map(p=>{
    const history=events.filter(e=>e.partyId===p.id).reverse();
    const current=history.filter(e=>!past.has(e.id));
    const contacts=current.filter(e=>["Contact","Update"].includes(e.action));
    const contracts=current.filter(e=>["Contract","Renew"].includes(e.action)).sort((a,b)=>a.end.localeCompare(b.end));
    const bills=list(invoices).filter(i=>i[relation]===p.id);
    return {p,history,contacts,contracts,bills,priority:contracts.some(c=>c.reminder<=today())};
  }).sort((a,b)=>Number(b.priority)-Number(a.priority)||a.p.name.localeCompare(b.p.name));
  const actions=(p,names,e)=>canWrite(k)?`<div class="bi-tools">${names.map(a=>`<button data-party="${esc(p.id)}" data-activity="${a}" data-prev="${esc(e?.id||"")}">${esc(({Contact:"Add contact",Contract:"New contract",Note:"Log note",End:"End contract"})[a]||a)}</button>`).join("")}</div>`:"";
  let shown=[];
  function paint(){
    const term=get("query").value.trim().toLowerCase(),filter=get("state").value;
    shown=rows.filter(({p,history,contracts})=>[p.name,p.contact,...history.flatMap(e=>[e.name,e.contact,e.reference,e.owner,e.note])].join(" ").toLowerCase().includes(term)&&
      (filter==="All"||(filter==="No open contracts"?!contracts.length:contracts.some(c=>contractStatus(c)===filter))));
    const all=rows.flatMap(r=>r.contracts);
    get("results").innerHTML=`<div class="round-summary">${[[rows.length,"Partners"],[all.filter(c=>contractStatus(c)==="Renewal due").length,"Renewal due"],[all.filter(c=>contractStatus(c)==="Expired").length,"Expired"]].map(([n,label])=>`<div><strong>${num(n)}</strong>${label}</div>`).join("")}</div>
      <div class="bi-grid">${shown.map(({p,history,contacts,contracts,bills})=>`<article class="bi-card">
        <h3>${esc(p.name)}</h3><p>${esc(p.contact)}</p>
        <small>${bills.length} posted ${supplier?"bills":"invoices"}${hasPermission("finance.read")?" · Outstanding "+money(bills.reduce((n,b)=>n+outstanding(invoices,b),0)):""}</small>
        ${contracts.map(c=>`<div class="desk-entry"><strong class="${c.reminder<=today()?"bi-warn":""}">${esc(c.reference)} · ${contractStatus(c)}</strong><p>${esc(c.start)} – ${esc(c.end)}<br>${esc(c.owner)} · Reminder ${esc(c.reminder)}<br>${esc(c.note)}</p>${actions(p,["Renew","End"],c)}</div>`).join("")}
        ${contacts.map(c=>`<div class="desk-entry"><strong>${esc(c.name)}</strong> · ${esc(c.role)}<p>${esc(c.contact)}</p>${actions(p,["Update","Archive"],c)}</div>`).join("")}
        ${history.length?`<details><summary>History (${history.length})</summary>${history.map(e=>{
          const prior=history.find(x=>x.id===e.previousId);
          return `<p><b>${esc(e.action)} · ${esc(e.name||e.reference||prior?.name||prior?.reference||"")}</b><br>${esc(e.date)} · ${esc(e.createdBy)}<br>${esc([e.contact,e.role,e.start,e.end,e.owner,e.reminder,e.note].filter(Boolean).join(" · "))}</p>`;
        }).join("")}</details>`:""}
        ${actions(p,["Contact","Contract","Note"])}
      </article>`).join("")||"<p>No matching partners.</p>"}</div>`;
    if(get("csv"))get("csv").disabled=!shown.length;
  }
  get("query").oninput=paint;get("state").onchange=paint;
  panel.onclick=e=>{
    const b=e.target.closest("button");
    if(!b)return;
    if(b===get("new"))openForm(register);
    if(b.dataset.activity)partnerEdit(kind,shown.find(r=>r.p.id===b.dataset.party).p,b.dataset.activity,events.find(x=>x.id===b.dataset.prev));
    if(b===get("csv")&&canExport(k)){
      const lines=[["Partner","Primary contact","Contacts","Reference","Owner","Start","End","Reminder","Status"]];
      for(const {p,contacts,contracts} of shown){
        for(const c of contracts.length?contracts:[null])lines.push([p.name,p.contact,contacts.map(a=>a.name+" "+a.contact).join(" / "),c?.reference,c?.owner,c?.start,c?.end,c?.reminder,c?contractStatus(c):""]);
      }
      deskDownload(lines,k);
    }
  };
  paint();
}

function bindBusinessDesk(k){
  if(k==="supplierDesk"||k==="customerDesk")bindPartners(k);
  if(k==="reportDesk")loadManagementDesk();
}
async function loadManagementDesk(){
  const panel=document.querySelector("#report-desk"),farm=selectedFarm,actor=user.id;
  const active=()=>panel?.isConnected&&selectedFarm===farm&&user?.id===actor&&canReadModule("reportDesk");
  if(!active())return;
  const endpoint="/api/management-reports";
  let result;
  try{result=await api(endpoint,"GET",undefined,farm)}
  catch(error){if(active())panel.textContent=error.message;return}
  if(!active())return;
  const currentFarm=result.farms.find(r=>r.id===farm);
  if(!currentFarm){panel.textContent="No reporting access for this farm.";return}
  const farms=result.farms.filter(r=>r.demo===currentFarm.demo),plan=currentFarm.plan,runs=result.runs;
  const fields=["income","expenses","profit","cash"],headings=["Income","Expenses","Profit / loss","Cash and bank"];
  const amounts=v=>fields.map(key=>v[key]/100);
  const totals=Object.fromEntries(fields.map(key=>[key,farms.reduce((n,r)=>n+r.values[key],0)]));
  const metrics=v=>`<dl>${fields.map((key,i)=>`<div><dt>${headings[i]}</dt><dd>${money(v[key])}</dd></div>`).join("")}</dl>`;
  const todayUTC=new Date().toISOString().slice(0,10);
  const dateLabel=s=>new Date(s).toLocaleString();
  const runInfo=p=>p.cadence==="Paused"?"Paused":`${esc(p.cadence)} · Next ${esc(p.due)} UTC`;
  panel.innerHTML=`<div class="section-head"><h2>${currentFarm.demo?"Demo":"Live"} farms · ${farms.length}</h2>
    ${farms.every(r=>r.export)?'<button id="compare-csv">Export comparison</button>':""}</div>
    <p>All posted journal entries in INR. Totals include only ${currentFarm.demo?"demo":"live"} farms where you have finance access. Inter-farm entries are included.</p>
    <div class="bi-grid"><article class="bi-card desk-total"><h3>Combined totals</h3>${metrics(totals)}</article>
    ${farms.map(r=>`<article class="bi-card" data-farm-row="${r.id}"><h3>${esc(r.name)}</h3><small>${esc(r.location)}</small>${metrics(r.values)}<small>${runInfo(r.plan)}</small></article>`).join("")}</div>
    <h2>${esc(currentFarm.name)} · Report schedule</h2><p id="plan-current">${runInfo(plan)}${plan.editor?" · Updated by "+esc(plan.editor):""}</p>
    <p>Scheduled snapshots run at midnight UTC. Starting today saves a snapshot now. After downtime, the server saves one current snapshot and resumes the schedule.</p>
    ${canWrite("reportDesk")?`<form id="plan-form" class="bi-tools"><label>Frequency<select name="cadence">${["Daily","Weekly","Monthly","Paused"].map(c=>`<option ${plan.cadence===c?"selected":""}>${c}</option>`).join("")}</select></label>
    <label>First run (UTC)<input type="date" name="anchor" required min="${todayUTC}" value="${esc(plan.due&&plan.due>todayUTC?plan.due:todayUTC)}"></label>
    <button>Save schedule</button><button type="button" id="capture-now">Save snapshot now</button></form>`:""}
    <p role="alert" id="plan-error"></p>
    <div class="section-head"><h2>Latest snapshots · ${runs.length} of 24</h2>${currentFarm.export&&runs.length?'<button id="runs-csv">Export snapshots</button>':""}</div>
    ${runs.map(r=>`<details class="desk-entry"><summary>${esc(dateLabel(r.at))} · ${esc(r.source)} · ${money(r.values.profit)} profit / loss</summary>${metrics(r.values)}</details>`).join("")||"<p>No saved snapshots for this farm.</p>"}`;
  const form=panel.querySelector("#plan-form");
  if(form){
    const toggle=()=>form.elements.anchor.disabled=form.elements.cadence.value==="Paused";
    toggle();form.elements.cadence.onchange=toggle;
    const save=async action=>{
      if(!active()||form.dataset.busy)return;
      form.dataset.busy="1";
      for(const b of form.querySelectorAll("button"))b.disabled=true;
      try{
        await api(endpoint,"POST",{...Object.fromEntries(new FormData(form)),action,version:plan.version},farm);
        if(active())await loadManagementDesk();
      }catch(error){
        panel.querySelector("#plan-error").textContent=error.message;
        delete form.dataset.busy;
        for(const b of form.querySelectorAll("button"))b.disabled=false;
      }
    };
    form.onsubmit=e=>{e.preventDefault();save("Schedule")};
    panel.querySelector("#capture-now").onclick=()=>save("Capture");
  }
  panel.querySelector("#compare-csv")?.addEventListener("click",()=>deskDownload([["Farm","Location",...headings],...farms.map(r=>[r.name,r.location,...amounts(r.values)]),["Total","",...amounts(totals)]],"farm-comparison-INR"));
  panel.querySelector("#runs-csv")?.addEventListener("click",()=>deskDownload([["Farm","Captured UTC","Source",...headings],...runs.map(r=>[currentFarm.name,r.at,r.source,...amounts(r.values)])],"snapshots-INR"));
}

function renewalReminders(){
  return ["supplier","customer"].map(type=>{
    if(!canReadModule(type+"Desk"))return "";
    const records=list(type+"Activity"),past=new Set(records.map(r=>r.previousId));
    const n=records.filter(r=>r.reminder&&r.reminder<=today()&&!past.has(r.id)).length;
    return n?`<a class="bi-weather" href="#${type}Desk">${n} ${type} ${n===1?"contract needs":"contracts need"} attention →</a>`:"";
  }).join("");
}
