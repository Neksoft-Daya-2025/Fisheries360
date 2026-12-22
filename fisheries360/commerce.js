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
        "Available",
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
