"use strict";

Object.assign(definitions, {
  documentation: {title:"Documentation", group:"Help", icon:"?", control:true,
    description:"Look up a farm term or follow a task. Links reflect your access to the selected farm."},
  changelog: {title:"Changelog", group:"Help", icon:"◷", control:true,
    description:"What changed in Fisheries 360 and where to find it. For individual record changes, use the audit trail."}
});

// Entries contain the term, its meaning, an example or next step and the relevant screen.
const teamGuide = {
  "Partners and reporting": [
    ["Supplier contacts","Keep the primary contact in Suppliers. Add other contacts, their responsibilities and purchase agreements to Supplier relationships.",
      "Update or archive a contact when responsibilities change. Expand History to see earlier details and who changed them.","supplierDesk"],
    ["Customer agreements","Record a reference, owner, effective date, expiry and reminder date for each agreement. Add notes after customer discussions.",
      "Use Renew to extend an expiry or End contract to close it. The overview shows in-app reminders for open agreements. No message is sent externally.","customerDesk"],
    ["Farm comparisons","Management reports show all posted income, expenses, profit or loss and cash balances for farms where you have finance access.",
      "Switch between demo and live farms to see separate totals. Inter-farm transactions remain included. The comparison export requires permission at every listed farm.","reportDesk"],
    ["Report schedules","Each farm has one shared schedule. Choose Daily, Weekly or Monthly. Starting today captures the current totals immediately. The next run is at midnight UTC.",
      "A snapshot shows cumulative totals at capture time. The latest 24 are saved, including manual runs. Pause stops automatic captures. Reports stay inside the app.","reportDesk"]
  ],
  "Fish health and service": [
    ["Screening","Plan a screening for a unit with a named owner and date. Log follow-up observations or finish with the result.",
      "Open Fish health for observations and trends. Record actual treatment and mortality separately. A screening is an operational record, not a diagnosis.","biosecurity"],
    ["Isolation","Isolation blocks stocking, catch, new reservations, sales invoices and dispatches for all batches associated with the unit, including prior catches.",
      "Follow the farm's physical containment procedure. Log a recheck. Someone other than the isolator and latest rechecker must approve clearance. Separate catch holds and withdrawal dates still apply.","biosecurity"],
    ["Service interval","Schedule a registered asset and enter the number of days between visits. Leave it blank for a single job.",
      "Completing a recurring job creates one new visit from the UTC completion date, assigned to the original owner. An escalation changes the current owner inside Fisheries 360.","serviceBoard"],
    ["Downtime and parts","Enter total minutes unavailable and describe the parts used. Zero downtime and None for parts are valid when applicable.",
      "An optional link to an unused posted decrease of consumables documents parts without deducting them twice. Verify the issue first. Linked issues cannot be reversed.","serviceBoard"]
  ],
  "Stock and catch control": [
    ["Replenishment","Stock planning shows on-hand quantities, open orders and unfilled posted requests. Uncovered means the amount still needed to reach the minimum after both.",
      "Check approval drafts and delivery dates before requesting more. A request goes through approval and does not increase stock.","stockDesk"],
    ["Physical count","Count in the item's own unit. Record the quantity and explain any discrepancy. A count alone leaves the balance unchanged.",
      "Draft the difference and enter a unit value for increases. Submit for approval. If stock has changed, refresh and count again.","stockDesk"],
    ["Catch traceability","Each recorded catch has an ID linking the fish batch and unit to reservations, buyers, invoices, dispatches and delivery acknowledgements.",
      "Search by delivery reference to find the farm unit. Uninvoiced weight may already be reserved. Delivered weight includes subsequent returns.","catchDesk"],
    ["Hold and release","A hold stops new reservations, invoices and dispatches for that catch. It does not recall delivered goods or notify buyers.",
      "Record a reason and follow up with affected customers. Another user with sales approval permission must enter evidence to release the catch.","catchDesk"]
  ],
  "Shift work": [
    ["Walk the farm","Choose the date and shift, then select an unvisited pond, cage or tank. Check behaviour, water, equipment and barriers.",
      "Record actual measurements in Water quality. Choose Not checked when you could not inspect something. Both issues and skipped checks flag the round.","handover"],
    ["Offline work","Keep the signed-in app open. Pending rounds stay on this device until the same account and farm reconnect.",
      "Tap the pending count to retry sync. Check the server log before discarding a pending copy. Local entries do not count towards coverage.","fieldRounds"],
    ["Independent sign-off","Managers and approvers can verify someone else's round or request a correction. Include a clear action, owner and due date.",
      "Mark the linked task complete after the work is done. Return to Recheck and record the evidence. Counts cover all matching units, even when the list is filtered by status.","oversight"]
  ],
  "Monitoring and decisions": [
    ["Alert response","Each unit and measurement has a shared activity history. The deadline starts when you acknowledge or escalate.",
      "Name the responsible person or team and record what they should check. Review overdue checks in the app. No message is sent automatically.","incidents"],
    ["Device health","Each gateway keeps its latest 60 contacts. Battery and signal are optional fields in the heartbeat.",
      "Check when values were reported. A simulated contact is labelled separately. Confirm calibration dates before relying on a channel.","iot"],
    ["Forecasts","With a provider enabled, the overview and weather screen check the configured location every ten minutes while visible.",
      "Use the seven-day rain forecast to plan visits. The temperature is for outdoor air. Measure the water separately.","weather"],
    ["Batch comparisons","FCR compares feed with net growth. Survival includes fish removed in recorded catches.",
      "Compare species or units and investigate missing samples. The original target uses stocked count, planned survival and target weight. Compare this with caught weight plus the remaining forecast.","insights"]
  ],
  "First steps": [
    ["Farm map", "Open My farm · map to see ponds, square cages and tanks. Positions are grouped by row and sorted by number.",
     "Choose Add unit or Edit unit. Give each location its own position such as A1 or A2. A 6 m square cage occupies 0.0036 ha.", "ponds"],
    ["QR labels", "Open a unit, choose QR label and print. Scan with a phone camera and sign in with an assigned account.",
     "Labels remain linked when you rename a unit or move it to a new row. Water tests use the selected unit. Feeding uses an active batch.", "ponds"],
    ["Choose your farm", "The farm selector sets which ponds, people and accounts you are working with.",
      "Check the farm name before adding records. Practise in a farm marked DEMO. Ask your administrator for access if a farm is missing.", "overview"],
    ["Set up a farm", "Use the setup guide to record the business, water source and production goals.",
      "Choose Add farm details, then Start a fish cycle. Bring the species, stocking date, count and average weight in grams.", "onboarding"],
    ["Start the simulation", "A preview shows changing water readings and alerts without saving readings or operating equipment.",
      "In a demo farm, open Farm overview, choose a gateway and select Start simulation. The radar appears above the readings. Pause freezes playback. Stop closes it. The preview needs device and production permissions.", "overview"],
    ["Record your first water test", "Each reading belongs to a pond and a sample time.",
      "Open Water quality, choose Add record and select the pond. Enter only measured values. A blank means unknown. Zero is a measurement. Use View to check the saved units.", "readings"],
    ["Hand over a shift", "The next operator needs the location, time, observation and any pending work.",
      "Review water alerts, log actions and assign follow-up tasks. If you worked offline, reconnect and confirm the entries synced before handing over.", "tasks"]
  ],
  "Fish & feeding": [
    ["Pond, cage or tank", "A named location where a group of fish lives.", "For square cages sharing one reservoir, use one pond record per cage. Name each to match its physical label.", "ponds"],
    ["Batch and stocking", "A batch groups fish stocked together. Stocking records how many fish entered the water and their starting weight.", "Record a new batch for a second stocking so the two groups have separate growth histories.", "batches"],
    ["Growth sample", "Weigh a sample to estimate average fish weight.", "If 20 fish weigh 12 kg together, the average is 600 g per fish. Enter grams per fish, not the combined weight.", "samples"],
    ["Live count and mortality", "Mortality is the number of fish that died. The live count also accounts for fish already caught.", "Starting with 5,000 fish, 120 losses and 880 caught leaves 4,000 in the water.", "mortality"],
    ["Biomass", "Estimated total weight of the live fish in a batch.", "4,000 fish × 650 g ÷ 1,000 = 2,600 kg. An older sample makes the estimate less current.", "fishMonitoring"],
    ["Feed conversion ratio (FCR)", "Feed used in kilograms divided by estimated weight gained in kilograms.", "300 kg of feed for 200 kg of gain gives 1.5. Use the same batch and period. The report includes landed catch in the gain calculation.", "reports"],
    ["Feeding and stock", "A feeding entry records consumption against a batch and reduces available feed.", "Ten 20 kg bags give 200 kg. After feeding 12 kg, expect 188 kg in the store.", "feed"],
    ["Harvest or catch", "The ERP uses harvest to mean fish taken out of the water. A partial catch leaves the batch open.", "Use the planner to estimate a catch. Enter the actual count and weighed kilos before recording a sale.", "harvests"],
    ["Withdrawal period", "A recorded waiting period after a treatment.", "Review the treatment record and applicable instructions before planning a sale. The catch estimate alone does not establish eligibility.", "treatments"]
  ],
  "Water & weather": [
    ["Dissolved oxygen (DO)", "Oxygen dissolved in water, reported in milligrams per litre (mg/L).", "Check the pond, sample time and configured limit when a low-oxygen alert appears.", "monitoring"],
    ["pH", "A unitless measure of acidity or alkalinity.", "Compare readings for the same pond over time. A pH of 7.4 is written without a unit.", "readings"],
    ["Turbidity and Secchi depth", "Turbidity describes cloudiness in NTU. Secchi depth measures how far a disk remains visible in centimetres.", "Compare each measurement with its own history. Clear water alone cannot establish microbial water quality.", "readings"],
    ["Ammonia, nitrite and nitrate", "Different nitrogen compounds recorded separately in mg/L.", "Check the test kit and record the ammonia test basis in Notes. Keep each result in its own field.", "readings"],
    ["Salinity, conductivity and TDS", "Salinity uses parts per thousand (ppt). Conductivity uses µS/cm. Total dissolved solids use mg/L.", "Match the unit shown on the instrument before entering or mapping a value.", "sensorMappings"],
    ["Water limits and stale readings", "A limit is a configured threshold. Stale means the latest sample is older than the pond's allowed interval.", "Check when the sample was taken. A connected gateway can still have an old measurement. Demo limits are examples.", "monitoringProfiles"],
    ["Air vs water temperature", "Outdoor temperature comes from a weather model. Water temperature comes from a pond sample or sensor.", "Use my location checks the device position once with permission. The farm's saved coordinates stay unchanged.", "weather"],
    ["IST and UTC", "Indian Standard Time is five hours and thirty minutes ahead of Coordinated Universal Time.", "09:00 UTC is 14:30 IST on the same day. Check the time zone label before comparing samples.", "readings"]
  ],
  "Devices & radar": [
    ["IoT gateway", "A gateway sends measurements from sensors to the ERP. IoT means Internet of Things.", "Open IoT command centre, choose Add device, select a pond and protocol, then configure the gateway. Check its last contact and measurement time.", "iot"],
    ["HTTP, MQTT and telemetry", "Telemetry means measurements sent by a device. An HTTP gateway can send them directly. The MQTT adapter forwards messages from a broker.", "A proprietary device may need a driver. Confirm the message format and units with the device supplier.", "devices"],
    ["Device token", "A private credential that identifies a registered gateway.", "Choose the registered gateway and Issue / rotate token. Rotation invalidates the previous token immediately. Update the gateway without sharing the token in chat.", "iot"],
    ["Mapping and calibration", "A mapping tells the ERP which device field and unit to read. Calibration records a comparison against a reference.", "Check mappings when a value has the wrong unit. Record the instrument check separately.", "calibrations"],
    ["Fish radar", "The animated fish and trails simulate movement. Colours represent example depth bands.", "Run the Overview simulation to see the radar. The observation panel is separate. Never use the animated dots as a stock count.", "overview"],
    ["Camera and sonar observations", "A count estimates fish in the observed area at a particular time. A zone describes where the observation was made.", "Check method, depth, confidence and time. Repeated detections may include the same fish. Observations do not change the stock ledger.", "fishObservations"],
    ["Preview vs saved demo sample", "The Overview preview loops without recording samples. Generate demo sample in the IoT command centre saves one labelled example.", "Use the preview for training when you want to leave the measurement history unchanged.", "iot"]
  ],
  "Stock & accounts": [
    ["Purchase order (PO) and goods receipt (GRN)", "The order records what you agreed to buy. A goods receipt records what arrived.", "If 8 of 10 bags arrive, receive 8. Match the order, delivery and supplier bill before payment.", "goodsReceipts"],
    ["Inventory adjustment", "A documented correction when physical stock differs from the recorded balance.", "Check for missing receipts or feeding entries before making an adjustment. Record the reason.", "stockAdjustments"],
    ["Reservation, dispatch and delivery", "A reservation sets aside catch for an order. Dispatch records what left. Delivery confirms what arrived.", "Check available kilos before promising another buyer the same fish.", "salesOrders"],
    ["Payables and receivables", "Payables are amounts owed to suppliers. Receivables are amounts customers owe you.", "A ₹50,000 sale with ₹35,000 received leaves ₹15,000 to collect. Record the receipt against that invoice.", "ageing"],
    ["Journal and trial balance", "The journal records debits and credits. A trial balance totals them by account.", "Use the journal to trace a posting back to a transaction. Balanced totals alone do not prove the correct accounts were used.", "journal"],
    ["Budget and cost centre", "A budget sets a spending plan. A cost centre groups costs for a team or activity.", "Compare actual feed spending against the budget for the same month and farm.", "budgetReport"],
    ["Payroll and payslip", "A payroll run calculates pay for a period. A payslip shows an employee's earnings, deductions and net pay.", "Review attendance and the pay period before submitting payroll for approval.", "payrollRuns"]
  ],
  "Access & approvals": [
    ["My account", "Open your avatar beside the farm selector. You can save your photo, contact details, account language, theme and in-app notifications.", "Expand a farm to review your permissions. Changing your password signs you out on every device.", "myAccount"],
    ["Account management", "Administrators manage team access and sign-in activity here. Set up your authenticator before changing access.", "Invite a member, choose one farm and role, then share the private link. It works once within 48 hours. Cancel unused invitations here.", "accountManagement"],
    ["Sessions and devices", "A session is a signed-in browser. Device labels come from the browser and may be missing for older sessions.", "Sign out on all devices from My account, or verify MFA to revoke an individual session.", "myAccount"],
    ["Roles and permissions (RBAC)", "Role-based access control determines which actions you can take on each farm.", "A missing action may require a different role. Ask your administrator to check your farm assignment and permissions.", "memberships"],
    ["Maker and checker", "The maker prepares a document. An independent reviewer checks and approves it.", "Save a draft, submit it for review and ask another authorised person to review it. A saved draft has not been posted.", "documents"],
    ["Posting and reversal", "Posting applies an approved transaction. A reversal records a correcting entry while keeping the original history.", "Identify the original transaction and the reason for correction before requesting a reversal.", "reversals"],
    ["Multi-factor authentication (MFA)", "A second verification step uses an authenticator code along with your password.", "Set it up in Security & sessions. Keep recovery codes private and review active sessions on shared devices.", "securityCenter"],
    ["Audit trail", "A record of actions taken in a farm. The changelog describes software changes instead.", "Use the audit trail to investigate who recorded an entry and when.", "audit"]
  ]
};

// Add the newest group first. Use the date the change was made.
const teamChanges = [
  {date:"2026-12-22",title:"Partner relationships and management reports",items:[
    ["Supplier agreements","Keep contact history and track upcoming and expired contracts.","supplierDesk"],
    ["Customer agreements","Record conversations, renewals and changes of contact.","customerDesk"],
    ["Management reports","Compare farms and schedule daily, weekly or monthly snapshots.","reportDesk"]
  ]},
  {date:"2026-12-22",title:"Screenings and equipment service",items:[
    ["Biosecurity","Schedule checks, isolate units and document independent clearance after a recheck.","biosecurity"],
    ["Service board","Plan recurring work, escalate jobs and track parts and downtime.","serviceBoard"]
  ]},
  {date:"2026-12-22",title:"Stock planning and catch controls",items:[
    ["Stock planning","Compare incoming supplies and recorded counts. Send a difference for approval.","stockDesk"],
    ["Catch traceability","Search buyer and delivery records, place holds and record independent releases.","catchDesk"]
  ]},
  {date:"2026-12-22",title:"Field operations and oversight",items:[
    ["Shift handover","Log a checklist from a unit profile or the quick menu. Review coverage by shift.","handover"],
    ["Operations review","Review exceptions, assign corrections, check completion and export the filtered register.","oversight"]
  ]},
  {date:"2026-12-22",title:"Water response and production analysis",items:[
    ["Alert centre","Assign a check, escalate overdue work and record what was verified.","incidents"],
    ["Device health","Review contacts, reported battery and signal, detected channels and calibration dates.","iot"],
    ["Production insights","Compare output, targets and permitted financial figures. Export reports with the required permissions.","insights"]
  ]},
  {date:"2026-12-22",title:"Daily work and farm maps",items:[
    ["Overview","Role-specific priorities and quick recording use your permissions at the selected farm.","overview"],
    ["Farm map","Locate units, review stock and water, and print QR labels for ponds, square cages and tanks.","ponds"]
  ]},
  {date:"2026-12-14",title:"Accounts and access",items:[
    ["My account","Use the profile menu to update preferences, review farm access and manage sign-in security.","myAccount"],
    ["Account management","Admins can invite users, reset passwords and revoke sessions. Farm role changes preview the affected user and farm before saving.","accountManagement"]
  ]},
  {date:"2026-12-14",title:"Team guide and record details",items:[
    ["Documentation","Search for terms such as DO, FCR or GRN. Each entry includes a practical example and a shortcut when your role allows it.","documentation"],
    ["Water quality records","Choose View to see parameters, readings and units together. Expand Record details and IDs for the original timestamps and references.","readings"],
    ["Register popups","Long records use a wider field and value grid on desktop. Small screens show one pair per row.","batches"]
  ]},
  {date:"2026-12-14",title:"Simulation and connected devices",items:[
    ["Radar moved to Overview","Select a demo gateway and start the simulation to show fish movement. Stop hides the radar. The preview repeats and can resume in the same browser tab.","overview"],
    ["Device setup","Register a gateway and manage its token in the IoT command centre. Check the latest contact before relying on its data.","iot"],
    ["Location and temperature","Compare the weather model with the latest pond sample. A one-time location check leaves the saved farm location unchanged.","weather"]
  ]},
  {date:"2026-12-14",title:"Getting started",items:[
    ["Bhopal demo farms","Lakeview Aquafarm and Nursery & Hatchery each have three demo ponds with Rohu, Catla and Tilapia. Choose a DEMO farm in the farm selector to explore them.","overview"],
    ["Website onboarding","The public Get started guide prepares a checklist for ponds, square cages or tanks. Save actual records in Set up your farm after signing in.","onboarding"]
  ]}
];

function helpLink(route){
  if(!canReadModule(route))return "";
  const label=route==="overview"?"Farm overview":route==="reports"?"Performance & reports":definitions[route]?.title;
  return label?`<a class="help-link" href="#${route}">${esc(label)} <span aria-hidden="true">→</span></a>`:"";
}

function teamHelpContent(page){
  const guide=page==="documentation";
  const groups=guide?Object.entries(teamGuide).map(([title,items])=>({title,items})):teamChanges;
  const sections=groups.map(({date,title,items},i)=>`
    <section class="panel help-section" data-help-group="${i}">
      ${date?`<time datetime="${date}">${new Intl.DateTimeFormat("en-IN",{dateStyle:"medium",timeZone:"UTC"}).format(new Date(date))}</time>`:""}
      <h2>${esc(title)}</h2>
      ${items.map(([name,meaning,example,target])=>{
        const link=helpLink(guide?target:example);
        return guide?`<details class="help-item"><summary>${esc(name)}</summary>
          <p>${esc(meaning)}</p><p class="help-example">${esc(example)}</p>${link}</details>`
          :`<article class="help-item"><h3>${esc(name)}</h3><p>${esc(meaning)}</p>${link}</article>`;
      }).join("")}
    </section>`).join("");
  return `<div class="team-help">
    <div class="panel help-tools">
      <label>Search ${guide?"the guide":"changes"}
        <input id="help-query" type="search" placeholder="${guide?"Try oxygen or FCR":"Try radar or water"}" autocomplete="off">
      </label>
      <label>Topic<select id="help-topic"><option value="">All topics</option>
        ${groups.map(({title},i)=>`<option value="${i}">${esc(title)}</option>`).join("")}
      </select></label>
      <button type="button" id="help-clear">Clear</button>
      ${helpLink(guide?"changelog":"documentation")}
    </div>
    <p class="subtitle" id="help-count" role="status"></p>
    <div class="help-sections">${sections}</div>
  </div>`;
}

function bindTeamHelp(page){
  const input=document.querySelector("#help-query");
  const topic=document.querySelector("#help-topic");
  const count=document.querySelector("#help-count");
  const sections=[...document.querySelectorAll(".help-section")];
  function filter(){
    const words=input.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    let shown=0;
    for(const section of sections){
      const selected=!topic.value||topic.value===section.dataset.helpGroup;
      const heading=section.querySelector("h2").textContent.toLowerCase();
      let matches=0;
      for(const entry of section.querySelectorAll(".help-item")){
        const text=heading+" "+entry.textContent.toLowerCase();
        entry.hidden=!selected||!words.every(word=>text.includes(word));
        if(page==="documentation")entry.open=!entry.hidden&&words.length>0;
        if(!entry.hidden)matches++;
      }
      section.hidden=!matches;
      shown+=matches;
    }
    count.textContent=shown?shown+(page==="documentation"?(shown===1?" entry":" entries"):(shown===1?" change":" changes")):"No matches. Try a shorter word or clear the filters.";
  }
  input.oninput=topic.onchange=filter;
  document.querySelector("#help-clear").onclick=()=>{
    input.value=topic.value="";
    filter();
    input.focus();
  };
  filter();
}
