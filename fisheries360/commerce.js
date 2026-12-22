"use strict";
Object.assign(permissionResource, {
  purchaseRequisitions: "procurement",
  goodsReceipts: "procurement",
  purchaseOrders: "procurement",
  salesOrders: "sales",
  salesReservations:"sales",dispatches:"sales",deliveries:"sales",
  budgets: "finance",
  budgetAmendments: "finance",
});
controlledKinds.push(
  "purchaseRequisitions",
  "goodsReceipts",
  "purchaseOrders",
  "salesOrders",
  "salesReservations","dispatches","deliveries",
  "budgets",
  "budgetAmendments",
);
const expenseCategories = [
  "Electricity",
  "Fuel",
  "Repairs",
  "Transport",
  "Rent",
  "Other",
];
Object.assign(definitions, {
  purchaseRequisitions: {
    title:"Purchase requisitions",group:"Commercial",icon:"▤",
    description:"Request stock before ordering. Approved requisitions bound linked purchase orders; no stock or payable is posted.",
    fields:[when,item,quantity,field("requiredDate","Required by","date"),field("reference","Requisition reference"),field("reason","Business reason")],
    columns:["date","reference","itemId","quantity","requiredDate","reason","postingStatus"],
  },
  goodsReceipts: {
    title:"Goods receipts (GRN)",group:"Commercial",icon:"▤",
    description:"Receive a full or partial approved purchase order. Stock is added once against a received-not-invoiced liability; supplier bills clear that liability separately.",
    fields:[relation("purchaseOrderId","Approved purchase order","purchaseOrders"),when,quantity,field("reference","Goods receipt reference")],
    columns:["date","reference","purchaseOrderId","supplierId","itemId","quantity","uninvoicedQuantity","amountPaise","postingStatus"],
  },
  purchaseOrders: {
    title: "Purchase orders",
    group: "Commercial",
    icon: "▤",
    description:
      "Approved supplier commitments. Receipts must match item, price and remaining ordered quantity.",
    fields: [
      {...relation("requisitionId","Approved requisition (optional)","purchaseRequisitions"),optional:true},
      relation("supplierId", "Supplier", "suppliers"),
      when,
      item,
      quantity,
      field("unitCost", "Agreed unit cost (₹)", "number"),
      field("deliveryDate", "Expected delivery", "date"),
      field("reference", "Purchase order reference"),
    ],
    columns: [
      "date",
      "reference",
      "supplierId",
      "itemId",
      "quantity",
      "remainingQuantity",
      "unitCostPaise",
      "amountPaise",
      "deliveryDate",
    ],
  },
  salesReservations: {
    title:"Harvest reservations",group:"Commercial",icon:"▤",
    description:"Reserve harvested fish against an approved order. Other orders cannot invoice reserved weight; stock and revenue are not posted by a reservation.",
    fields:[when,relation("salesOrderId","Approved sales order","salesOrders"),relation("harvestId","Harvest lot","harvests"),field("weight","Reserved weight (kg)","number"),field("reference","Reservation reference")],
    columns:["date","reference","salesOrderId","harvestId","weight","postingStatus"],
  },
  dispatches: {
    title:"Dispatches",group:"Commercial",icon:"▤",
    description:"Record partial or full shipment of an approved invoice. Quantity is bounded by invoice weight after returns; this step does not book revenue twice.",
    fields:[when,relation("saleId","Posted invoice","sales"),field("weight","Dispatched weight (kg)","number"),field("reference","Dispatch reference"),field("vehicle","Vehicle / carrier reference"),field("destination","Delivery destination")],
    columns:["date","reference","saleId","customerId","harvestId","weight","unacknowledgedWeight","vehicle","destination","postingStatus"],
  },
  deliveries: {
    title:"Delivery acknowledgements",group:"Commercial",icon:"▤",
    description:"Record received weight and recipient against a posted dispatch. Partial acknowledgements cannot exceed the remaining shipped quantity.",
    fields:[when,relation("dispatchId","Posted dispatch","dispatches"),field("weight","Received weight (kg)","number"),field("reference","Acknowledgement reference"),field("receivedBy","Recipient name / reference")],
    columns:["date","reference","dispatchId","saleId","weight","receivedBy","postingStatus"],
  },
  salesOrders: {
    title: "Sales orders",
    group: "Commercial",
    icon: "▤",
    description:
      "Approved customer commitments. Invoice fulfilment is checked against species, price and remaining order weight.",
    fields: [
      relation("customerId", "Customer", "customers"),
      when,
      field("species", "Species"),
      field("weight", "Ordered weight (kg)", "number"),
      field("unitPrice", "Agreed price per kg (₹)", "number"),
      field("deliveryDate", "Promised delivery", "date"),
      field("reference", "Sales order reference"),
    ],
    columns: [
      "date",
      "reference",
      "customerId",
      "species",
      "weight",
      "remainingWeight",
      "unitPricePaise",
      "amountPaise",
      "deliveryDate",
    ],
  },
  budgets: {
    title: "Expense budgets",
    group: "Finance",
    icon: "₹",
    description:
      "Approved monthly category ceilings. Posting checks the current budget atomically; unbudgeted categories remain unrestricted.",
    fields: [
      when,
      field("category", "Expense category", "select", expenseCategories),
      field("amount", "Monthly limit (₹)", "number"),
      field("description", "Budget purpose"),
    ],
    columns: [
      "month",
      "category",
      "amountPaise",
      "effectiveLimit",
      "spentAmount",
      "availableBudget",
      "description",
    ],
  },
  budgetAmendments: {
    title: "Budget amendments",
    group: "Finance",
    icon: "±",
    description:
      "Change an approved limit through a new maker/checker document. The limit cannot fall below posted spending.",
    fields: [
      relation("budgetId", "Budget", "budgets"),
      when,
      field("amount", "New total monthly limit (₹)", "number"),
      field("reason", "Reason"),
    ],
    columns: ["date", "budgetId", "amountPaise", "reason"],
  },
  ageing: {
    title: "Receivables & payables ageing",
    group: "Finance",
    icon: "▥",
    control: true,
    description:
      "Outstanding invoice and bill balances at a selected date, with due-date ageing buckets.",
  },
  budgetReport: {
    title: "Budget versus actual",
    group: "Finance",
    icon: "▥",
    control: true,
    description:
      "Posted spending and latest approved ceilings for configured monthly expense categories.",
  },
});
definitions.purchases.title="Supplier invoices";
definitions.purchases.description="Three-way match the approved order, posted goods receipt and supplier invoice. Invoicing does not receive stock again. Existing combined receipts/bills remain in history.";
definitions.purchases.fields.unshift(
  relation("goodsReceiptId","Posted goods receipt","goodsReceipts"),
  relation("purchaseOrderId", "Approved purchase order", "purchaseOrders"),
);
definitions.purchases.fields.push(
  field("dueDate", "Supplier payment due", "date"),
);
definitions.purchases.columns.splice(2, 0, "purchaseOrderId", "goodsReceiptId");
definitions.purchases.columns.push("dueDate");
definitions.sales.fields.unshift(
  relation("salesOrderId", "Approved sales order", "salesOrders"),
);
definitions.sales.fields.push(field("dueDate", "Customer payment due", "date"));
definitions.sales.columns.splice(2, 0, "salesOrderId");
definitions.sales.columns.push("dueDate");
Object.assign(relationSources, {
  requisitionId:"purchaseRequisitions",
  goodsReceiptId:"goodsReceipts",dispatchId:"dispatches",
  purchaseOrderId: "purchaseOrders",
  salesOrderId: "salesOrders",
  budgetId: "budgets",
});
Object.assign(labels, {
  dispatchId:"Dispatch",unacknowledgedWeight:"Unacknowledged kg",receivedBy:"Received by",vehicle:"Vehicle / carrier",destination:"Destination",
  requisitionId:"Requisition",goodsReceiptId:"Goods receipt",requiredDate:"Required by",uninvoicedQuantity:"Uninvoiced quantity",
  purchaseOrderId: "Purchase order",
  salesOrderId: "Sales order",
  budgetId: "Budget",
  remainingQuantity: "Remaining quantity",
  remainingWeight: "Unfulfilled kg",
  deliveryDate: "Delivery due",
  effectiveLimit: "Approved ceiling",
  spentAmount: "Actual spending",
  availableBudget: "Available budget",
  unitPricePaise: "Unit price",
  month: "Budget month",
  dueDate: "Due date",
});
let ageingAsOf = null;
function budgetFigures(b) {
  const latest = list("budgetAmendments")
    .filter((r) => r.budgetId === b.id)
    .at(-1);
  const limit = Number(latest?.amountPaise ?? b.amountPaise);
  const server=data.costSummary?.budgets?.find(r=>r.id===b.id);
  if(server)return {limit:Number(server.effectiveLimitPaise),spent:Number(server.spentPaise),available:Number(server.effectiveLimitPaise)-Number(server.spentPaise)};
  const spent = costEntries().filter(r=>(b.category==="All costs"||r.category===b.category)&&r.date?.startsWith(b.month)&&costScopeMatches(b,r)).reduce((n,r)=>n+Number(r.amountPaise),0);
  return { limit, spent, available: limit - spent };
}
function commerceValue(k, r, c) {
  if(c==="unacknowledgedWeight")return num(Math.max(0,Number(r.weight)-sumBy("deliveries","dispatchId",r.id,"weight")));
  if(c==="uninvoicedQuantity")return num(receiptUninvoiced(r));
  if (c === "remainingQuantity")
    return num(
      Math.max(
        0,
        orderRemaining(r,"purchaseOrders"),
      ),
    );
  if (c === "remainingWeight")
    return num(
      Math.max(
        0,
        orderRemaining(r,"salesOrders"),
      ),
    );
  if (["effectiveLimit", "spentAmount", "availableBudget"].includes(c)) {
    const b = budgetFigures(r);
    return money(
      c === "effectiveLimit"
        ? b.limit
        : c === "spentAmount"
          ? b.spent
          : b.available,
    );
  }
  return undefined;
}
function activeOn(record, on) {
  if (!record.reversed) return true;
  const reversal = (data.reversals || []).find((r) => r.sourceId === record.id);
  return !!reversal && reversal.date > on;
}
function ageingRows(kind, on) {
  const paymentKind = kind === "sales" ? "receipts" : "payments",
    link = kind === "sales" ? "saleId" : "purchaseId";
  return (data[kind] || [])
    .filter((r) => r.date <= on && activeOn(r, on))
    .map((r) => {
      const credits=(data[kind==="sales"?"customerCreditNotes":"supplierDebitNotes"]||[]).filter(n=>n[link]===r.id&&n.date<=on&&activeOn(n,on)).reduce((s,n)=>s+Number(n.amountPaise),0);const refunds=(data[kind==="sales"?"customerRefunds":"supplierRefunds"]||[]).filter(n=>n[link]===r.id&&n.date<=on&&activeOn(n,on)).reduce((s,n)=>s+Number(n.amountPaise),0);
      const paid = (data[paymentKind] || [])
        .filter((p) => p[link] === r.id && p.date <= on && activeOn(p, on))
        .reduce((n, p) => n + Number(p.amountPaise), 0);
      const outstanding = Number(r.amountPaise) - credits - paid + refunds;
      const due = r.dueDate || r.date;
      const days = Math.floor(
        (Date.parse(on + "T00:00:00Z") - Date.parse(due + "T00:00:00Z")) /
          86400000,
      );
      return {
        record: r,
        outstanding,
        due,
        days,
        bucket:
          days <= 0 ? 0 : days <= 30 ? 1 : days <= 60 ? 2 : days <= 90 ? 3 : 4,
      };
    })
    .filter((r) => r.outstanding !== 0);
}
function ageingTable(kind, on) {
  const entries = ageingRows(kind, on),
    buckets = [0, 0, 0, 0, 0];
  for (const e of entries)if(e.outstanding>0)buckets[e.bucket] += e.outstanding;
  return `<section class="panel report-space"><div class="section-head"><h2>${kind === "sales" ? "Customer receivables" : "Supplier payables"}</h2><small>As of ${esc(on)}</small></div>${table(["Not due", "1–30 days", "31–60 days", "61–90 days", "Over 90 days"], [buckets.map(money)])}${table(
    [
      "Reference",
      "Counterparty",
      "Document date",
      "Due date",
      "Days overdue",
      "Outstanding",
    ],
    entries.map((e) => [
      esc(e.record.reference),
      esc(
        referenceName(
          kind === "sales" ? "customers" : "suppliers",
          e.record[kind === "sales" ? "customerId" : "supplierId"],
        ),
      ),
      esc(e.record.date),
      esc(e.due),
      Math.max(0, e.days),
      money(e.outstanding),
    ]),
  )}</section>`;
}
function commerceContent(k) {
  if (k === "ageing") {
    const on = ageingAsOf || today();
    return `<section class="panel"><label for="ageing-as-of">Balances as of</label> <input id="ageing-as-of" type="date" value="${on}"><p class="chart-caption">Uses document dates, payment dates and recorded reversal dates. Legacy invoices without a due date are due on their invoice date.</p></section>${ageingTable("sales", on)}${ageingTable("purchases", on)}`;
  }
  if (k === "budgetReport")
    return `<section class="panel"><h2>Budget versus actual · INR</h2>${table(
      [
        "Month",
        "Category",
        "Cost centre",
        "Project",
        "Original limit",
        "Latest approved limit",
        "Posted expenses",
        "Uninvoiced",
      ],
      list("budgets").map((b) => {
        const f = budgetFigures(b);
        return [
          esc(b.month),
          esc(b.category),
          b.costCentreId?esc(referenceName("costCentres",b.costCentreId)):"All centres",
          b.projectId?esc(referenceName("projects",b.projectId)):"All projects",
          money(b.amountPaise),
          money(f.limit),
          money(f.spent),
          money(f.available),
        ];
      }),
    )}<p class="chart-caption">Budgets cover the configured month, category and scope. Feed/treatment consumption, payroll and capital acquisitions can have separate or all-cost limits. Overlapping limits apply together; unbudgeted scopes remain unrestricted.</p></section>`;
  return "";
}
function bindCommerce() {
  document.querySelector("#ageing-as-of")?.addEventListener("change", (e) => {
    if (e.target.value) {
      ageingAsOf = e.target.value;
      render();
    }
  });
}
function bindOrderForm(k) {
  if(k==="purchases") {
    const receiptInput=document.querySelector("#f-goodsReceiptId");
    receiptInput?.addEventListener("change",()=>{
      const receipt=list("goodsReceipts").find(r=>r.id===receiptInput.value);if(!receipt)return;
      for(const [key,value] of Object.entries({purchaseOrderId:receipt.purchaseOrderId,supplierId:receipt.supplierId,itemId:receipt.itemId,quantity:receiptUninvoiced(receipt),unitCost:receipt.unitCostPaise/100})) {const el=document.querySelector("#f-"+key);if(el)el.value=value;}
    });
    return;
  }
  if (k !== "goodsReceipts" && k !== "sales") return;
  const purchase = k === "goodsReceipts",
    key = purchase ? "purchaseOrderId" : "salesOrderId";
  const input = document.querySelector("#f-" + key);
  if (!input) return;
  input.addEventListener("change", () => {
    const order = list(purchase ? "purchaseOrders" : "salesOrders").find(
      (o) => o.id === input.value,
    );
    if (!order) return;
    const set = (name, value) => {
      const el = document.querySelector("#f-" + name);
      if (el) el.value = value;
    };
    if (purchase) {
      set("supplierId", order.supplierId);
      set("itemId", order.itemId);
      set("unitCost", order.unitCostPaise / 100);
      set(
        "quantity",
        Math.max(
          0,
          orderRemaining(order,"purchaseOrders"),
        ),
      );
    } else {
      set("customerId", order.customerId);
      set("unitPrice", order.unitPricePaise / 100);
      set(
        "weight",
        Math.max(
          0,
          orderRemaining(order,"salesOrders"),
        ),
      );
    }
  });
}

function receiptUninvoiced(receipt){return Math.max(0,Number(receipt.quantity)-sumBy("purchases","goodsReceiptId",receipt.id,"quantity"));}
function orderRemaining(order,kind){
  if(kind==="purchaseOrders"){
    const bills=list("purchases").filter(r=>r.purchaseOrderId===order.id);
    const legacy=bills.filter(r=>!r.goodsReceiptId).reduce((n,r)=>n+Number(r.quantity),0);
    const returns=list("supplierDebitNotes").filter(n=>n.type==="Return"&&bills.some(b=>b.id===n.purchaseId)).reduce((n,r)=>n+Number(r.quantity||0),0);
    return Math.max(0,Number(order.quantity)-legacy-sumBy("goodsReceipts","purchaseOrderId",order.id,"quantity")+returns);
  }
  const invoices=list("sales").filter(r=>r.salesOrderId===order.id);
  const returned=list("customerCreditNotes").filter(n=>n.type==="Return"&&invoices.some(r=>r.id===n.saleId)).reduce((a,n)=>a+Number(n.weight||0),0);
  return Math.max(0,Number(order.weight)-invoices.reduce((n,r)=>n+Number(r.weight||0),0)+returned);
}

Object.assign(definitions,{
  stockDesk:{title:"Stock planning",group:"Farm operations",control:true,icon:"▦",
    description:"Check physical quantities, review differences and replenish supplies through purchasing."},
  catchDesk:{title:"Catch traceability",group:"Buying & selling",control:true,icon:"▦",
    description:"Follow a catch from its farm unit to the buyer. Search by batch, customer, invoice or delivery reference."}
});
Object.assign(permissionResource,{stockDesk:"inventory",catchDesk:"sales"});

function supplyPage(k){
  const stock=k==="stockDesk",filters=stock?["Below minimum","Count variance","Incoming"]:["Held","Uninvoiced","Delivery pending"];
  return `<section class="panel bi supply"><div class="bi-tools">
    <label>Find ${stock?"stock":"a catch"}<input id="supply-search" type="search" placeholder="${stock?"Item or order":"Batch, buyer or reference"}"></label>
    <label>Show<select id="supply-filter"><option>All</option>${filters.map(s=>`<option>${s}</option>`).join("")}</select></label>
    ${canExport(k)&&(stock?(!hasPermission("procurement.read")||hasPermission("procurement.export")):hasPermission("production.export"))?'<button id="supply-export">Export selection</button>':""}
    </div>
    <div class="unit-links">${(stock?["inventory","purchaseRequisitions","purchaseOrders","goodsReceipts","stockAdjustments"]:["salesOrders","salesReservations","sales","dispatches","deliveries"]).filter(canReadModule).map(key=>`<a href="#${key}">${esc(definitions[key].title)}</a>`).join("")}</div>
    <p>${stock?"Incoming quantities are outstanding posted orders. Review open requests and approval drafts before ordering. Counts leave the ledger unchanged.":"A hold blocks new reservations, invoices and dispatches. For previously delivered fish, contact the buyers listed below and document the action separately."}</p>
    <div id="supply-results"></div></section>`;
}
function stockPlanning(){
  const buying=hasPermission("procurement.read");
  return list("inventory").map(item=>{
    const linked=k=>list(k).filter(r=>r.itemId===item.id);
    const counts=linked("stockCounts").reverse(),count=counts[0];
    const adjusted=count&&linked("stockAdjustments").some(a=>a.countId===count.id);
    const variance=count&&!adjusted&&Math.abs(count.variance)>1e-8;
    const stale=variance&&Math.abs(count.book-item.quantity)>1e-8;
    const orders=linked("purchaseOrders").map(o=>({...o,left:orderRemaining(o,"purchaseOrders")})).filter(o=>o.left>1e-8);
    const incoming=orders.reduce((sum,o)=>sum+o.left,0);
    const requests=linked("purchaseRequisitions").map(r=>({...r,left:r.quantity-sumBy("purchaseOrders","requisitionId",r.id,"quantity")})).filter(r=>r.left>1e-8);
    const open=requests.reduce((n,r)=>n+r.left,0);
    const gap=Math.max(0,item.minimum-item.quantity-incoming-open);
    const low=item.quantity<item.minimum;
    const flags=[low&&"Below minimum",variance&&"Count variance",incoming>0&&"Incoming"].filter(Boolean);
    const qty=x=>esc(num(x)+" "+item.unit);
    const links=[...orders,...requests].map(r=>r.reference);
    return {id:item.id,item,count,gap,flags,search:[item.name,item.category,...links],
      csv:[item.name,item.unit,item.quantity,item.minimum,count?.counted,count?.variance,adjusted?"Adjusted":stale?"Recount":variance?"Review":count?"Matched":"Not counted",...(buying?[incoming,open,gap]:[])],
      html:`<article class="bi-card"><small class="${low||variance?"bi-warn":""}">${flags.join(" · ")||"Within minimum"}</small>
      <h3>${esc(item.name)}</h3><p>${qty(item.quantity)} on hand · Minimum ${qty(item.minimum)}</p>
      ${buying?`<p>Incoming ${qty(incoming)} · Requested ${qty(open)} · Uncovered ${qty(gap)}</p>
      ${orders.map(o=>`<p class="${o.deliveryDate<today()?"bi-warn":""}">${esc(o.reference)} · ${esc(referenceName("suppliers",o.supplierId))} · ${qty(o.left)} due ${esc(o.deliveryDate)}</p>`).join("")}
      ${requests.map(r=>`<p>${esc(r.reference)} · ${qty(r.left)} required ${esc(r.requiredDate)}</p>`).join("")}`:""}
      ${count?`<p>Last count ${qty(count.counted)} · ${adjusted?"Adjusted":stale?"Stock moved, recount":variance?"Difference "+qty(count.variance):"Matched"}</p>
      <details><summary>Count history (${counts.length})</summary>${counts.map(c=>`<p>${esc(c.date)} · ${esc(c.createdBy)} · Book ${qty(c.book)} · Count ${qty(c.counted)}<br>${esc(c.note)}</p>`).join("")}</details>`:""}
      <div class="bi-tools">
      ${canWrite("inventory")?`<button data-count="${esc(item.id)}">Record count</button>`:""}
      ${variance&&!stale&&Math.abs(count.variance)>=0.01&&canWrite("stockAdjustments")?`<button data-adjust="${esc(item.id)}">Draft adjustment</button>`:""}
      ${buying&&canWrite("purchaseRequisitions")?`<button data-order="${esc(item.id)}">Request stock</button>`:""}
      </div></article>`};
  }).sort((a,b)=>b.flags.length-a.flags.length);
}
function catchTracking(){
  return list("harvests").reverse().map(h=>{
    const batch=list("batches").find(b=>b.id===h.batchId);
    const unit=referenceName("ponds",batch?.pondId);
    const events=list("catchControls").filter(r=>r.harvestId===h.id).reverse(),last=events[0],held=last?.status==="Held";
    const sales=list("sales").filter(s=>s.harvestId===h.id);
    const reservations=list("salesReservations").filter(r=>r.harvestId===h.id);
    const refs=[unit,h.id,batch?.name,batch?.species,h.date,...reservations.map(r=>r.reference)];
    let sold=0,delivered=0,pending=false;
    const buyers=sales.map(s=>{
      const customer=referenceName("customers",s.customerId);
      const order=list("salesOrders").find(o=>o.id===s.salesOrderId);
      const credits=list("customerCreditNotes").filter(c=>c.saleId===s.id);
      const returned=credits.filter(c=>c.type==="Return").reduce((n,r)=>n+Number(r.weight||0),0);
      sold+=s.weight-returned;
      const received=sumBy("deliveries","saleId",s.id,"weight");
      delivered+=received;
      if(received+returned<s.weight-1e-8)pending=true;
      refs.push(s.reference,customer,order?.reference,...credits.map(c=>c.reference));
      const trucks=list("dispatches").filter(d=>d.saleId===s.id).map(d=>{
        refs.push(d.reference,d.destination,d.vehicle);
        const proof=list("deliveries").filter(p=>p.dispatchId===d.id).map(p=>{
          refs.push(p.reference,p.receivedBy);
          return `<p>Received ${num(p.weight)} kg · ${esc(p.receivedBy)} · ${esc(p.reference)} · ${esc(p.date)}</p>`;
        });
        return `<p>Dispatch ${esc(d.reference)} · ${num(d.weight)} kg · ${esc(d.vehicle)} → ${esc(d.destination)}</p>${proof.join("")}`;
      });
      return `<p><b>${esc(customer)}</b> · ${esc(order?.reference||"No order")} · ${esc(s.reference)}<br>Invoiced ${num(s.weight)} kg · Returned ${num(returned)} kg</p>${trucks.join("")}`;
    });
    const available=Math.max(0,h.weight-sold);
    const isolated=unitIsolated(batch?.pondId);
    const flags=[isolated&&"Unit isolated",held&&"Held",!held&&available>1e-8&&"Uninvoiced",pending&&"Delivery pending"].filter(Boolean);
    const canAct=held?hasPermission("sales.approve")&&last.actorId!==user.id:canWrite("sales")||hasPermission("sales.approve");
    return {id:h.id,last,held,flags,search:refs,csv:[h.id,h.date,unit,batch?.name,batch?.species,h.weight,sold,delivered,held?"Held":"Clear",sales.map(s=>s.reference).join(" / ")],
      html:`<article class="bi-card">
        <small class="${held||isolated?"bi-warn":""}">${flags.join(" · ")||"Fully invoiced"}</small>
        <h3>${esc(batch?.name||"Unlinked batch")} · ${num(h.weight)} kg</h3>
        <p>${esc(unit)} · ${esc(batch?.species)} · ${esc(h.date)}</p><small>Catch ID · ${esc(h.id)}</small>
        <p>Net invoiced ${num(sold)} kg · Delivered ${num(delivered)} kg</p>
        ${reservations.length?`<p>Reservations · ${reservations.map(r=>esc(r.reference)+" ("+num(r.weight)+" kg)").join(", ")}</p>`:""}
        ${buyers.length?`<details><summary>Buyers and delivery records (${buyers.length})</summary>${buyers.join("")}</details>`:""}
        ${events.length?`<details ${held?"open":""}><summary>Hold history (${events.length})</summary>${events.map(e=>`<p><b>${esc(e.status)}</b> · ${esc(e.createdBy)} · ${esc(e.date)}<br>${esc(e.note)}</p>`).join("")}</details>`:""}
        ${canAct?`<div class="bi-tools"><button data-catch="${esc(h.id)}">${held?"Release catch":"Place hold"}</button></div>`:held?"<p>Awaiting independent release</p>":""}
      </article>`};
  }).sort((a,b)=>Number(b.held)-Number(a.held));
}

function supplyDialog(row,stock){
  const farm=selectedFarm,actor=user.id,key=crypto.randomUUID();
  const dialog=fieldSheet(stock?"Count · "+row.item.name:row.held?"Release catch":"Place hold",
    `<form class="bi-form" id="supply-form">
    ${stock?`<label>Physical quantity (${esc(row.item.unit)})<input type="number" name="counted" step="any" min="0" required></label>`:`<small>Catch · ${esc(row.id)}</small>`}
    <label>${stock?"Count notes":row.held?"Release evidence":"Reason for hold"}<textarea name="note" maxlength="240" required></textarea></label>
    <p role="alert"></p><button>Save ${stock?"count":row.held?"release":"hold"}</button></form>`);
  const form=dialog.querySelector("form");
  form.onsubmit=async e=>{
    e.preventDefault();
    const values=Object.fromEntries(new FormData(form));
    const payload=stock?{itemId:row.id,book:row.item.quantity,counted:Number(values.counted)}:
      {harvestId:row.id,status:row.held?"Released":"Held",previousId:row.last?.id||null};
    const button=form.querySelector("button");
    button.disabled=true;
    try{
      await api("/api/records/"+(stock?"stockCounts":"catchControls"),"POST",{...payload,note:values.note},farm,key,actor);
      dialog.close();
      await refresh({silent:true});
    }catch(error){button.disabled=false;form.querySelector("[role=alert]").textContent=error.message}
  };
}
function bindSupply(k){
  const panel=document.querySelector(".supply");
  if(!panel||!["stockDesk","catchDesk"].includes(k))return;
  const stock=k==="stockDesk",rows=stock?stockPlanning():catchTracking();
  const get=id=>panel.querySelector("#supply-"+id);
  let shown=[];
  function paint(){
    const term=get("search").value.trim().toLowerCase(),filter=get("filter").value;
    shown=rows.filter(r=>r.search.join(" ").toLowerCase().includes(term)&&(filter==="All"||r.flags.includes(filter)));
    get("results").innerHTML=`<h2>${shown.length} ${stock?"stock item":"catch record"}${shown.length===1?"":"s"}</h2><div class="bi-grid">${shown.map(r=>r.html).join("")||"<p>No matching records.</p>"}</div>`;
    if(get("export"))get("export").disabled=!shown.length;
  }
  get("search").oninput=paint;
  get("filter").onchange=paint;
  panel.onclick=e=>{
    const b=e.target.closest("button");
    if(!b)return;
    if(b===get("export")){
      const headers=stock?["Item","Unit","On hand","Minimum","Last count","Difference","Count status",...(hasPermission("procurement.read")?["Incoming","Requested","Uncovered"]:[])]:["Catch ID","Date","Unit","Batch","Species","Caught kg","Net invoiced kg","Delivered kg","Status","Invoices"];
      const csv=[headers,...shown.map(r=>r.csv)].map(row=>row.map(v=>'"'+String(v??"").replace(/^(\s*[=+@-])/,"'$1").replaceAll('"','""')+'"').join(",")).join("\r\n");
      download("\uFEFF"+csv,"text/csv;charset=utf-8",k+"-"+today()+".csv");
      return;
    }
    const action=b.dataset;
    const row=shown.find(r=>r.id===(action.count||action.catch||action.adjust||action.order));
    if(!row)return;
    if(action.count||action.catch)return supplyDialog(row,stock);
    openForm(action.adjust?"stockAdjustments":"purchaseRequisitions");
    const input=key=>document.querySelector("#f-"+key);
    input("itemId").value=row.id;
    if(action.adjust){
      const c=row.count;
      input("itemId").dataset.countId=c.id;
      input("direction").value=c.variance>0?"Increase":"Decrease";
      input("quantity").value=Number(Math.abs(c.variance).toFixed(8));
      input("reason").value=("Physical count · "+c.note).slice(0,240);
      if(c.variance<0)input("unitCost").value=0;
    }else{
      input("quantity").value=row.gap>0?row.gap:"";
      input("reason").value=row.gap>0?"Replenish to minimum":"";
    }
  };
  paint();
}
