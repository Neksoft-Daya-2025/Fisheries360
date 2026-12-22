"use strict";
let onboardingData={steps:[],currentStep:0,version:0},harvestRows=[];
const planningOptional=f=>({...f,optional:true});
Object.assign(definitions,{
 onboarding:{title:'Set up your farm',group:'Management',icon:'◈',control:true,description:'A guided start: your farm, your fish, their water, your team and the harvest ahead.'},
 harvestPlanner:{title:'Harvest outlook',group:'Production',icon:'◈',control:true,description:'See what your fish cycles could produce, with clear assumptions and a lower-yield scenario.'},
 farmProfiles:{title:'Farm story & purpose',group:'Management',icon:'◈',description:'Tell us what you raise, how you farm and who you want to sell to. The latest saved profile applies.',fields:[when,field('businessName','Business / farm display name'),field('farmStory','Describe your farm in one sentence'),field('system','Culture system','select',['Earthen ponds','Tanks','Biofloc','Recirculating system','Hatchery / nursery','Mixed']),field('waterSource','Main water source','select',['Borewell','Surface water','Municipal','Mixed']),field('purpose','What are you raising fish for?','select',['Food-size fish','Fingerlings','Broodstock','Mixed products']),field('market','Intended buyers / market')],columns:['date','businessName','purpose','system','waterSource','market','farmStory']},
 speciesPlans:{title:'Fish & harvest plans',group:'Production',icon:'◈',description:'Seed provenance, species stage, target size and conservative output assumptions. A plan never changes actual stock, records a sale or guarantees yield.',fields:[when,batch,planningOptional(field('strain','Strain / variety (if known)')),field('seedSource','Hatchery / seed-lot source'),field('stage','Current life stage','select',['Fry','Fingerlings','Grow-out','Broodstock']),field('targetDate','Target harvest date','date'),field('targetWeight','Expected harvest average weight (g)','number'),field('downsideWeight','Lower-scenario average weight (g)','number'),field('expectedSurvival','Expected whole-cycle survival (%)','number'),field('downsideSurvival','Lower-scenario whole-cycle survival (%)','number'),field('saleBasis','How will you sell?','select',['Per kg','Per fish']),planningOptional(field('expectedPrice','Expected selling price (₹ per chosen unit)','number')),planningOptional(field('downsidePrice','Lower-scenario selling price (₹ per chosen unit)','number')),planningOptional(field('budget','Whole-cycle cost budget (₹; optional)','number')),field('marketNotes','Buyer assumptions and plan notes')],columns:['date','batchId','species','stage','seedSource','targetDate','targetWeight','expectedSurvival','downsideSurvival','saleBasis','expectedPricePaise','budgetPaise']}
});
permissionResource.onboarding='setup';permissionResource.farmProfiles='setup';permissionResource.speciesPlans='production';permissionResource.harvestPlanner='production';
Object.assign(labels,{seedSource:'Seed source',targetDate:'Harvest target',targetWeight:'Target weight g',expectedSurvival:'Expected survival %',downsideSurvival:'Lower survival %',expectedPricePaise:'Expected unit price',budgetPaise:'Cycle budget',saleBasis:'Selling unit'});
function fishArt(species){
 const s=String(species||'').toLowerCase(),tilapia=s.includes('tilapia'),catla=s.includes('catla');
 return `<svg class="fish-art ${tilapia?'fish-tilapia':catla?'fish-catla':'fish-rohu'}" viewBox="0 0 240 130" aria-hidden="true" focusable="false"><circle cx="181" cy="25" r="5" class="fish-bubble"/><circle cx="204" cy="45" r="3" class="fish-bubble"/><path class="fish-tail" d="m65 66-37-29 6 29-6 29 37-29Z"/><path class="fish-body" d="M55 66c22-${catla?'52':'37'} 98-${catla?'54':'39'} 153 0-55 ${catla?'52':'37'}-131 ${catla?'50':'37'}-153 0Z"/><path class="fish-fin" d="m97 42 21-23 22 23M111 87l21 23 19-27"/><path class="fish-gill" d="M162 43c-13 13-13 31 0 45"/><circle class="fish-eye" cx="184" cy="59" r="4"/><path class="fish-mouth" d="m203 66-9 4"/>${tilapia?'<path class="fish-stripes" d="m85 43 7 42m19-49 4 58m20-57-2 56"/>':''}<path class="fish-water" d="M25 118q25-10 50 0t50 0t50 0t50 0"/></svg>`;
}
function fishPlanStatus(r){if(r.withdrawalUntil&&r.withdrawalUntil>today())return 'Withdrawal hold';if(!r.planned)return 'Set a harvest target';if(!r.sampled)return 'Needs a growth sample';if(r.currentWeight>=r.targetWeight)return 'Target size sampled';if(r.targetDate<today())return 'Review harvest target';return 'Growing toward target'}
function fishIndicators(r,b,records,day){
 const days=(to,from)=>(Date.parse(to)-Date.parse(from))/86400000;
 const through=kind=>records(kind).filter(x=>x.batchId===r.batchId&&x.date>=b.date&&x.date<=r.weightDate);
 const sum=(rows,key)=>rows.reduce((n,x)=>n+x[key],0);
 const harvests=through("harvests"),feeding=through("feed"),feed=sum(feeding,"quantity");
 const sampleCount=b.stock-sum(through("mortality"),"count")-sum(harvests,"count");
 const netKg=(sampleCount*r.currentWeight-b.stock*b.initialWeight)/1000+sum(harvests,"weight");
 const elapsed=days(r.weightDate,b.date);
 const measured=r.sampled&&elapsed>0;
 const survival=b.stock>0?(r.liveCount+r.harvestedCount)*100/b.stock:null;
 return {
  survival:survival>=0&&survival<=100?survival:null,
  daily:measured?(r.currentWeight-b.initialWeight)/elapsed:null,
  fcr:measured&&feed>0&&netKg>0&&sampleCount>=0?feed/netKg:null,
  remaining:r.planned?days(r.targetDate,day):null,
  feed,netKg,feedDays:new Set(feeding.map(x=>x.date)).size,elapsed
 };
}
function fishCycles(){
 const ponds=new Set(list("ponds").filter(p=>p.id&&p.name&&!p.archived&&!p.deleted).map(p=>p.id));
 const batches=new Map(list("batches").map(b=>[b.id,b]));
 return harvestRows.filter(r=>ponds.has(r.pondId)&&batches.get(r.batchId)?.pondId===r.pondId);
}
function fishNumber(value,suffix=""){
 return Number.isFinite(value)?num(value)+suffix:"—";
}
function fishFacts(r){
 const b=list("batches").find(b=>b.id===r.batchId);
 const v=fishIndicators(r,b,list,today());
 const days=v.remaining;
 const target=!Number.isFinite(days)?"No target":days===0?"Today":`${num(Math.abs(days))} ${Math.abs(days)===1?"day":"days"} ${days<0?"past target":"left"}`;
 const metrics=[
  ["Ledger live fish",num(r.liveCount)],["Est. biomass",fishNumber(r.currentBiomassKg," kg")],
  ["Survival",fishNumber(v.survival,"%")],["Daily gain",fishNumber(v.daily," g/day")],
  ["Est. FCR · logged feed",fishNumber(v.fcr)],["Target date",r.planned?`${r.targetDate} · ${target}`:target]
 ];
 if(hasPermission("finance.read")&&r.planned)metrics.push(["Est. remaining gross",Number.isFinite(r.expectedGrossPaise)?money(r.expectedGrossPaise):"Not estimated"]);
 return `<dl class="cycle-facts">${metrics.map(([key,value])=>`<div><dt>${key}</dt><dd>${esc(value)}</dd></div>`).join("")}</dl>`;
}
function fishPondStatus(pondId,alerts){
 const issues=alerts.filter(a=>a.pond.id===pondId);
 if(!issues.length)return "Review water →";
 if(issues.every(a=>a.stale))return `${issues.length} stale water readings →`;
 return `${issues.length} water ${issues.length===1?"alert":"alerts"} →`;

}
function showCycleProfile(id){
 if(!hasPermission("production.read"))return;
 const r=fishCycles().find(row=>row.batchId===id);
 if(!r)return;
 const p=list("ponds").find(x=>x.id===r.pondId),b=list("batches").find(x=>x.id===id);
 const v=fishIndicators(r,b,list,today());
 const observations=list("fishObservations").filter(o=>o.pondId===p.id&&o.batchId===id).sort((a,b)=>measurementTime(b)-measurementTime(a));
 const samples=list("samples").filter(x=>x.batchId===id&&x.date<=r.weightDate).sort((a,b)=>b.date.localeCompare(a.date)||String(b.createdAt).localeCompare(String(a.createdAt)));
 const water=waterMetrics.slice(0,4).map(([key,label,unit])=>{
  const s=metricState(p,key);
  return `<div><dt>${esc(label)}</dt><dd>${fishNumber(s.value," "+unit)}</dd><small>${esc(s.status)}${s.stale&&s.problem?" · "+esc(s.problem):""}</small>${s.r?`<small>${esc(readingSource(s.r))} · ${esc(waterStamp(s.r))}</small>`:""}</div>`;
 }).join("");
 const other=list("batches").filter(x=>x.pondId===p.id&&!x.closed&&x.id!==id&&liveCount(x)>0);
 const sheet=fieldSheet(`${r.species} · ${p.name}`,`<div class="cycle-profile">
  <p>${esc(b.name)} · ${esc(r.stage||"Stage not recorded")} · ${fishNumber(p.area," ha")}</p>
  <strong>${esc(fishPlanStatus(r))}${r.withdrawalUntil&&r.withdrawalUntil>today()?` · until ${esc(r.withdrawalUntil)}`:""}</strong>
  ${fishFacts(r)}
  <h3>Stock & growth</h3>
  <p>${num(b.stock)} stocked on ${esc(b.date)} · ${num(sumBy("mortality","batchId",id,"count"))} losses · ${num(r.harvestedCount)} harvested</p>
  <p>${num(b.initialWeight)} g at stocking → ${num(r.currentWeight)} g on ${esc(r.weightDate)}${r.planned?` · Goal ${num(r.targetWeight)} g`:""}</p>
  ${samples.length?`<details><summary>Growth samples · ${samples.length}</summary>${samples.map(x=>`<p>${esc(x.date)} · ${num(x.averageWeight)} g</p>`).join("")}</details>`:"<p>No growth samples. Biomass uses initial weight.</p>"}
  <p>Feed through ${esc(r.weightDate)} · ${num(v.feed)} kg logged on ${num(v.feedDays)} days. Incomplete logs can understate FCR.</p>
  <details><summary>How these estimates work</summary>
  <p>Biomass uses the ledger count and last average weight. Survival includes fish harvested alive. Daily gain is the average per fish since stocking.</p>
  <p>Feed conversion ratio (FCR) uses logged feed divided by net biomass gained through the sample date, including harvested weight. Missing samples, no recorded feed or no positive gain leave FCR blank.</p>
  ${hasPermission("finance.read")?"<p>Estimated gross uses the plan’s price and remaining output before costs and taxes.</p>":""}</details>
  <h3>Pond water</h3>
  <p>${other.length?num(other.length+1)+" active batches":"1 active batch"} · ${num(other.reduce((total,x)=>total+liveCount(x),r.liveCount))} live fish across this pond</p><dl class="cycle-facts">${water}</dl>
  <a href="#monitoring" data-cycle-water>View water history →</a>
  <h3>Latest batch observation</h3>
  <p>${observations.length?esc([waterStamp(observations[0]),observations[0].method,observations[0].behaviour,observations[0].demo?"Demo":""].filter(Boolean).join(" · ")):"No observation linked to this batch."}</p>
  ${other.length?`<p>Other active batches here · ${other.map(x=>esc(x.name)).join(", ")}</p>`:""}
  <a href="#fishMonitoring">Fish health & detection →</a></div>`);
 sheet.querySelectorAll("a").forEach(a=>a.onclick=()=>{
  if(a.hasAttribute("data-cycle-water"))selectCycleWater(p.id);
  sheet.close();
 });
}
function selectCycleWater(id){
 monitoringPond=id;monitorMetric="temperature";waterContext().mode="Recorded";
}
function harvestCards(){const alerts=waterAlerts();return `<div class="fish-cycle-grid">${fishCycles().map(r=>{
 const status=fishPlanStatus(r),progress=r.planned?Math.min(100,Math.max(0,Number(r.currentWeight)/Number(r.targetWeight)*100)):0;
 return `<article class="fish-cycle-card"><div class="fish-cycle-top"><div><small>${esc(referenceName('ponds',r.pondId))}</small><h3>${esc(r.species)}</h3><p>${esc(r.stage||'Life stage not recorded')}</p></div><button class="cycle-art-button" type="button" data-cycle-profile="${esc(r.batchId)}" aria-label="Open ${esc(r.species)} profile for ${esc(referenceName('ponds',r.pondId))}">${fishArt(r.species)}<span>Profile ↗</span></button></div><div class="fish-cycle-body">${badge(status,['Withdrawal hold','Needs a growth sample','Review harvest target','Set a harvest target'].includes(status)?'warn':'neutral')}${r.survivalCapApplied?'<p class="fish-plan-warning">Recorded losses have already reduced this target. Output is capped at ledger live fish.</p>':''}<button class="fish-water-link" data-fish-water="${esc(r.pondId)}">${fishPondStatus(r.pondId,alerts)}</button><div class="fish-size"><div><small>${esc(r.weightSource)}</small><strong>${num(r.currentWeight)} <span>g</span></strong></div><span class="size-arrow" aria-hidden="true">→</span><div><small>Harvest size goal</small><strong>${r.planned?num(r.targetWeight):'—'} <span>g</span></strong></div></div>${r.planned?`<div class="size-track" role="img" aria-label="${Math.round(progress)} percent of target average size"><span style="width:${progress}%"></span></div><p class="fish-sample-note">${esc(r.weightDate)} · sampled / initial size, not a harvest certification</p><div class="fish-yield"><span>Expected remaining harvest</span><strong>${num(r.saleBasis==='Per fish'?r.expectedCount:r.expectedKg)} <small>${r.saleBasis==='Per fish'?'fish':'kg'}</small></strong>${r.saleBasis==='Per fish'?`<small>≈ ${num(r.expectedKg)} kg at target size</small>`:''}<small>Lower scenario: ${num(r.downsideKg)} kg · ${num(r.downsideCount)} fish</small></div>`:`<p class="subtitle">Choose a harvest size, survival assumption and buyer so this cycle has a clear destination.</p>`}${fishFacts(r)}<div class="fish-cycle-actions">${canWrite('samples')?`<button class="text-button" data-fish-sample="${esc(r.batchId)}">Record growth</button>`:''}${canWrite('speciesPlans')?`<button class="text-button" data-fish-plan="${esc(r.batchId)}">${r.planned?'Review plan':'Set harvest goal'}</button>`:''}</div></div></article>`;
 }).join('')}</div>`}
function harvestHome(){if(!hasPermission('production.read'))return '';const planned=fishCycles().filter(r=>r.planned),byFish=planned.length>0&&planned.every(r=>r.saleBasis==='Per fish'),unit=byFish?'fish':'kg',expected=planned.reduce((n,r)=>n+Number(byFish?r.expectedCount:r.expectedKg),0),lower=planned.reduce((n,r)=>n+Number(byFish?r.downsideCount:r.downsideKg),0);return `<section class="harvest-hero notch-hero"><svg class="pond-contours" aria-hidden="true" viewBox="0 0 1000 210" preserveAspectRatio="none">${Array.from({length:14},(_,i)=>`<path d="M-20 ${145+i*8} Q180 ${70+i*14} 340 ${175+i*5} T650 ${118+i*9} T1040 ${80+i*11}"/>`).join("")}</svg><div class="harvest-hero-copy"><span class="harvest-eyebrow">HARVEST OUTLOOK</span><h2>Your fish. Your next harvest.</h2><p>Compare expected yield across your fish cycles.</p><div class="harvest-hero-actions">${current()==='harvestPlanner'?'<a href="#harvests">Harvest records →</a>':'<a href="#harvestPlanner">View harvest outlook →</a>'}${canReadModule('onboarding')?'<a href="#onboarding">Farm setup →</a>':''}</div></div><div class="harvest-total"><small>Expected remaining output</small><strong>${planned.length?num(expected):'—'} <span>${unit}</span></strong><span>${planned.length?`Lower scenario ${num(lower)} ${unit} · ${planned.length} planned cycles`:'Add a fish cycle and a harvest plan to start.'}</span><small>Estimated yield based on your plans</small></div></section>${fishCycles().length?harvestCards():`<section class="panel fish-empty">${fishArt('Rohu')}<div><h2>Let’s meet your first fish cycle</h2><p class="subtitle">Start with the species, the pond and the fish actually stocked. Then give the cycle a harvest goal.</p><a class="text-button" href="#onboarding">Start farm setup →</a></div></section>`}`}
function harvestContent(){return `${harvestHome()}<section class="panel"><h2>What the harvest assumptions mean</h2><p class="subtitle">Whole-cycle survival applies to the original stocking count. Recorded harvests are subtracted, and remaining output is capped at fish still alive in the stock ledger. The lower scenario uses your lower survival, weight and price assumptions.</p>${table(['Fish cycle','Actual harvested kg','Expected remaining fish','Expected remaining kg','Lower scenario kg','Remaining gross value','Selling basis','Buyer / assumptions'],harvestRows.map(r=>[esc(r.name),num(r.harvestedKg),r.planned?num(r.expectedCount):'No plan',r.planned?num(r.expectedKg):'No plan',r.planned?num(r.downsideKg):'No plan',Number.isFinite(r.expectedGrossPaise)?money(r.expectedGrossPaise):'Not estimated / restricted',esc(r.saleBasis||'—'),esc(r.marketNotes||'Set buyer assumptions')]))}<p class="chart-caption">Gross value is a scenario before selling costs and taxes, not booked revenue or profit. Growth samples represent a sample; water conditions, mortality, feed, weather, buyers and treatment withdrawal can change the outcome. Record actual harvests separately.</p></section>`}
function setupButton(kind,label){return canWrite(kind)?`<button class="primary" data-setup-open="${kind}">${esc(label)}</button>`:''}
function onboardingContent(){
 const steps=onboardingData.steps||[],step=Math.max(0,Math.min(5,Number(onboardingData.currentStep)||0)),done=steps.filter(s=>s.complete).length,profile=list('farmProfiles').at(-1);
 const panels=[
  `<div class="setup-story">${fishArt('Rohu')}<div><span class="eyebrow">START WITH THE FARM YOU WANT TO GROW</span><h2>What’s your farm’s story?</h2><p>Food-size fish for local markets, fingerlings for other farms, or a little of both? Set the direction before the paperwork.</p>${profile?`<div class="setup-profile"><strong>${esc(profile.businessName)}</strong><p>${esc(profile.farmStory)}</p><span>${esc(profile.purpose)} · ${esc(profile.system)} · ${esc(profile.waterSource)}</span></div>`:'<p class="form-note">No farm profile saved yet. Add the business name, water source, farming system and intended buyers.</p>'}<div class="setup-actions">${setupButton('farmProfiles',profile?'Review farm details':'Add farm details')}${user.role==='admin'?(mfaStatus.enabled?'<button data-setup-open="farms">Create another farm</button>':'<a href="#securityCenter">Secure your administrator before creating a real farm →</a>'):''}</div></div></div>`,
  `<div class="setup-story">${fishArt('Catla')}<div><span class="eyebrow">KNOW WHO IS IN YOUR PONDS</span><h2>Meet your fish, then set a destination.</h2><p>Choose the species, seed source and life stage. Record actual stocking, then decide the size and harvest window you are working toward.</p><div class="setup-actions">${canWrite('batches')?'<button class="primary" data-start-cycle>Start a fish cycle</button>':''}${setupButton('speciesPlans','Plan an existing cycle')}<a href="#batches">View stocked batches →</a></div></div></div>${harvestRows.length?harvestCards():''}`,
  `<span class="eyebrow">THE WATER IS PART OF THE CROP</span><h2>Give your fish a watchful home.</h2><p>Set pond-specific limits, register the probes you actually use, and record temperature, dissolved oxygen, pH and turbidity. Leave unmeasured values blank.</p><div class="setup-actions">${setupButton('monitoringProfiles','Set pond alert limits')}${setupButton('devices','Register a device')}${setupButton('readings','Record a water test')}</div><div class="setup-tip"><strong>Commissioning comes before confidence.</strong><p>Record calibration and compare sensor readings with reference tests. Demo readings illustrate the screen; they do not prove a physical connection.</p><a href="#calibrations">Calibration records →</a> · <a href="#weatherSettings">Farm weather location →</a> · <a href="#monitoring">Open water monitor →</a></div>`,
  `<span class="eyebrow">GOOD FARMING IS A TEAM EFFORT</span><h2>Make responsibilities clear.</h2><p>Separate daily farm work from financial review. Your administrator needs an authenticator, and controlled transactions need an independent reviewer.</p><div class="setup-checks"><div>${badge(mfaStatus.enabled?'Authenticator enrolled':'Authenticator needed',mfaStatus.enabled?'neutral':'warn')}<p>Protect privileged actions and save your recovery codes.</p><a href="#securityCenter">Set up authenticator →</a></div><div>${badge(`${onboardingData.independentReviewers||0} independent reviewers`,onboardingData.independentReviewers?'neutral':'warn')}<p>Disabled demo actors do not count as working team members.</p>${setupButton('users','Add a teammate')}</div></div><div class="setup-actions"><a href="#memberships">Farm role assignments →</a><a href="#employees">Employee records →</a></div>`,
  `<span class="eyebrow">START WITH NUMBERS YOU CAN TRUST</span><h2>Put supplies and opening balances in place.</h2><p>Create feed and treatment items, record opening stock at its real value, and establish your opening cash or bank balance. Approval and posting rules remain in force.</p><div class="setup-actions">${setupButton('inventory','Add a stock item')}${setupButton('funds','Record opening capital')}${setupButton('bankAccounts','Add a bank account')}</div><div class="setup-tip"><strong>The guide does not post money for you.</strong><p>Opening entries and financial transactions go through the existing independent-approval process. Reconcile supplier balances, customer balances and physical stock before financial use.</p><a href="#documents">Go to approvals →</a></div>`,
  `<span class="eyebrow">WHAT ARE WE WORKING TOWARD?</span><h2>Look ahead to the harvest.</h2><p>Review the target sizes and dates, lower-yield scenario, most recent growth samples and treatment withdrawal dates. Keep a clear distinction between a target, a sample and fish actually harvested.</p>${harvestRows.length?harvestCards():'<p class="form-note">Add your fish cycles and plans before this review.</p>'}<div class="setup-actions"><a href="#harvestPlanner">Detailed harvest outlook →</a><a href="#samples">Growth samples →</a><a href="#treatments">Withdrawal records →</a></div><p class="chart-caption">${data.demo?'This is a demonstration walkthrough. Completing it does not commission real equipment or certify readiness for live operations.':'This checklist confirms basic setup records, not fish health, sensor accuracy, statutory compliance or guaranteed yield.'}</p>`
 ];
 return `<section class="setup-welcome"><div><span class="eyebrow">FISHERIES 360 · GUIDED START</span><h2>Let’s build a farm you can understand.</h2><p>One step at a time, from the fish you stock to the harvest you hope to bring home.</p></div><button class="text-button" data-setup-action="dismiss">${data.demo?'Explore the demo instead':'Do this later'}</button></section><div class="setup-layout"><aside class="setup-steps" aria-label="Setup steps"><p>${done} of ${steps.length||6} essentials configured</p>${steps.map((s,n)=>`<button data-setup-step="${n}" class="${step===n?'current':''}" ${step===n?'aria-current="step"':''}><span class="setup-step-number">${s.complete?'✓':n+1}</span><span><strong>${esc(s.title)}</strong><small>${s.complete?(data.demo?'Example configured':'Configured'):'Needs attention'}</small></span></button>`).join('')}<small>Progress is saved for your account and this farm.</small></aside><section class="panel setup-panel"><div class="setup-step-caption">STEP ${step+1} OF 6${onboardingData.tourCompleted?' · WALKTHROUGH COMPLETED':''}</div>${panels[step]}<p class="setup-status">${esc(steps[step]?.detail||'Continue with the setup records below.')}</p><div class="setup-footer"><button data-setup-step="${step-1}" ${step===0?'disabled':''}>Back</button>${step<5?`<button class="primary" data-setup-step="${step+1}">Continue →</button>`:`<button class="primary" data-setup-action="finish" ${onboardingData.canFinishTour?'':'disabled'}>${data.demo?'Finish demo walkthrough':'Finish basic setup'}</button>`}</div></section></div>`;
}
function openPlanningForm(kind,batchId){
 openForm(kind);let previous=kind==='farmProfiles'?list('farmProfiles').at(-1):kind==='speciesPlans'?list('speciesPlans').filter(p=>p.batchId===batchId).at(-1):null;
 if(previous){const values={...previous,date:today(),expectedPrice:previous.expectedPricePaise==null?'':previous.expectedPricePaise/100,downsidePrice:previous.downsidePricePaise==null?'':previous.downsidePricePaise/100,budget:previous.budgetPaise==null?'':previous.budgetPaise/100};for(const f of definitions[kind].fields){const input=document.querySelector('#f-'+f.key);if(input&&values[f.key]!=null)input.value=String(values[f.key]);}}
 if(batchId){const input=document.querySelector('#f-batchId');if(input)input.value=batchId;}
}
async function setupProgress(action,step){if(requestPending)return;requestPending=true;try{onboardingData=await api('/api/onboarding','POST',{action,currentStep:step,expectedVersion:onboardingData.version});if(action==='dismiss')location.hash='#overview';if(action==='finish')toast(data.demo?'Demo walkthrough complete. Your harvest outlook is ready to explore.':'Basic setup records complete. Continue checking your fish and water.')}catch(error){toast(error.message);if(error.status===409){try{onboardingData=await api('/api/onboarding')}catch{toast('Could not refresh setup progress. Try Refresh before saving again.')}}}finally{requestPending=false;render()}}
function bindOnboarding(){
 document.querySelectorAll('[data-cycle-profile]').forEach(b=>b.onclick=()=>showCycleProfile(b.dataset.cycleProfile));
 document.querySelectorAll('[data-setup-step]').forEach(b=>b.onclick=()=>setupProgress('progress',Number(b.dataset.setupStep)));
 document.querySelectorAll('[data-setup-action]').forEach(b=>b.onclick=()=>setupProgress(b.dataset.setupAction,onboardingData.currentStep));
 document.querySelectorAll('[data-setup-open]').forEach(b=>b.onclick=()=>openPlanningForm(b.dataset.setupOpen));
 document.querySelectorAll('[data-start-cycle]').forEach(b=>b.onclick=startFishCycle);
 document.querySelectorAll('[data-fish-water]').forEach(b=>b.onclick=()=>{selectCycleWater(b.dataset.fishWater);location.hash='#monitoring'});
 document.querySelectorAll('[data-fish-plan]').forEach(b=>b.onclick=()=>openPlanningForm('speciesPlans',b.dataset.fishPlan));
 document.querySelectorAll('[data-fish-sample]').forEach(b=>b.onclick=()=>openPlanningForm('samples',b.dataset.fishSample));
}
let fishCycleDraft=null;
function futureDay(days){const d=new Date();d.setDate(d.getDate()+days);return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')}`}
function cycleInput(key,label,type='text',options={}){const value=fishCycleDraft.values[key]??'';return `<label for="cycle-${key}">${esc(label)}</label><input id="cycle-${key}" name="${key}" type="${type}" value="${esc(value)}" ${options.optional?'':'required'} ${type==='number'?`min="${options.min??0}" max="${options.max??1000000000}" step="${options.integer?'1':'0.01'}"`:'maxlength="240"'}>`}
function cycleSelect(key,label,options){return `<label for="cycle-${key}">${esc(label)}</label><select id="cycle-${key}" name="${key}">${options.map(s=>`<option value="${esc(s)}" ${fishCycleDraft.values[key]===s?'selected':''}>${esc(s)}</option>`).join('')}</select>`}
function startFishCycle(){
 const demo=data.demo,juvenile=list('farmProfiles').at(-1)?.purpose==='Fingerlings';
 fishCycleDraft={step:0,key:crypto.randomUUID(),values:{species:'Rohu',pondId:'',pondName:demo?`Rohu pond ${list('ponds').length+1} · DEMO`:'',area:demo?1:'',oxygenMin:demo?5:'',batchName:demo?`Rohu ${today()} cycle · DEMO`:'',stockDate:today(),stock:demo?(juvenile?35000:10000):'',initialWeight:demo?(juvenile?4:30):'',strain:demo?'Demo unspecified strain':'',seedSource:demo?'DEMO hatchery seed lot':'',stage:juvenile?'Fingerlings':'Grow-out',targetDate:demo?futureDay(120):'',targetWeight:demo?(juvenile?80:900):'',downsideWeight:demo?(juvenile?55:700):'',expectedSurvival:demo?92:'',downsideSurvival:demo?85:'',saleBasis:juvenile?'Per fish':'Per kg',expectedPrice:demo&&hasPermission('finance.read')?(juvenile?4:180):'',downsidePrice:demo&&hasPermission('finance.read')?(juvenile?3:150):'',budget:demo&&hasPermission('finance.read')?90000:'',marketNotes:demo?'DEMO buyer and price assumptions; illustrative output, not guaranteed yield':''}};
 formRequestKey=fishCycleDraft.key;drawFishCycle();
}
function drawFishCycle(){
 const s=fishCycleDraft.step,v=fishCycleDraft.values,available=list('ponds').filter(p=>!list('batches').some(b=>b.pondId===p.id&&!b.closed&&liveCount(b)>0));
 const fields=[
  `<div class="cycle-fish-choice">${['Rohu','Catla','Tilapia'].map(name=>`<button type="button" data-cycle-species="${name}" class="${v.species===name?'selected':''}">${fishArt(name)}<strong>${name}</strong></button>`).join('')}</div>${cycleInput('species','Fish species (or type another species)')}<label for="cycle-pondId">Culture unit</label><select id="cycle-pondId" name="pondId"><option value="">Create a new pond / tank</option>${available.map(p=>`<option value="${esc(p.id)}" ${v.pondId===p.id?'selected':''}>${esc(p.name)} · ${esc(p.species)}</option>`).join('')}</select><div id="cycle-new-pond">${cycleInput('pondName','New pond / tank name')}${cycleInput('area','Surface area (ha)','number',{min:0.01,max:1000000})}${cycleInput('oxygenMin','Your configured oxygen alert floor (mg/L)','number',{min:0.1,max:20})}</div><p class="chart-caption">Only unoccupied ponds are available. This setup records one active species cohort per pond; it does not model mixed-species polyculture.</p>`,
  `${cycleInput('batchName','Give this fish cycle a name')}${cycleInput('stockDate','Actual stocking date','date')}${cycleInput('stock','Fish actually stocked','number',{min:1,integer:true})}${cycleInput('initialWeight','Initial average weight (g)','number',{min:0.01,max:1000000})}${cycleSelect('stage','Life stage',['Fry','Fingerlings','Grow-out','Broodstock'])}${cycleInput('strain','Strain / variety (if known)','text',{optional:true})}${cycleInput('seedSource','Hatchery, seed supplier or lot reference')}<p class="form-note">This creates a stock-ledger entry. Use actual stocking records in a real farm; do not enter fish that have only been ordered or planned.</p>`,
  `${cycleInput('targetDate','Target harvest date','date')}<h3 class="form-section">Size and survival assumptions</h3>${cycleInput('targetWeight','Expected average harvest weight (g)','number',{min:0.01,max:1000000})}${cycleInput('downsideWeight','Lower-scenario average harvest weight (g)','number',{min:0.01,max:1000000})}${cycleInput('expectedSurvival','Expected whole-cycle survival (%)','number',{min:0.01,max:100})}${cycleInput('downsideSurvival','Lower-scenario whole-cycle survival (%)','number',{max:100})}${cycleSelect('saleBasis','Selling unit',['Per kg','Per fish'])}${hasPermission('finance.read')?`<h3 class="form-section">Optional buyer and cost assumptions</h3>${cycleInput('expectedPrice','Expected price (₹ per chosen unit)','number',{optional:true})}${cycleInput('downsidePrice','Lower-scenario price (₹ per chosen unit)','number',{optional:true})}${cycleInput('budget','Whole-cycle cost budget (₹)','number',{optional:true})}`:''}${cycleInput('marketNotes','Buyer, market and assumption notes')}<p class="form-note">Lower-scenario survival, weight and price must not exceed the expected assumptions. Estimates do not guarantee output or post sales, expenses or profit.</p>`
 ];
 const html=`<div class="cycle-step-intro"><strong>${['1 · Choose your fish and their home','2 · Record the fish you stocked','3 · Give this cycle a harvest goal'][s]}</strong><span>${data.demo?'DEMO inputs are illustrative and can be changed.':'Required records are saved together only at the final step.'}</span></div>${fields[s]}${s?'<div class="setup-actions"><button id="cycle-back" type="button">← Back</button></div>':''}`;
 if(document.querySelector('#record-dialog').open){document.querySelector('#dialog-title').textContent='Start a fish cycle';document.querySelector('#fields').innerHTML=html;document.querySelector('#form-error').textContent='';enterpriseModalHandler=submitFishCycle}else openControlDialog('Start a fish cycle',html,submitFishCycle);
 document.querySelector('#submit-record').textContent=s===2?'Save fish cycle':'Continue →';
 document.querySelector('#cycle-back')?.addEventListener('click',()=>{Object.assign(fishCycleDraft.values,Object.fromEntries(new FormData(document.querySelector('#record-form'))));fishCycleDraft.step--;drawFishCycle()});
 document.querySelectorAll('[data-cycle-species]').forEach(b=>b.onclick=()=>{document.querySelector('#cycle-species').value=b.dataset.cycleSpecies;document.querySelectorAll('[data-cycle-species]').forEach(x=>x.classList.toggle('selected',x===b))});
 const pondSelect=document.querySelector('#cycle-pondId');if(pondSelect){const sync=()=>{const existing=Boolean(pondSelect.value);document.querySelector('#cycle-new-pond').hidden=existing;document.querySelectorAll('#cycle-new-pond input').forEach(input=>input.disabled=existing);if(existing){const pond=available.find(p=>p.id===pondSelect.value);document.querySelector('#cycle-species').value=pond.species}};pondSelect.addEventListener('change',sync);sync()}
}
async function submitFishCycle(form){
 Object.assign(fishCycleDraft.values,Object.fromEntries(new FormData(form)));
 if(fishCycleDraft.step<2){fishCycleDraft.step++;drawFishCycle();return {keepOpen:true}}
 const v=fishCycleDraft.values,number=k=>v[k]===''||v[k]==null?null:Number(v[k]);
 const payload={pondId:v.pondId,pond:{name:v.pondName,species:v.species,area:number('area'),oxygenMin:number('oxygenMin')},batch:{name:v.batchName,species:v.species,date:v.stockDate,stock:number('stock'),initialWeight:number('initialWeight')},plan:{strain:v.strain,seedSource:v.seedSource,stage:v.stage,targetDate:v.targetDate,targetWeight:number('targetWeight'),downsideWeight:number('downsideWeight'),expectedSurvival:number('expectedSurvival'),downsideSurvival:number('downsideSurvival'),saleBasis:v.saleBasis,expectedPrice:number('expectedPrice'),downsidePrice:number('downsidePrice'),budget:number('budget'),marketNotes:v.marketNotes}};
 formRequestKey=fishCycleDraft.key;const result=await api('/api/onboarding/cycle','POST',payload);data=result.state;fishCycleDraft=null;return 'Fish cycle and harvest plan saved together. Record growth samples as the fish develop.';
}
