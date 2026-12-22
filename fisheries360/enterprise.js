let mfaStatus={}, mfaEnrollment=null, mfaRecovery=[];
"use strict";
let documentPage = 1,
  documentStatus = "",
  documentFarm = null;
let approvalDocs = [],
  roleDefinitions = [],
  permissionCatalog = [],
  memberships = [],
  periodRows = [],
  sessionRows = [],
  securityData = { events: [] },
  editingDocument = null,
  formRequestKey = null,
  enterpriseModalHandler = null;
const permissionResource = {
  ponds: "production",
  batches: "production",
  samples: "production",
  mortality: "production",
  feed: "production",
  readings: "production",
  treatments: "production",
  harvests: "production",
  inventory: "inventory",
  stockAdjustments: "inventory",
  suppliers: "procurement",
  purchases: "procurement",
  payments: "procurement",
  customers: "sales",
  sales: "sales",
  receipts: "sales",
  expenses: "finance",
  funds: "finance",
  journal: "finance",
  reversals: "finance",
  employees: "people",
  payroll: "people",
  attendance: "attendance",
  assets: "assets",
  maintenance: "assets",
  tasks: "work",
  devices: "devices",
  audit: "audit",
};
const controlledKinds = [
  "purchases",
  "payments",
  "sales",
  "receipts",
  "expenses",
  "funds",
  "payroll",
  "assets",
  "stockAdjustments",
];
Object.assign(definitions, {
  documents: {
    title: "Approvals & posting",
    group: "Governance",
    icon: "✓",
    control: true,
    description:
      "Draft, submit, independently approve and post controlled transactions.",
  },
  roleMatrix: {
    title: "Roles & permissions",
    group: "Governance",
    icon: "▦",
    control: true,
    adminOnly: true,
    description:
      "Explicit resource/action permissions. Built-in roles are protected; create custom roles as needed.",
  },
  memberships: {
    title: "Farm role assignments",
    group: "Governance",
    icon: "♧",
    control: true,
    adminOnly: true,
    description: "Apply a role within a farm already assigned to the user.",
  },
  periods: {
    title: "Financial periods",
    group: "Governance",
    icon: "▤",
    control: true,
    description:
      "Close completed calendar months. Reopening requires a separate permission and reason.",
  },
  securityCenter: {
    title: "Security & sessions",
    group: "Governance",
    icon: "◈",
    control: true,
    description:
      "Review active sessions and revoke access. Administrators can export a full database backup.",
  },
  securityEvents: {
    title: "Security event ledger",
    group: "Governance",
    icon: "▱",
    control: true,
    adminOnly: true,
    description:
      "Append-only, hash-chained security and financial-control events.",
  },
  reversals: {
    title: "Posted reversals",
    group: "Finance",
    icon: "↶",
    description:
      "Original records are preserved. Corrections require independent approval.",
    columns: ["date", "kind", "sourceId", "reason", "createdBy"],
  },
});
function hasPermission(permission) {
  if (user?.role === "admin") return true;
  const p = data?.access?.permissions;
  return Array.isArray(p) && (p.includes("*") || p.includes(permission));
}
function canReadModule(k) {
 if(k==="farmTools")return canReadModule("overview");
  if(k==="catchDesk")return hasPermission("production.read")&&hasPermission("sales.read");
 if(["monitoring","fishMonitoring"].includes(k))return hasPermission("production.read");
 if(k==="weather")return hasPermission("production.read")&&hasPermission("devices.read");
 if(k==="payslips")return hasPermission("people.read");
 if(["bankReport","financialStatements","bankStatementImports"].includes(k))return hasPermission("finance.read");
 if(k==="returnsReport")return hasPermission("sales.read");
  if (["ageing", "budgetReport"].includes(k))
    return hasPermission("finance.read");
  if (["users", "farms"].includes(k) || definitions[k]?.adminOnly)
    return user?.role === "admin";
  if (["overview", "portfolio", "securityCenter", "documents"].includes(k))
    return true;
  if (k === "periods") return hasPermission("periods.read");
  if (k === "reports") return hasPermission("finance.read");
  const resource = permissionResource[k];
  return !resource || hasPermission(resource + ".read");
}
function canBackupFarm() {
  const resources = new Set(Object.values(permissionResource));
  return hasPermission("backups.export") &&
    [...resources].every(resource => hasPermission(resource + ".read"));
}
function canExport(k) {
  if (["farms", "users"].includes(k)) return user?.role === "admin";
  if (k === "portfolio") return hasPermission("finance.export");
  return hasPermission(permissionResource[k] + ".export");
}
function canUpdate(k) {
  if (["farms", "users"].includes(k)) return user?.role === "admin";
  return hasPermission(permissionResource[k] + ".update");
}
function isControlled(k, payload) {
  return (
    controlledKinds.includes(k) ||
    (k === "inventory" && Number(payload.quantity) > 0)
  );
}
function resetEnterpriseForm() {
  editingDocument = null;
  formRequestKey = crypto.randomUUID();
}
async function loadEnterprise() {
  const loadingUser=user,loadingFarm=selectedFarm;
  if (documentFarm !== selectedFarm) {
    documentPage = 1;
    documentStatus = "";
  }
  const admin = user.role === "admin";
  const [docs, sessions, periods, roles, grants, events, mfa, setup, outlook, ownWorkspace, leaveQueue, personal, team] = await Promise.all([
    api(
      "/api/documents?" +
        new URLSearchParams({
          page: String(documentPage),
          status: documentStatus,
        }),
    ),
    api("/api/sessions"),
    hasPermission("periods.read") ? api("/api/periods") : [],
    admin ? api("/api/roles") : { roles: [], catalog: [] },
    admin ? api("/api/memberships") : [],
    admin ? api("/api/security-events") : { events: [] },
    api("/api/mfa"),
    hasPermission("setup.read") ? api("/api/onboarding") : {steps:[],currentStep:0,version:0},
    hasPermission("production.read") ? api("/api/harvest-outlook") : [],
    api("/api/employee/own"),
    hasPermission("people.read") ? api("/api/employee/leave") : [],
    api("/api/account"),
    admin ? api("/api/users/invitations") : {invites:[],history:[]},
  ]);
  if(loadingUser!==user||loadingFarm!==selectedFarm)return;
  accountData=personal;
  teamData=team;
  applyAppearance();
  approvalDocs = docs;
  documentFarm = selectedFarm;
  sessionRows = sessions;
  periodRows = periods;
  roleDefinitions = roles.roles;
  permissionCatalog = roles.catalog;
  memberships = grants;
  securityData = events;
  mfaStatus=mfa;
  onboardingData=setup;
  harvestRows=outlook;
  ownEmployeeWorkspace=ownWorkspace||{linked:false};leaveReviewRows=Array.isArray(leaveQueue)?leaveQueue:[];
}
function documentResource(d) {
  const kind =
    d.sourceKind ||
    (d.kind === "reversal"
      ? approvalDocs.find((x) => x.id === d.payload.documentId)?.kind
      : d.kind);
  return permissionResource[kind] || "finance";
}
function documentButtons(d) {
  const maker = d.makerId === user.id,
    res = documentResource(d),
    buttons = [
      `<button class="text-button" data-doc-view="${esc(d.id)}">View</button>`,
    ];
  const add = (a, label) =>
    buttons.push(
      `<button class="text-button" data-doc-action="${a}" data-doc-id="${esc(d.id)}">${label}</button>`,
    );
  const canDraft = hasPermission(res + (d.kind === "reversal" ? ".reverse" : ".create"));
  if (maker && ["Draft", "Rejected"].includes(d.status)) {
    if (canDraft && definitions[d.kind]?.fields) add("edit", "Edit");
    add("cancel", "Cancel");
  }
  if (maker && canDraft && d.status === "Draft") add("submit", "Submit");
  if (maker && d.status === "Submitted") add("cancel", "Cancel");
  if (!maker && d.status === "Submitted" && hasPermission(res + ".approve")) {
    add("approve", "Approve");
    add("reject", "Reject");
  }
  if (d.status === "Approved") {
    if (hasPermission(res + ".post")) add("post", "Post");
    if (!maker && hasPermission(res + ".approve")) add("reject", "Reject");
  }
  if (
    d.status === "Posted" &&
    !["reversal", "budgets", "budgetAmendments", "accounts", "accountStatuses", "bankAccounts", "bankStatementImports", "bankStatementVoids"].includes(d.kind) &&
    !data?.[d.kind]?.find((r) => r.id === d.recordId)?.reversed &&
    hasPermission(res + ".reverse")
  )
    add("reverse", "Request reversal");
  return buttons.join(" ");
}
function enterpriseContent(k) {
 if(k==="farmTools")return weatherStrip()+renewalReminders()+roleHome()+farmBoard(false);
  if(k==="supplierDesk"||k==="customerDesk")return partnerDesk(k);
  if(k==="reportDesk")return '<section class="panel bi supply business" id="report-desk" aria-live="polite">Loading farm comparisons…</section>';
  if(k==="biosecurity"||k==="serviceBoard")return carePage(k);
  if(k==="stockDesk"||k==="catchDesk")return supplyPage(k);
  if(k==="handover"||k==="oversight")return roundsPage(k);
  if(k==="incidents")return incidentCentre();
  if(k==="insights")return productionReport();
 if(k==="myAccount")return personalAccount();
 if(k==="accountManagement")return managementAccount();
 if(k==="documentation"||k==="changelog")return teamHelpContent(k);
 if(k==="taxWorkbench")return canReadModule(k)?taxWorkbenchContent():"";
 if(k==="biologicalReport")return canReadModule(k)?biologicalReportContent():"";
 if(["myWorkspace","leaveReview"].includes(k))return canReadModule(k)?employeeWorkspaceContent(k):"";
 if(k==="costReport")return canReadModule(k)?managementContent(k):'<section class="panel"><h2>Access restricted</h2></section>';
 if(k==="onboarding")return canReadModule(k)?onboardingContent():'<section class="panel"><h2>Access restricted</h2></section>';
 if(k==="harvestPlanner")return canReadModule(k)?harvestContent():'<section class="panel"><h2>Access restricted</h2></section>';
 if(["iot","monitoring","fishMonitoring","weather"].includes(k))return canReadModule(k)?monitoringContent(k):'<section class="panel"><h2>Access restricted</h2></section>';
 if(["payslips","bankReport","financialStatements","bankStatementImports","returnsReport"].includes(k))return canReadModule(k)?financeContent(k):'<section class="panel"><h2>Access restricted</h2></section>';
  if (["ageing", "budgetReport"].includes(k)) {
    return canReadModule(k)
      ? commerceContent(k)
      : '<section class="panel"><h2>Access restricted</h2></section>';
  }
  if (!canReadModule(k))
    return '<section class="panel"><h2>Access restricted</h2><p>Your assigned farm role does not grant this resource.</p></section>';
  if (k === "documents")
    return `<section class="panel"><div class="section-head"><div><h2>Controlled documents</h2><small>Page ${documentPage} · up to 200 authorized documents</small></div><div class="actions"><select id="document-status" aria-label="Filter document status">${["", "Draft", "Submitted", "Approved", "Rejected", "Posted", "Cancelled"].map((s) => `<option value="${s}" ${s === documentStatus ? "selected" : ""}>${s || "All statuses"}</option>`).join("")}</select><button aria-label="Previous page of approvals" id="documents-prev" ${documentPage === 1 ? "disabled" : ""}>←</button><button aria-label="Next page of approvals" id="documents-next" ${approvalDocs.length < 200 ? "disabled" : ""}>→</button></div></div><p class="form-note">Adding a financial record saves a draft. Submission, approval and posting are separate actions. The creator cannot approve their own document.</p>${table(
      ["Document", "Type", "Status", "Maker / reviewer", "Version", "Actions"],
      approvalDocs.map((d) => [
        esc(d.number),
        esc(definitions[d.kind]?.title || d.kind),
        badge(
          d.status,
          ["Draft", "Submitted", "Rejected"].includes(d.status) ? "warn" : "",
        ),
        `${esc(d.maker)}<small>${esc(d.reviewer || "Not reviewed")}</small>`,
        d.version,
        documentButtons(d),
      ]),
    )}</section>`;
  if (k === "roleMatrix")
    return `<section class="panel"><div class="section-head"><div><h2>Roles & permissions</h2><p class="subtitle">Built-in roles provide protected defaults. Custom roles define access for each responsibility.</p></div><button id="create-role" class="primary">${uiIcon("plus")}Custom role</button></div>${table(
      ["Role", "Type", "Granted permissions", "Actions"],
      roleDefinitions.map((r) => [
        esc(r.name),
        badge(r.builtin ? "Built-in" : "Custom", "neutral"),
        `<details class="permission-detail"><summary>${r.permissions.length} permissions <span>View access</span></summary><div class="permission-tags">${r.permissions.map(p=>`<span>${esc(p.replace("."," · "))}</span>`).join("")}</div></details>`,
        r.builtin
          ? `<span class="protected-role">${uiIcon("shield")} Protected role</span>`
          : `<button class="text-button" data-role-edit="${esc(r.name)}">Edit role</button>`,
      ]),
    )}</section>`;
  if (k === "memberships")
    return `<section class="panel"><div class="section-head"><h2>Farm-specific roles</h2><button id="assign-role" class="primary">+ Assign role</button></div>${table(
      ["User", "Assigned farm", "Effective role", "Source"],
      users
        .filter((u) => u.role !== "admin")
        .flatMap((u) =>
          u.farms.map((fid) => {
            const m = memberships.find(
              (m) => m.userId === u.id && m.farmId === fid,
            );
            return [
              esc(u.name),
              esc(referenceName("farms", fid)),
              esc(m?.role || u.role),
              m ? "Farm override" : "Account default",
            ];
          }),
        ),
    )}</section>`;
  if (k === "periods")
    return `<section class="panel"><div class="section-head"><h2>Posting periods</h2>${hasPermission("periods.close") || hasPermission("periods.reopen") ? '<button id="set-period" class="primary">Change period status</button>' : ""}</div>${table(
      ["Month", "Status", "Changed by", "Reason", "Version"],
      periodRows.map((p) => [
        esc(p.month),
        badge(p.closed ? "Closed" : "Open", p.closed ? "warn" : ""),
        esc(p.actor),
        esc(p.reason),
        p.version,
      ]),
    )}<p class="chart-caption">Unlisted periods are open. Pending approval documents must be resolved before a period can close.</p></section>`;
  if (k === "securityCenter")
    return `${mfaPanel()}${ssoSettingsPanel()}<section class="panel"><div class="section-head"><h2>Active sessions</h2>${user.role === "admin" ? '<button id="system-backup">↓ Full system backup</button>' : ""}</div>${table(
      ["User", "Expires", "Current session", "Action"],
      sessionRows.map((s) => [
        esc(s.username),
        esc(new Date(s.expires * 1000).toLocaleString()),
        s.current ? "This browser" : "Other session",
        `<button class="text-button" data-revoke-session="${esc(s.id)}">Revoke</button>`,
      ]),
    )}<p class="chart-caption">A full backup includes credential hashes, sessions and gateway keys. Store it securely. Restoring and validating your actual deployment remains a separate recovery procedure.</p></section>`;
  if (k === "securityEvents")
    return `<section class="panel"><div class="section-head"><h2>Security event ledger</h2>${badge(securityData.chainValid ? "Hash chain verified" : "Integrity check failed", securityData.chainValid ? "" : "warn")}</div><p class="subtitle">${securityData.verifiedCount || 0} events verified · latest 200 shown. This detects alteration against the retained chain; it is not an external notarization service.</p>${table(
      ["Time (UTC)", "Actor", "Action", "Target", "Farm"],
      securityData.events.map((e) => [
        esc(e.at),
        esc(e.actor),
        esc(e.action),
        esc(e.target),
        e.farmId ?? "System",
      ]),
    )}</section>`;
  return "";
}
function openControlDialog(title, html, handler) {
  formMode = "enterprise";
  enterpriseModalHandler = handler;
  document.querySelector("#dialog-title").textContent = title;
  document.querySelector("#fields").innerHTML = html;
  document.querySelector("#form-error").textContent = "";
  const submit = document.querySelector("#submit-record");
  submit.hidden = false;
  submit.disabled = false;
  submit.textContent = "Save";
  document.querySelector("#record-dialog").showModal();
}
async function enterpriseModalSubmit(e) {
  e.preventDefault();
  if (requestPending) return;
  requestPending = true;
  const submit = document.querySelector("#submit-record");
  submit.disabled = true;
  try {
    const message=await enterpriseModalHandler(e.target);
    if(message?.keepOpen)return;
    document.querySelector("#record-dialog").close();
    document.querySelector("#fields").innerHTML="";
    data = await api("/api/state");
    await loadEnterprise();
    render();
    toast(message||"Control updated.");
  } catch (error) {
    document.querySelector("#form-error").textContent = error.message;
  } finally {
    requestPending = false;
    submit.disabled = false;
  }
}
function openRoleEditor(name) {
  const role = roleDefinitions.find((r) => r.name === name);
  const permissions = role?.permissions || [];
  openControlDialog(
    role ? "Edit custom role" : "Create custom role",
    `<label for="role-name">Role name</label><input id="role-name" name="name" required pattern="[A-Za-z0-9_-]+" maxlength="60" value="${esc(name || "")}" ${role ? "readonly" : ""}><div class="permission-matrix">${[
      ...new Set(permissionCatalog.map((p) => p.split(".")[0])),
    ]
      .map(
        (res) =>
          `<fieldset><legend>${esc(res)}</legend>${permissionCatalog
            .filter((p) => p.startsWith(res + "."))
            .map(
              (p) =>
                `<label><input type="checkbox" name="permissions" value="${esc(p)}" ${permissions.includes(p) ? "checked" : ""}> ${esc(p.split(".")[1])}</label>`,
            )
            .join("")}</fieldset>`,
      )
      .join("")}</div>`,
    async (form) => {
      await api("/api/roles", "POST", {
        name: form.elements.name.value,
        permissions: Array.from(
          form.querySelectorAll('[name="permissions"]:checked'),
          (x) => x.value,
        ),
      });
    },
  );
}
function assignRoleDialog() {
  const eligible = users.filter((u) => u.role !== "admin" && !u.disabled && u.farms?.length);
  if (!eligible.length) {
    toast("An active non-administrator with farm access is required.");
    return;
  }
  openControlDialog(
    "Assign farm role",
    `<label for="grant-user">User</label><select id="grant-user" name="userId">${eligible.map((u) => `<option value="${u.id}">${esc(u.name)}</option>`).join("")}</select><label for="grant-farm">Assigned farm</label><select id="grant-farm" name="farmId"></select><label for="grant-role">Role</label><select id="grant-role" name="role"><option value=":default">Account default</option>${roleDefinitions.map((r) => `<option>${esc(r.name)}</option>`).join("")}</select>`,
    async (form) => {
      const v = Object.fromEntries(new FormData(form));
      await api("/api/memberships", "POST", {
        userId: Number(v.userId),
        farmId: Number(v.farmId),
        role: v.role,
      });
    },
  );
  const farmSelect = document.querySelector("#grant-farm");
  const roleSelect = document.querySelector("#grant-role");
  const preview = document.createElement("p");
  preview.id = "grant-preview";
  preview.setAttribute("role", "status");
  roleSelect.after(preview);
  const saveRole = document.querySelector("#submit-record");
  saveRole.textContent = "Save farm role";
  const selectedUser = () => eligible.find(
      (u) => u.id === Number(document.querySelector("#grant-user").value),
    );
  const previewRole = () => {
    const u = selectedUser();
    const farm = farmSelect.selectedOptions[0]?.textContent;
    const role = roleSelect.value === ":default" ? u.role : roleSelect.value;
    saveRole.disabled = !farm || !role;
    preview.textContent = saveRole.disabled
      ? "Choose a farm and role."
      : `After saving, ${u.name} will have the ${role} role at ${farm}. Other farms stay unchanged.`;
  };
  const showRole = () => {
    const u = selectedUser();
    const grant = memberships.find(m => m.userId === u.id && m.farmId === Number(farmSelect.value));
    roleSelect.options[0].textContent = "Account default (" + u.role + ")";
    roleSelect.value = grant?.role || ":default";
    previewRole();
  };
  const update = () => {
    const u = selectedUser();
    farmSelect.innerHTML = u.farms
      .map(
        (id) =>
          `<option value="${id}">${esc(referenceName("farms", id))}</option>`,
      )
      .join("");
    if (u.farms.includes(selectedFarm)) farmSelect.value = String(selectedFarm);
    showRole();
  };
  farmSelect.onchange = showRole;
  roleSelect.onchange = previewRole;
  document.querySelector("#grant-user").onchange = update;
  update();
}
function periodDialog() {
  openControlDialog(
    "Change financial period",
    `<label for="period-month">Month</label><input id="period-month" name="month" type="month" required><label for="period-status">Status</label><select id="period-status" name="closed">${hasPermission("periods.close") ? '<option value="true">Close</option>' : ""}${hasPermission("periods.reopen") ? '<option value="false">Reopen</option>' : ""}</select><label for="period-reason">Reason</label><input id="period-reason" name="reason" required maxlength="240">`,
    async (form) => {
      const v = Object.fromEntries(new FormData(form));
      await api("/api/periods", "POST", {
        month: v.month,
        closed: v.closed === "true",
        reason: v.reason,
        expectedVersion:
          periodRows.find((p) => p.month === v.month)?.version || 0,
      });
    },
  );
}
function viewDocument(d) {
  formMode = "view";
  document.querySelector("#dialog-title").textContent = d.number;
  document.querySelector("#form-error").textContent = "";
  document.querySelector("#submit-record").hidden = true;
  document.querySelector("#fields").innerHTML =
    `<dl class="record-detail"><dt>Status</dt><dd>${esc(d.status)}</dd><dt>Maker</dt><dd>${esc(d.maker)}</dd><dt>Reviewer</dt><dd>${esc(d.reviewer || "Not reviewed")}</dd>${Object.entries(
      d.payload,
    )
      .filter(([key])=>!["ruleIds","calculationSnapshot"].includes(key))
      .map(
        ([key, value]) =>
          `<dt>${esc(columnLabel(key))}</dt><dd>${esc(relationSources[key] ? referenceName(relationSources[key], value) : value)}</dd>`,
      )
      .join("")}<dt>Review note</dt><dd>${esc(d.reason || "—")}</dd></dl>${d.payload.calculationSnapshot?payrollCalculationPanel(d.payload.calculationSnapshot):""}`;
  document.querySelector("#record-dialog").showModal();
}
function editDocument(d) {
  if (d.kind === "reversal") {
    toast(
      "Cancel this draft and request a new reversal if its details need changing.",
    );
    return;
  }
  openForm(d.kind);
  editingDocument = d;
  document.querySelector("#dialog-title").textContent = "Edit " + d.number;
  for (const f of definitions[d.kind].fields) {
    const input = document.querySelector("#f-" + f.key);
    if (input) input.value = d.payload[f.key] ?? "";
  }
  bindBankMatch(d.kind);
  setPostedSource(d.kind,d.payload.sourceId);
  document.querySelector("#f-ruleSetId")?.dispatchEvent(new Event("change"));
  document.querySelector("#submit-record").textContent = "Save draft";
}
async function documentAction(d, action) {
  if (action === "edit") {
    editDocument(d);
    return;
  }
  if (action === "reverse" || action === "reject") {
    openControlDialog(
      action === "reverse" ? "Request reversal" : "Reject document",
      `${action === "reverse" ? `<label for="control-date">Reversal posting date</label><input id="control-date" name="date" type="date" value="${today()}" required>` : ""}<label for="control-reason">Reason</label><input id="control-reason" name="reason" required maxlength="240">`,
      async (form) => {
        const v = Object.fromEntries(new FormData(form));
        if (action === "reverse")
          await api("/api/documents", "POST", {
            kind: "reversal",
            payload: { documentId: d.id, ...v },
            idempotencyKey: crypto.randomUUID(),
          });
        else
          await api("/api/documents/" + d.id + "/reject", "POST", {
            expectedVersion: d.version,
            reason: v.reason,
          });
      },
    );
    return;
  }
  if (requestPending) return;
  requestPending = true;
  try {
    await api("/api/documents/" + d.id + "/" + action, "POST", {
      expectedVersion: d.version,
    });
    data = await api("/api/state");
    await loadEnterprise();
    render();
    toast(action === "post" ? "Transaction posted." : "Document updated.");
  } catch (error) {
    toast(error.message);
  } finally {
    requestPending = false;
  }
}
async function downloadSystemBackup() {
  if (requestPending) return;
  requestPending = true;
  try {
    const response = await fetch("/api/system-backup", {
      credentials: "same-origin",
    });
    if (!response.ok) {
      const v = await response.json();
      throw new Error(v.error || "Backup failed.");
    }
    const bytes = await response.arrayBuffer();
    download(
      bytes,
      "application/vnd.sqlite3",
      "fisheries360-system-" + today() + ".db",
    );
    toast("System backup downloaded. Keep it access-controlled.");
  } catch (error) {
    toast(error.message);
  } finally {
    requestPending = false;
  }
}
function bindEnterprise() {
  bindEmployeeWorkspace();
  bindSSOSettings();
  bindTaxWorkbench();
  document.querySelectorAll("[data-mfa-action]").forEach(b=>b.onclick=()=>mfaDialog(b.dataset.mfaAction));
  document.querySelector("#documents-prev")?.addEventListener("click", () => {
    documentPage = Math.max(1, documentPage - 1);
    refresh();
  });
  document.querySelector("#documents-next")?.addEventListener("click", () => {
    documentPage++;
    refresh();
  });
  document
    .querySelector("#document-status")
    ?.addEventListener("change", (e) => {
      documentStatus = e.target.value;
      documentPage = 1;
      refresh();
    });
  document
    .querySelector("#create-role")
    ?.addEventListener("click", () => openRoleEditor());
  document
    .querySelectorAll("[data-role-edit]")
    .forEach((b) => (b.onclick = () => openRoleEditor(b.dataset.roleEdit)));
  document
    .querySelector("#assign-role")
    ?.addEventListener("click", assignRoleDialog);
  document
    .querySelector("#set-period")
    ?.addEventListener("click", periodDialog);
  document
    .querySelector("#system-backup")
    ?.addEventListener("click", downloadSystemBackup);
  document
    .querySelector("#controls-refresh")
    ?.addEventListener("click", refresh);
  document
    .querySelectorAll("[data-doc-view]")
    .forEach(
      (b) =>
        (b.onclick = () =>
          viewDocument(approvalDocs.find((d) => d.id === b.dataset.docView))),
    );
  document.querySelectorAll("[data-doc-action]").forEach(
    (b) =>
      (b.onclick = () =>
        documentAction(
          approvalDocs.find((d) => d.id === b.dataset.docId),
          b.dataset.docAction,
        )),
  );
  document.querySelectorAll("[data-revoke-session]").forEach(
    (b) =>
      (b.onclick = async () => {
        if (requestPending) return;
        requestPending = true;
        try {
          const session = sessionRows.find(
            (s) => s.id === b.dataset.revokeSession,
          );
          await api(
            "/api/sessions/" + encodeURIComponent(session.id) + "/revoke",
            "POST",
            {},
          );
          if (session.current) {
            authScreen(false, "Session revoked. Sign in again.");
            return;
          }
          await loadEnterprise();
          render();
        } catch (error) {
          toast(error.message);
        } finally {
          requestPending = false;
        }
      }),
  );
}

for (const k of [...controlledKinds, "inventory"]) {
  if (
    definitions[k]?.columns &&
    !definitions[k].columns.includes("postingStatus")
  )
    definitions[k].columns.push("postingStatus");
}

function mfaPanel(){return `<section class="panel"><div class="section-head"><h2>Authenticator MFA</h2>${badge(mfaStatus.enabled?"Enabled":"Enrollment required",mfaStatus.enabled?"":"warn")}</div><p>Authenticator verification protects approvals, administration and backups. ${mfaStatus.enabled?`${mfaStatus.recoveryCodesRemaining} recovery codes remain.`:"Add the secret to your authenticator, then confirm a current code."}</p><button data-mfa-action="${mfaStatus.enabled?'disable':'enroll'}">${mfaStatus.enabled?'Disable authenticator':'Start enrollment'}</button>${mfaStatus.enabled?'<button data-mfa-action="verify">Verify current session</button>':""}${mfaEnrollment?`<p>Authenticator secret (expires in 10 minutes):</p><code>${esc(mfaEnrollment.secret)}</code><p><button data-mfa-action="confirm">Confirm authenticator code</button></p>`:''}${mfaRecovery.length?`<p>Save these single-use recovery codes securely. They are displayed only in this browser session.</p><pre>${mfaRecovery.map(esc).join('\n')}</pre><button data-mfa-action="dismiss">I have saved these codes</button>`:''}<p class="chart-caption">Database backups require the separate MFA master key file for recovery. Keep both securely with restricted access.</p></section>`}
function mfaDialog(action){if(action==='dismiss'){mfaRecovery=[];render();return}openControlDialog('Authenticator '+action,`<label>Password<input name="password" type="password" required maxlength="128" autocomplete="current-password"></label>${action==='enroll'?'':'<label>Authenticator or recovery code<input name="code" required maxlength="64" autocomplete="one-time-code"></label>'}`,async form=>{const response=await api('/api/mfa/'+action,'POST',Object.fromEntries(new FormData(form)));if(action==='enroll')mfaEnrollment=response;if(action==='confirm'){mfaEnrollment=null;mfaRecovery=response.recoveryCodes}if(action==='disable'){mfaEnrollment=null;mfaRecovery=[]}return 'Authenticator settings updated.'})}
