"use strict";
const field = (key, label, type = "text", source) => ({
  key,
  label,
  type,
  source,
});
const named = [field("name", "Name")];
const when = field("date", "Date", "date");
const amount = field("amount", "Amount (₹)", "number");
const relation = (key, label, source) => field(key, label, "relation", source);
const batch = relation("batchId", "Culture batch", "batches");
const item = relation("itemId", "Stock item", "inventory");
const quantity = field("quantity", "Quantity", "number");
const definitions = {
  stockAdjustments: {
    title: "Stock adjustments",
    group: "Commercial",
    icon: "±",
    description:
      "Reconcile physical stock counts with a reason and balanced value postings.",
    fields: [
      item,
      when,
      field("direction", "Direction", "select", ["Increase", "Decrease"]),
      quantity,
      field(
        "unitCost",
        "Unit value for increases (₹; use 0 for decreases)",
        "number",
      ),
      field("reason", "Adjustment reason"),
    ],
    columns: ["date", "itemId", "direction", "quantity", "costPaise", "reason"],
  },
  portfolio: {
    title: "All farms overview",
    group: "Management",
    icon: "▦",
    description:
      "Consolidated operating view of every farm assigned to your account. Refresh to fetch the latest balances.",
    columns: [
      "name",
      "location",
      "pondCount",
      "liveStock",
      "revenuePaise",
      "expensesPaise",
      "netPaise",
      "cashPaise",
      "receivablePaise",
      "payablePaise",
    ],
  },
  ponds: {
    title: "Ponds, cages & tanks",
    group: "Production",
    icon: "▦",
    description: "Culture units, species and pond-specific oxygen limits.",
    fields: [
      ...named,
      field("species", "Species"),
      field("unitType","Unit type","select",["Pond","Square cage","Tank"]),
      {...field("layoutSlot","Map position (A1 to Z99)"),optional:true},
      {...field("area", "Area (ha) · 36 m² = 0.0036 ha", "number"),min:0.000001,step:0.000001},
      field("oxygenMin", "Minimum oxygen alert (mg/L)", "number"),
    ],
    columns: ["name", "unitType", "layoutSlot", "species", "area", "oxygenMin"],
  },
  batches: {
    title: "Stocking & batches",
    group: "Production",
    icon: "◈",
    description:
      "Start a culture cycle and follow live population through harvest.",
    fields: [
      ...named,
      relation("pondId", "Pond, cage or tank", "ponds"),
      field("species", "Species"),
      when,
      field("stock", "Stocking count", "integer"),
      field("initialWeight", "Initial average weight (g)", "number"),
    ],
    columns: ["name", "pondId", "species", "date", "stock", "live", "closed"],
  },
  samples: {
    title: "Growth sampling",
    group: "Production",
    icon: "↗",
    description: "Record sample size and measured average animal weight.",
    fields: [
      batch,
      when,
      field("sampleCount", "Number sampled", "integer"),
      field("averageWeight", "Average weight (g)", "number"),
    ],
    columns: ["batchId", "date", "sampleCount", "averageWeight"],
  },
  mortality: {
    title: "Mortality",
    group: "Production",
    icon: "◇",
    description: "Record losses without allowing negative live stock.",
    fields: [
      batch,
      when,
      field("count", "Mortality count", "integer"),
      field("reason", "Reason / observation"),
    ],
    columns: ["batchId", "date", "count", "reason"],
  },
  feed: {
    title: "Feeding register",
    group: "Production",
    icon: "≋",
    description:
      "Every new feeding consumes stock and posts its weighted-average cost.",
    fields: [batch, when, item, quantity],
    columns: ["date", "batchId", "itemId", "quantity", "costPaise", "legacy"],
  },
  readings: {
    title: "Water quality",
    group: "Production",
    icon: "◉",
    description:
      "Record measured water conditions; readings are not simulated.",
    fields: [
      relation("pondId", "Pond, cage or tank", "ponds"),
      when,
      field("oxygen", "Dissolved oxygen (mg/L)", "number"),
      field("ph", "pH", "number"),
      field("temperature", "Temperature (°C)", "number"),
      field("ammonia", "Ammonia (mg/L)", "number"),
      field("salinity", "Salinity (ppt)", "number"),
    ],
    columns: [
      "pondId",
      "date",
      "oxygen",
      "ph",
      "temperature",
      "ammonia",
      "salinity",
      "source",
    ],
  },
  treatments: {
    title: "Health & treatments",
    group: "Production",
    icon: "✚",
    description: "Track treatment stock, reasons and harvest withdrawal dates.",
    fields: [
      batch,
      when,
      item,
      quantity,
      field("reason", "Treatment / veterinary protocol"),
      field("withdrawalDate", "Withdrawal ends", "date"),
    ],
    columns: [
      "batchId",
      "date",
      "itemId",
      "quantity",
      "reason",
      "withdrawalDate",
      "costPaise",
    ],
  },
  harvests: {
    title: "Catch register",
    group: "Production",
    icon: "⊞",
    description: "Partial and final harvests with count and saleable weight.",
    fields: [
      batch,
      when,
      field("count", "Animals harvested", "integer"),
      field("weight", "Harvest weight (kg)", "number"),
    ],
    columns: ["batchId", "date", "count", "weight", "unsold"],
  },
  inventory: {
    title: "Inventory",
    group: "Commercial",
    icon: "▧",
    description:
      "Stock quantities, reorder levels and weighted-average valuation.",
    fields: [
      ...named,
      field("category", "Category", "select", [
        "Feed",
        "Treatment",
        "Consumables",
      ]),
      field("unit", "Unit (use kg for feed)"),
      quantity,
      field("minimum", "Reorder level", "number"),
      field("unitCost", "Opening unit cost (₹)", "number"),
    ],
    columns: [
      "name",
      "category",
      "unit",
      "quantity",
      "minimum",
      "valuePaise",
      "stockStatus",
    ],
  },
  suppliers: {
    title: "Suppliers",
    group: "Commercial",
    icon: "♧",
    description: "Supplier contacts and outstanding purchase bills.",
    fields: [...named, field("contact", "Contact details")],
    columns: ["name", "contact", "payable"],
  },
  purchases: {
    title: "Purchase receipts",
    group: "Commercial",
    icon: "↓",
    description:
      "Received purchases increase stock and create supplier payables.",
    fields: [
      relation("supplierId", "Supplier", "suppliers"),
      when,
      item,
      quantity,
      field("unitCost", "Cost per unit (₹)", "number"),
      field("reference", "Supplier bill reference"),
    ],
    columns: [
      "date",
      "reference",
      "supplierId",
      "itemId",
      "quantity",
      "amountPaise",
      "outstandingPurchase",
    ],
  },
  payments: {
    title: "Supplier payments",
    group: "Commercial",
    icon: "↙",
    description:
      "Settle a specific supplier bill, with overpayment protection.",
    fields: [
      relation("purchaseId", "Purchase bill", "purchases"),
      when,
      amount,
    ],
    columns: ["date", "purchaseId", "amountPaise"],
  },
  customers: {
    title: "Customers",
    group: "Commercial",
    icon: "♙",
    description: "Customer contacts and outstanding sales invoices.",
    fields: [...named, field("contact", "Contact details")],
    columns: ["name", "contact", "receivable"],
  },
  sales: {
    title: "Sales invoices",
    group: "Commercial",
    icon: "↑",
    description:
      "Sell available harvested stock and create customer receivables.",
    fields: [
      relation("customerId", "Customer", "customers"),
      relation("harvestId", "Harvest lot", "harvests"),
      when,
      field("weight", "Sale weight (kg)", "number"),
      field("unitPrice", "Price per kg (₹)", "number"),
      field("reference", "Invoice reference"),
    ],
    columns: [
      "date",
      "reference",
      "customerId",
      "harvestId",
      "weight",
      "amountPaise",
      "outstandingSale",
    ],
  },
  receipts: {
    title: "Customer receipts",
    group: "Commercial",
    icon: "↗",
    description: "Receive payment against an invoice, without over-collection.",
    fields: [relation("saleId", "Sales invoice", "sales"), when, amount],
    columns: ["date", "saleId", "amountPaise"],
  },
  expenses: {
    title: "Operating expenses",
    group: "Finance",
    icon: "₹",
    description: "Paid expenses post directly to the accounting journal.",
    fields: [
      when,
      field("category", "Category", "select", [
        "Electricity",
        "Fuel",
        "Repairs",
        "Transport",
        "Rent",
        "Other",
      ]),
      field("description", "Description"),
      amount,
    ],
    columns: ["date", "category", "description", "amountPaise"],
  },
  funds: {
    title: "Capital & funding",
    group: "Finance",
    icon: "⊕",
    description: "Record owner contributions to the farm cash / bank account.",
    fields: [when, field("description", "Description"), amount],
    columns: ["date", "description", "amountPaise"],
  },
  journal: {
    title: "Accounting journal",
    group: "Finance",
    icon: "▤",
    description:
      "System-generated double-entry postings in INR. Transactions are append-only.",
    columns: ["date", "account", "debitPaise", "creditPaise", "sourceId"],
  },
  employees: {
    title: "Employees",
    group: "People & equipment",
    icon: "♙",
    description: "Farm staff and agreed daily wage rates.",
    fields: [
      ...named,
      field("jobTitle", "Role / job title"),
      field("contact", "Contact details"),
      field("dailyRate", "Daily wage rate (₹)", "number"),
    ],
    columns: ["name", "jobTitle", "contact", "dailyRatePaise"],
  },
  attendance: {
    title: "Attendance",
    group: "People & equipment",
    icon: "☑",
    description: "One attendance entry per employee per day.",
    fields: [
      relation("employeeId", "Employee", "employees"),
      when,
      field("status", "Attendance", "select", ["Present", "Absent", "Leave"]),
    ],
    columns: ["date", "employeeId", "status"],
  },
  payroll: {
    title: "Wage payments",
    group: "People & equipment",
    icon: "₹",
    description:
      "Record approved paid wages. Overlapping employee pay periods are blocked.",
    fields: [
      relation("employeeId", "Employee", "employees"),
      field("periodStart", "Period starts", "date"),
      field("periodEnd", "Period ends", "date"),
      when,
      amount,
      field("note", "Approval / calculation note"),
    ],
    columns: [
      "employeeId",
      "periodStart",
      "periodEnd",
      "date",
      "amountPaise",
      "note",
    ],
  },
  assets: {
    title: "Asset register",
    group: "People & equipment",
    icon: "⚙",
    description: "Equipment acquisitions post to fixed assets and cash / bank.",
    fields: [
      ...named,
      field("category", "Equipment category"),
      field("serial", "Serial / asset tag"),
      when,
      amount,
    ],
    columns: ["name", "category", "serial", "date", "amountPaise"],
  },
  maintenance: {
    title: "Maintenance",
    group: "People & equipment",
    icon: "⚒",
    description: "Schedule equipment service. Leave the interval blank for a one-off job. Record work and parts on the service board.",
    fields: [
      relation("assetId", "Asset", "assets"),
      field("name", "Maintenance activity"),
      field("dueDate", "Due date", "date"),
      field("owner", "Responsible person"),
      {...field("intervalDays","Repeat after completion (days, optional)","integer"),min:1,max:3650,optional:true},
    ],
    columns: ["name", "assetId", "dueDate", "owner", "status"],
  },
  tasks: {
    title: "Tasks & activities",
    group: "People & equipment",
    icon: "☑",
    description: "Assign and track pond-level work.",
    fields: [
      field("name", "Activity"),
      relation("pondId", "Pond, cage or tank", "ponds"),
      field("dueDate", "Due date", "date"),
      field("owner", "Assigned to"),
    ],
    columns: ["name", "pondId", "dueDate", "owner", "status"],
  },
  devices: {
    title: "IoT device registry",
    group: "Management",
    icon: "⌁",
    description:
      "Register devices and issue tokens for the local HTTP gateway. Hardware-specific protocol adapters are required.",
    fields: [
      ...named,
      relation("pondId", "Pond, cage or tank", "ponds"),
      field("protocol", "Protocol", "select", [
        "HTTP gateway",
        "MQTT adapter",
        "Manual",
      ]),
    ],
    columns: ["name", "pondId", "protocol", "status"],
  },
  audit: {
    title: "Audit trail",
    group: "Management",
    icon: "▱",
    description:
      "Server-recorded changes with user, timestamp and record reference.",
    columns: ["at", "actor", "action", "register", "recordId"],
  },
  farms: {
    title: "Farm management",
    group: "Management",
    icon: "▦",
    description: "Independent farm workspaces with INR accounting.",
    fields: [...named, field("location", "Location")],
    columns: ["name", "location"],
  },
  users: {
    title: "Users & permissions",
    group: "Management",
    icon: "♧",
    description:
      "Admins manage all farms. Other users receive explicit farm assignments.",
    fields: [
      field("name", "Username"),
      field("password", "Password (12+ characters)", "password"),
      field("role", "Role", "select", [
        "manager",
        "operator",
        "viewer",
        "accountant",
        "approver",
        "auditor",
        "admin",
      ]),
      field("farms", "Farm access", "farms"),
    ],
    columns: ["name", "role", "farms", "disabled"],
  },
};
const labels = {
  revenuePaise: "Revenue",
  expensesPaise: "Expenses",
  netPaise: "Operating result",
  cashPaise: "Cash / bank",
  receivablePaise: "Receivables",
  payablePaise: "Payables",
  pondCount: "Ponds",
  liveStock: "Live stock",
  disabled: "Account status",
  pondId: "Unit",
  unitType: "Unit type",
  layoutSlot: "Position",
  batchId: "Batch",
  itemId: "Stock item",
  supplierId: "Supplier",
  customerId: "Customer",
  purchaseId: "Purchase bill",
  saleId: "Invoice",
  harvestId: "Harvest lot",
  employeeId: "Employee",
  assetId: "Asset",
  amountPaise: "Amount",
  costPaise: "Cost",
  valuePaise: "Stock value",
  unitCostPaise: "Unit cost",
  dailyRatePaise: "Daily wage",
  debitPaise: "Debit",
  creditPaise: "Credit",
  initialWeight: "Initial wt (g)",
  averageWeight: "Avg wt (g)",
  sampleCount: "Sample size",
  oxygenMin: "DO alert limit",
  temperature: "Temp °C",
  oxygen: "DO mg/L",
  ammonia: "NH₃ mg/L",
  salinity: "Salinity ppt",
  ph: "pH",
  stock: "Stocked",
  live: "Live count",
  closed: "Cycle status",
  unsold: "Unsold kg",
  payable: "Payable",
  receivable: "Receivable",
  stockStatus: "Stock status",
  outstandingPurchase: "Outstanding",
  outstandingSale: "Outstanding",
  periodStart: "From",
  periodEnd: "To",
  dueDate: "Due",
  withdrawalDate: "Withdrawal ends",
  createdAt: "Created",
  createdBy: "Recorded by",
  at: "Timestamp",
  recordId: "Record reference",
  sourceId: "Source reference",
  legacy: "Record type",
  jobTitle: "Job title",
};
const relationSources = {
  pondId: "ponds",
  batchId: "batches",
  itemId: "inventory",
  supplierId: "suppliers",
  customerId: "customers",
  purchaseId: "purchases",
  saleId: "sales",
  harvestId: "harvests",
  employeeId: "employees",
  assetId: "assets",
};
function money(value) {
  if (value === undefined || value === null) return "Restricted";
  return new Intl.NumberFormat("en-IN", {
    style: "currency",
    currency: "INR",
    maximumFractionDigits: 2,
  }).format((Number(value) || 0) / 100);
}
function unitTypeLabel(unit) {
  return ["Pond", "Square cage", "Tank"].includes(unit.unitType) ? unit.unitType : "Type not set";
}
function list(k) {
  if (k === "ponds" && Array.isArray(data?.ponds)) {
    return data.ponds.filter(p => typeof p?.id === "string" && p.id.trim() &&
      typeof p.name === "string" && p.name.trim() && !p.reversed && !p.archived && !p.deleted);
  }
  return Array.isArray(data?.[k]) ? data[k].filter((r) => !r.reversed) : [];
}
function referenceName(source, id) {
  const r = (source === "farms" ? farms : data?.[source] || []).find(
    (r) => String(r.id) === String(id),
  );
  if (!r) return "Legacy / unlinked";
  if (source === "bankStatements")
    return [r.date, r.reference, r.direction, money(r.amountPaise)].join(" · ");
  if (source === "journal")
    return [r.date, r.account, money(r.debitPaise - r.creditPaise), String(r.id).slice(0,8)].join(" · ");
  if (source === "budgets") return r.month + " · " + r.category;
  if (r.name) return r.name;
  if (r.reference) return r.reference;
  return (r.date || "Lot") + " · " + String(r.id).slice(0, 8);
}
function sumBy(k, link, id, field) {
  return list(k)
    .filter((r) => r[link] === id)
    .reduce((s, r) => s + Number(r[field] || 0), 0);
}
function liveCount(batch) {
  return (
    Number(batch.stock) -
    sumBy("mortality", "batchId", batch.id, "count") -
    sumBy("harvests", "batchId", batch.id, "count")
  );
}
function outstanding(kind, r) {
 const key=kind==="purchases"?"purchaseId":"saleId",notes=kind==="purchases"?"supplierDebitNotes":"customerCreditNotes",settlements=kind==="purchases"?"payments":"receipts",refunds=kind==="purchases"?"supplierRefunds":"customerRefunds";
 return Number(r.amountPaise)+list("invoiceTaxes").filter(t=>t.sourceKind===kind&&t.sourceId===r.id&&!t.reversed).reduce((s,t)=>s+(t.treatment==="Supplier withholding"?-1:1)*Number(t.amountPaise),0)-sumBy(notes,key,r.id,"amountPaise")-sumBy(settlements,key,r.id,"amountPaise")+sumBy(refunds,key,r.id,"amountPaise");
}

function valueFor(k, r, c) {
  if(k==="ponds" && c==="area")return Number(r.area).toLocaleString("en-IN",{maximumFractionDigits:6});
  if(k==="ponds" && c==="unitType")return unitTypeLabel(r);
  const monitored=monitoringValue(k,r,c);if(monitored!==undefined)return monitored;
  const financial=financeValue(k,r,c);if(financial!==undefined)return financial;
  const commerce = commerceValue(k, r, c);
  if (commerce !== undefined) return commerce;
  if (c === "postingStatus") return r.reversed ? "Reversed" : "Posted";
  if (k === "devices" && c === "status") {
    const latest = list("readings")
      .filter((x) => x.deviceId === r.id)
      .sort((a, b) => b.createdAt.localeCompare(a.createdAt))[0];
    return !latest
      ? "Not connected"
      : Date.now() - Date.parse(latest.createdAt) < 300000
        ? "Gateway active"
        : "Gateway stale";
  }
  if (c==="sourceId" && r.sourceKind && ["expenses","feed","treatments","sales","purchases"].includes(r.sourceKind))
    return referenceName(r.sourceKind,r[c]);
  if (relationSources[c] && !r[c] && !r.legacy)return "—";
  if (relationSources[c])
    return (
      referenceName(relationSources[c], r[c]) +
      (r.legacy && c === "batchId" ? " · " + (r.pond || "") : "")
    );
  if (c === "live") return num(liveCount(r));
  if (c === "closed")
    return r.closed
      ? "Harvested"
      : liveCount(r) > 0
        ? "Active"
        : "No live stock";
  if (c === "unsold")
    return Math.max(
      0,
      Number(r.weight) - sumBy("sales", "harvestId", r.id, "weight"),
    );
  if (c === "outstandingPurchase") return money(outstanding("purchases", r));
  if (c === "outstandingSale") return money(outstanding("sales", r));
  if (c === "payable" || c === "receivable") {
    const kind = c === "payable" ? "purchases" : "sales",
      key = c === "payable" ? "supplierId" : "customerId";
    return money(
      list(kind)
        .filter((x) => x[key] === r.id)
        .reduce((s, x) => s + outstanding(kind, x), 0),
    );
  }
  if (c === "stockStatus")
    return Number(r.quantity) < Number(r.minimum) ? "Low stock" : "Available";
  if (c === "legacy") return r.legacy ? "Legacy · no stock posting" : "Posted";
  if (c === "farms")
    return (r.farms || []).map((id) => referenceName("farms", id)).join(", ");
  if (c === "disabled") return r.disabled ? "Disabled" : "Active";
  if (c.endsWith("Paise")) return money(r[c]);
  if (typeof r[c] === "number") return num(r[c]);
  return r[c] ?? "—";
}
function displayCell(k, r, c) {
  if (["createdAt","updatedAt","at"].includes(c) && r[c])return esc(readingTime(r[c]));
  const value = valueFor(k, r, c);
  if (c === "closed" || c === "stockStatus" || c === "status")
    return badge(
      value,
      ["Pending", "Low stock", "Not connected", "Absent", "Gateway stale", "Rejected", "Overdue", "Offline"].includes(value)
        ? "warn"
        : "",
    );
  return esc(value);
}
function columnLabel(c){
  if(labels[c])return labels[c];
  const words=c.replace(/Paise$/,"").replace(/([a-z])([A-Z])/g,"$1 $2").replace(/ Id$/," ID");
  return words[0].toUpperCase()+words.slice(1);
}
function rowsTable(k, rows, columns, interactive = true) {
  const def = definitions[k];
  const headers = columns.map(
    (c) => columnLabel(c),
  );
  if (interactive) headers.push("Actions");
  return table(
    headers,
    rows.map((r) => {
      const cells = columns.map((c) => displayCell(k, r, c));
      if (interactive)
        cells.push(
          `<button class="text-button" data-view="${esc(r.id)}">View</button>${k === "devices" && hasPermission("devices.update") ? `<button class="text-button" data-device-key="${esc(r.id)}">Issue / rotate token</button>` : ""}${k === "users" && canWrite(k) && r.id !== user.id ? ` <button class="text-button" data-access="${esc(r.id)}">${r.disabled ? "Enable" : "Disable"}</button>` : ""}${["costCentres", "projects", "ponds", "suppliers", "customers", "employees", "farms", "users"].includes(k) && canUpdate(k) ? ` <button class="text-button" data-edit="${esc(r.id)}">Edit</button>` : ""}${k==="maintenance"?'<a href="#serviceBoard">Service board</a>':""}${k==="tasks" && canUpdate(k) ? ` <button class="text-button" data-status="${esc(r.id)}">${r.status === "Completed" ? "Reopen" : "Complete"}</button>` : ""}`,
        );
      return cells;
    }),
  );
}
function latestReading(pond) {
  return list("readings")
    .filter((r) => r.pondId === pond.id)
    .sort(
      (a, b) =>
        (b.date || "").localeCompare(a.date || "") ||
        (b.createdAt || "").localeCompare(a.createdAt || ""),
    )[0];
}
function journalBalances() {
  const balances = {};
  for (const r of list("journal")) {
    const a = (balances[r.account] ??= { debit: 0, credit: 0 });
    a.debit += Number(r.debitPaise);
    a.credit += Number(r.creditPaise);
  }
  return balances;
}
function farmSummary() {
  if (!hasPermission("finance.read"))
    return {
      income: null,
      costs: null,
      net: null,
      receivable: null,
      payable: null,
      cash: null,
    };
  const {income,costs,net}=profitTotals();
  return {
    income,
    costs,
    net: income - costs,
    receivable: list("sales").reduce((s, r) => s + outstanding("sales", r), 0),
    payable: list("purchases").reduce(
      (s, r) => s + outstanding("purchases", r),
      0,
    ),
    cash:bankCashTotal(),
  };
}
function metric(label, value, note, icon = "◈") {
  return `<article class="card stat kpi-tile"><div class="stat-top"><span>${label}</span><span class="stat-icon">${uiIcon(icon === "₹" ? "money" : icon === "↗" ? "trend" : icon === "▦" ? "water" : "chart")}</span></div><div class="stat-value">${value}</div><div class="stat-note">${note}</div></article>`;
}
// SmartHR dashboard cards use the selected farm's visible batches only.
function productionCharts(active) {
  const colors = ["#F26522", "#0C4B5E", "#03A472", "#6554C0", "#F6B434", "#448AE6"];
  const species = new Map(), weights = new Map();
  for (const batch of active) {
    const label = batch.species || "Unspecified";
    species.set(label, (species.get(label) || 0) + liveCount(batch));
    weights.set(batch.id, new Map());
  }
  for (const sample of list("samples")) {
    const series = weights.get(sample.batchId);
    if (!series || !sample.date || !Number.isFinite(sample.averageWeight)) continue;
    const previous = series.get(sample.date);
    if (!previous || sample.createdAt >= previous.createdAt) series.set(sample.date, sample);
  }
  const stock = [...species].sort((a,b) => b[1] - a[1]);
  const total = stock.reduce((sum, [,count]) => sum + count, 0);
  let offset = 0;
  const segments = stock.map(([,count],i) => {
    const start = offset;
    offset += count / total * 100;
    return `${colors[i % colors.length]} ${start}% ${offset}%`;
  });
  const legend = stock.map(([name,count],i) =>
    `<li><span style="background:${colors[i % colors.length]}"></span>${esc(name)}<b>${num(count)}</b></li>`
  ).join("");
  const batch = active.reduce((best, b) =>
    !best || weights.get(b.id).size > weights.get(best.id).size ? b : best, null);
  const samples = batch ? [...weights.get(batch.id).values()]
    .sort((a,b) => a.date.localeCompare(b.date)).slice(-12) : [];
  let graph = '<p class="empty">Record growth samples on two dates to see the weight trend.</p>';
  if (samples.length > 1) {
    const max = Math.max(4, Math.ceil(Math.max(...samples.map(r => r.averageWeight)) / 4) * 4);
    const first = Date.parse(samples[0].date), last = Date.parse(samples.at(-1).date);
    const x = r => 50 + 520 * (Date.parse(r.date) - first) / (last - first);
    const y = r => 182 - 160 * r.averageWeight / max;
    const point = r => `${x(r)},${y(r)}`;
    const line = samples.map(point).join(" ");
    const ticks = Array.from({length:5},(_,i) =>
      `<path d="M50 ${182-i*40}h520" stroke="#e6e9ed" stroke-dasharray="4 4"/><text x="43" y="${186-i*40}" text-anchor="end">${num(max*i/4)}</text>`).join("");
    const dots = samples.map(r =>
      `<circle cx="${x(r)}" cy="${y(r)}" r="4" fill="#F26522" stroke="white" stroke-width="2"><title>${esc(r.date)} · ${num(r.averageWeight)} g</title></circle>`).join("");
    const dates = [samples[0],samples.at(-1)].map((r,i) =>
      `<text x="${i ? 570 : 50}" y="207" text-anchor="${i ? "end" : "start"}">${esc(r.date)}</text>`).join("");
    graph = `<svg class="growth-plot" viewBox="0 0 595 218" role="img" aria-label="${esc(batch.name)} average weight from ${num(samples[0].averageWeight)} to ${num(samples.at(-1).averageWeight)} grams">
      <defs><linearGradient id="weight-fill" x2="0" y2="1"><stop stop-color="#F26522" stop-opacity=".22"/><stop offset="1" stop-color="#F26522" stop-opacity=".01"/></linearGradient></defs>
      ${ticks}<polygon points="50,182 ${line} 570,182" fill="url(#weight-fill)"/><polyline points="${line}" fill="none" stroke="#F26522" stroke-width="3"/>${dots}${dates}</svg>`;
  }
  return `<div class="production-charts">
    <section class="card"><div class="chart-head"><h2>Average weight (g)</h2><a href="#samples">Growth samples</a></div>
      ${samples.length ? `<div class="chart-caption-row"><span>${esc(batch.name)} · ${samples.length} sample dates</span><b>${num(samples.at(-1).averageWeight)} g</b></div>` : ""}
      ${graph}</section>
    <section class="card"><div class="chart-head"><h2>Stock by species</h2><a href="#batches">All batches</a></div>
      ${total ? `<div class="stock-distribution"><div class="stock-ring" style="background:conic-gradient(${segments.join(",")})"><div><b>${num(total)}</b> Live fish</div></div><ul>${legend}</ul></div>`
        : '<p class="empty">No active stock recorded.</p>'}</section>
    </div>`;
}
function dashboard() {
  const s = farmSummary();
  const finance = hasPermission("finance.read");
  const audit = hasPermission("audit.read");
  if (!hasPermission("production.read")) {
    return `${roleHome()}${renewalReminders()}<section class="panel"><h2>Farm workspace</h2><div class="actions">${["tasks","inventory","iot","employees","reports","documents","myWorkspace"].filter(canReadModule).map(k => `<a class="text-button" href="#${k}">${esc(definitions[k]?.title || "Performance & reports")} →</a>`).join("")}</div></section>`;
  }
  const unitIds = new Set(list("ponds").map(p => p.id));
  const active = list("batches").filter(b => unitIds.has(b.pondId) && !b.closed && liveCount(b) > 0);
  const low = list("inventory").filter((i) => i.quantity < i.minimum);
  const oxygen = list("ponds")
    .map((p) => ({ pond: p, reading: latestReading(p) }))
    .filter((x) => x.reading && Number.isFinite(x.reading.oxygen) && x.reading.oxygen < x.pond.oxygenMin);
  const alerts = [
    ...oxygen.map((x) => [
      x.pond.name + " · Low oxygen",
      `${x.reading.oxygen} mg/L recorded on ${x.reading.date}; configured limit ${x.pond.oxygenMin} mg/L.`,
    ]),
    ...low.map((i) => [
      i.name + " · Low stock",
      `${num(i.quantity)} ${i.unit} remaining. Reorder level ${num(i.minimum)}.`,
    ]),
  ];
  return `${waterPreviewPanel()}<div class="stats">${metric("Active culture batches", num(active.length), `${list("ponds").length} registered units`, "▦")}${metric("Live population", num(active.reduce((n, b) => n + liveCount(b), 0)), "Recorded stocking minus losses and harvests")}${finance ? `${metric("Customer receivables", money(s.receivable), "Outstanding sales invoices", "₹")}${metric("Operating result", money(s.net), "Recorded revenue less posted expenses", "↗")}` : `${metric("Water readings",num(list("readings").filter(r => unitIds.has(r.pondId)).length),"Across registered units","▦")}${metric("Growth samples",num(list("samples").length),"Recorded across all batches","↗")}`}</div>${monitoringSummary()}${productionCharts(active)}<div class="two-col"><section class="panel"><div class="section-head"><div><h2>Production overview</h2><small>Measured records · selected farm</small></div><a class="text-button" href="#batches">All batches →</a></div>${
    active.length
      ? table(
          ["Batch / unit", "Live count", "Latest avg wt", "Recorded feed"],
          active.map((b) => {
            const sample = list("samples")
              .filter((x) => x.batchId === b.id)
              .sort(
                (a, b) =>
                  b.date.localeCompare(a.date) ||
                  b.createdAt.localeCompare(a.createdAt),
              )[0];
            return [
              `<strong>${esc(b.name)}</strong><small>${esc(referenceName("ponds", b.pondId))}</small>`,
              num(liveCount(b)),
              num(sample?.averageWeight ?? b.initialWeight) + " g",
              num(sumBy("feed", "batchId", b.id, "quantity")) + " kg",
            ];
          }),
        )
      : '<div class="empty">Start a batch from Stocking & batches to track a new culture cycle.<br>Earlier pond and feed records remain available as legacy data.</div>'
  }</section><section class="panel"><div class="section-head"><h2>Needs attention</h2><span class="count">${alerts.length} alerts</span></div>${alerts.length ? alerts.map((a) => `<div class="alert"><span class="alert-icon">!</span><div><strong>${esc(a[0])}</strong><p>${esc(a[1])}</p></div></div>`).join("") : '<p class="subtitle">No stock or oxygen alerts from recorded data.</p>'}<p class="chart-caption">${list("ponds").filter((p) => !latestReading(p)).length} registered units without water readings. Connection freshness and calibration status are shown in Water & IoT monitor.</p></section></div><div class="${finance && audit ? "two-col" : ""}">${finance ? `<section class="panel"><div class="section-head"><h2>Farm accounts</h2><a class="text-button" href="#reports">Reports →</a></div><div class="account-grid"><div><small>Recorded revenue</small><strong>${money(s.income)}</strong></div><div><small>Posted expenses</small><strong>${money(s.costs)}</strong></div><div><small>Supplier payables</small><strong>${money(s.payable)}</strong></div><div><small>Cash / bank ledger</small><strong>${money(s.cash)}</strong></div></div><p class="chart-caption">All-time ledger figures; excludes legacy unvalued stock and statutory tax adjustments.</p></section>` : ""}${audit ? `<section class="panel"><div class="section-head"><h2>Recent activity</h2><a class="text-button" href="#audit">Audit trail →</a></div>${
    list("audit")
      .slice(-4)
      .reverse()
      .map(
        (a) =>
          `<div class="activity"><span class="activity-dot"></span><div><strong>${esc(a.actor)}</strong> ${esc(a.action.toLowerCase())} ${esc(definitions[a.register]?.title || a.register)}<small>${esc(a.at?.slice(0, 16).replace("T", " "))} UTC</small></div></div>`,
      )
      .join("") ||
    '<p class="subtitle">Your farm activity will appear here.</p>'
  }</section>` : ""}</div>${harvestHome()}${renewalReminders()}
  <details id="overview-tools" data-farm="${esc(selectedFarm)}">
    <summary>More farm tools</summary>
    ${weatherStrip()}${roleHome()}${farmBoard(false)}
  </details>`;
}
function reports() {
  const s = farmSummary(),
    balances = journalBalances();
  return `<div class="stats">${metric("Revenue", money(s.income), "Posted sales")}${metric("Expenses", money(s.costs), "Feed, treatments, wages and operating costs")}${metric("Operating result", money(s.net), "Posted income less recorded expenses")}${metric("Harvested", num(list("harvests").reduce((n, h) => n + h.weight, 0)) + " <small>kg</small>", "Recorded harvest weight")}</div><section class="panel"><div class="section-head"><h2>Culture performance</h2><small>Current recorded stock and sampling</small></div>${table(
    [
      "Batch",
      "Live / stocked",
      "Survival¹",
      "Biomass estimate",
      "Feed / biomass gain²",
    ],
    list("batches").map((b) => {
      const live = liveCount(b),
        sample = list("samples")
          .filter((x) => x.batchId === b.id)
          .sort(
            (a, b) =>
              b.date.localeCompare(a.date) ||
              b.createdAt.localeCompare(a.createdAt),
          )[0];
      const biomass =
        (live * (sample?.averageWeight ?? b.initialWeight)) / 1000;
      const gain =
        biomass +
        sumBy("harvests", "batchId", b.id, "weight") -
        (b.stock * b.initialWeight) / 1000;
      return [
        esc(b.name),
        num(live) + " / " + num(b.stock),
        (
          ((live + sumBy("harvests", "batchId", b.id, "count")) / b.stock) *
          100
        ).toFixed(1) + "%",
        num(biomass) + " kg",
        gain > 0
          ? (sumBy("feed", "batchId", b.id, "quantity") / gain).toFixed(2)
          : "Insufficient growth data",
      ];
    }),
  )}<p class="chart-caption">¹ Includes harvested animals. ² Estimated FCR using latest sample, remaining biomass and harvested weight; depends on accurate samples and excludes legacy feeding.</p></section><section class="panel report-space"><div class="section-head"><h2>Trial balance · INR</h2><small>System-generated double-entry journal</small></div>${table(
    ["Account", "Debit balance", "Credit balance"],
    Object.entries(balances)
      .sort()
      .map(([name, r]) => [
        esc(name),
        money(Math.max(0, r.debit - r.credit)),
        money(Math.max(0, r.credit - r.debit)),
      ])
      .concat([
        [
          "<strong>Total</strong>",
          money(
            Object.values(balances).reduce(
              (s, r) => s + Math.max(0, r.debit - r.credit),
              0,
            ),
          ),
          money(
            Object.values(balances).reduce(
              (s, r) => s + Math.max(0, r.credit - r.debit),
              0,
            ),
          ),
        ],
      ]),
  )}<p class="chart-caption">Opening inventory uses supplied opening values. Harvest stock is quantity-tracked, not capitalized. Depreciation posts through approved schedules. GST/TDS and statutory payroll calculations are not automated.</p></section>`;
}
