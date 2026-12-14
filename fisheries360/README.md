# Fisheries 360 — Rust Aquaculture ERP

Multi-farm operations, INR accounting and an enterprise control layer. Rust/Axum serves the browser dashboard and APIs; SQLite stores farm records, inventory balances, journal lines, accounts, approvals and security events.

## Start

```powershell
.\run.ps1
```

Open [Fisheries 360](http://127.0.0.1:3600). First use creates an administrator account; no default password is shipped. Use a password of at least 12 characters. Enroll an authenticator in **Security & sessions** before approvals, administration or backups. Save the recovery codes immediately. A second authorized user is required for independent approval.

The launcher uses the project-local Rust toolchain in `.tools/` without a global PATH change. On another computer, install stable Rust and the Windows C++ build tools, then run `cargo run`. HTML/CSS/JS assets are embedded in the executable and need recompilation after source edits. Node is needed for frontend checks, not normal application use.

The server remains bound to loopback. No production deployment, browser visual QA or physical hardware connection was performed. Read [ENTERPRISE-CONTROLS.md](ENTERPRISE-CONTROLS.md) for the exact readiness boundary.

## Enterprise additions

Cost centres/project budgets, approved payroll calculation policies, employee self-service, tax supplements/reconciliation, biological actual-cost valuation and configurable OIDC SSO are implemented. See [local acceptance](LOCAL-ACCEPTANCE.md) and [enterprise setup](ENTERPRISE-SETUP.md) for configuration and tested boundaries.

## Included business modules

- Multi-farm workspaces and assigned-farm consolidated overview
- Ponds/tanks, culture batches and stocking, growth sampling and mortality
- Water readings, feed consumption, health/treatments and withdrawal periods
- Partial/final harvests and unsold harvest quantities
- Inventory, opening balances, weighted-average stock valuation and count adjustments
- Suppliers, purchase requisitions, approved purchase orders, partial GRNs, three-way matched supplier invoices, payments and payables
- Customers, approved sales orders, harvest reservations, matched invoices, partial dispatch/delivery acknowledgements, receipts and receivables
- Operating expenses, approved category/month budgets and amendments, capital contributions, double-entry journal and trial balance
- Employees, attendance, approved wage payments and overlapping-period checks
- Asset acquisitions, maintenance schedules and assigned pond tasks
- Device registry, local HTTP gateway telemetry and rotatable device tokens
- Record search/date filters, CSV exports, farm JSON export and full SQLite backup

## Enterprise controls implemented

### Configurable RBAC and farm scope

Built-in roles: system administrator, manager, operator, accountant, approver, viewer and auditor. Administrators can create custom resource/action roles in **Roles & permissions** and assign them within already-granted farms in **Farm role assignments**.

Permissions are enforced by Rust APIs. Farm overrides do not grant access to unassigned farms. Business-state and mutation responses are filtered by read permissions. Financial amounts are redacted from feed/treatment/inventory responses without finance-read access. Attendance users receive only employee IDs/names as lookup data, not wages or employee contacts. Consolidated financial figures are restricted when finance-read access is absent.

Account administration is reserved for system administrators. Account disabling revokes sessions. Removing a user's farm grant removes its stored farm-role override. Built-in role definitions are protected; create a custom role instead of modifying them.

### Maker/checker approval and posting

New purchases, payments, sales, receipts, expenses, capital contributions, wage payments, asset acquisitions, stock adjustments and nonzero opening inventory are controlled documents.

1. Add the business record to save a **Draft**.
2. Its maker reviews/edits and **Submits** it.
3. A different account with the resource's approve permission **Approves** or rejects with a reason.
4. A user with post permission **Posts** the approved document.

Approval itself does not change stock or accounts. Posting revalidates current references, stock, balances, withdrawal rules and posting periods, then commits all changes atomically. The creator cannot approve their own document, including system administrators. A user with approver permissions should be a separate person in actual operations; the app cannot establish human independence between accounts.

Direct API posting of these financial records is rejected. Drafts may be edited by their maker; approved payloads are frozen. Rejected drafts may be corrected and resubmitted. Cancelled documents remain in history. Document numbers are assigned per farm, kind and creation month.

Financial draft creation requires an idempotency key. Posting an already-posted document returns its existing result and does not duplicate journal entries. Browser operational creates also send an idempotency header; API clients should do the same for retriable operational requests. Reusing a key with different content is rejected.

### Optimistic concurrency

Documents and master/task edits carry `expectedVersion`. Stale writes return conflict responses. Financial posting and inventory changes run inside SQLite immediate transactions. Farm reads use consistent read snapshots; normalized records carry versions.

### Period closing and correction

**Financial periods** closes completed calendar months after pending documents are resolved. Closing/reopening requires dedicated permissions and a reason. Closed periods reject new financial drafts, posting and reversals dated in that period; feed/treatment consumption is also period-checked.

Request a reversal from **Approvals & posting** for a posted financial document. Reversals follow the same independent approval/posting process. Original business records remain visible as reversed, and opposite journal lines are appended. Receipts/payments must be reversed before their invoice/bill. Stock-related reversals are blocked by later active stock movements or insufficient stock/value. An asset with maintenance history cannot be reversed through this path.

These are full reversals, not partial credit/debit notes or product return workflows. Legacy transactions without approval documents require a separately designed correction process; they are not automatically converted into approved documents.

### Audit, sessions and backups

Farm changes retain their operational audit trail. A separate security event table records account, role, permission, approval, posting, period, export and session-control events. Security events and journal lines reject in-app/ordinary SQL update/delete attempts through database triggers.

Security events form a SHA-256 chain. **Security event ledger** verifies retained event order/content. This is tamper-evident history, not external notarization: a database owner who removes controls and rewrites the entire chain is outside that guarantee.

**Security & sessions** lists the caller's active sessions; administrators can inspect/revoke all sessions. Sessions use hashed opaque tokens, HttpOnly/SameSite cookies and an eight-hour absolute expiry. Argon2id hashes passwords. Local Host/Origin checks, body limits, failed-login throttling and CSP headers are configured. SSO, MFA, automated identity provisioning and production TLS integration are not implemented.

Administrators can download a **Full system backup** using SQLite's native backup API. Each backup is checked with `PRAGMA integrity_check`; automated tests read the copied database back with user and farm records intact. Backups include credentials/session/device-key hashes and employee/financial records: store them securely. This is not a deployed, scheduled offsite recovery system or a tested production disaster-recovery plan.

## First operational setup

1. Rename the initial Demo Farm or create a new empty farm.
2. Create users, grant farms, and assign custom per-farm roles as required.
3. Create a separate checker account (for example, built-in approver) before posting controlled transactions.
4. Register ponds, suppliers/customers, employees and stock items. Use category **Feed** and unit **kg** for feed consumption.
5. Opening stock with a nonzero quantity creates a draft; approve/post it before use. Zero-quantity stock-item creation is immediate.
6. Start batches with real stocking dates/counts and initial average weights. Record measured samples, mortality, water quality, feed and treatments.
7. Receive/approve/post purchases, harvest stock, post sales, then record settlements through the approval workflow.
8. Review journal/report balances and period status, then export/backup as appropriate.

## Domain invariants

- One active batch per pond; no negative live population or stock.
- Samples cannot exceed live count. Final harvest closes the batch.
- Production entries cannot precede stocking or the latest batch transaction.
- Feed/treatments consume available stock. Treatment withdrawal dates block premature harvest.
- Sales cannot exceed available harvest weight. Settlements cannot exceed outstanding balances or precede source dates.
- Duplicate supplier bill/customer invoice references are rejected.
- Attendance cannot duplicate employee/day. Wage payments cannot overlap employee pay periods.
- Money postings use integer paise; journal debits and credits balance. Consumption uses weighted-average stock valuation.
- Failed transactions roll back business changes, stock, journal and control state together.

## Storage and migration

`data/fisheries360.db` is the default database. Set `FISHERIES_DB` for another path. The old workspace/farm snapshot tables are retained for migration recovery; after migration, new writes use per-record storage. Inventory quantities/values and journal lines have dedicated typed tables. Other modules use versioned JSON payloads per record for extensibility; this is not a fully normalized relational schema for every business relationship.

The original prototype's feed entries stay labelled legacy, without invented deductions or batch links. Legacy inventory starts with the earlier recorded quantity and zero unverified opening valuation; this is not evidence of zero economic cost. Old browser-local data is not automatically imported.

`GET /api/registers/{kind}` provides bounded server-side pagination/search/date filtering. The browser's register display is paginated and retains the compatibility `/api/state` bootstrap, which still loads the selected farm's permitted records for selectors and reporting. Writes currently revalidate farm aggregates in memory. These compatibility paths need removal/optimization and representative load testing before a large deployment.

## IoT gateway

Register a device and issue its token from the device register. A local relay submits:

```http
POST http://127.0.0.1:3600/api/telemetry
Authorization: Bearer YOUR_DEVICE_TOKEN
Content-Type: application/json
```

```json
{
  "measuredAt": "2026-12-04T06:30:00Z",
  "oxygen": 6.5,
  "ph": 7.8,
  "temperature": 28.4,
  "ammonia": 0.02,
  "salinity": 8
}
```

Use the real RFC3339 timestamp, at most seven days old or five minutes ahead. Token scope fixes the farm/pond. Rotating a token immediately revokes its predecessor. Gateway activity indicates recent requests, not calibrated hardware health. MQTT/Modbus adapters, calibration, autonomous control and real sensor commissioning require hardware specifications and separate validation.

## Reporting/accounting scope

Dashboard and reports use all recorded dates; register date filters do not change report totals. Estimated FCR uses current sampled biomass plus harvest weight minus initial biomass. Survival includes harvested animals. Legacy feeding is excluded from batch FCR.

Operational revenue/expense postings, trial balance, cash/bank balances and settlements are implemented. This version does not implement statutory GST/TDS/PF/ESI calculations/filing, full biological-asset accounting, harvest capitalization, overhead allocation, automated statutory payroll rates, enterprise-wide/project budgets, purchase requisitions, separate GRN/vendor-invoice three-way matching, dispatch management. Printed sales records remain operational records, not statutory tax invoices. These must not be presented as complete enterprise-accounting coverage.

## API additions

Business APIs require a session and local Host/Origin. Farm routes require `X-Farm-Id` plus corresponding permission.

| Route                                        | Capability                                                 |
| -------------------------------------------- | ---------------------------------------------------------- |
| `/api/roles`                                 | Admin role catalog/custom-role management                  |
| `/api/memberships`                           | Admin per-farm role assignments                            |
| `/api/documents`                             | Authorized document list/draft creation                    |
| `/api/documents/{id}/{action}`               | Submit, review, edit, cancel or post with expected version |
| `/api/periods`                               | Read/change posting-period state                           |
| `/api/security-events`                       | Admin event chain and verification                         |
| `/api/sessions`, `/api/sessions/{id}/revoke` | Session listing/revocation                                 |
| `/api/system-backup`                         | Admin full SQLite snapshot                                 |
| `/api/registers/{kind}`                      | Authorized bounded register pages                          |
| `/api/exports/{kind}`                        | Read+export authorized register data                       |

Existing session/farm/user/state/record/device APIs remain. Direct operational creation supports `Idempotency-Key`; controlled financial creation uses `/api/documents` with `idempotencyKey` in its JSON body.

## Checks

```powershell
.\run.ps1 -Check
```

This runs the targeted Rust tests plus JavaScript syntax and mocked API/UI-contract checks. Rust tests exercise actual handlers, HTTP routing, SQLite persistence, role/farm restrictions, approval separation, concurrent posting, version conflicts, reversals, period locks, migration, audit-chain tampering and backup recovery. Frontend checks are not visual browser QA.

`.cargo/config.toml` sets a project-local compiler thread stack size required by this Windows toolchain for the expanded test/router code. It does not change global settings.

## Code map

- `src/domain.rs`: production, stock, accounting and reversal rules
- `src/policy.rs`: permissions, custom roles, farm assignments and redaction
- `src/workflow.rs`: document state machine, versions, posting and period enforcement
- `src/storage.rs`: record migration/persistence, typed stock/journal and paged reads
- `src/enterprise.rs`: governance APIs, event integrity, sessions, export and backup
- `src/auth.rs`, `src/main.rs`: authentication, routing and app setup
- `src/*tests.rs`: targeted verification
- `erp.js`, `enterprise.js`, `app.js`: ERP modules, governance screens and browser application

Framework references: [Axum](https://docs.rs/axum/0.8.9/axum/), [rusqlite](https://docs.rs/rusqlite/0.43.0/rusqlite/), [Argon2](https://docs.rs/argon2/0.5.3/argon2/). Authorization design reference: [OWASP authorization guidance](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html).

## Commercial completion update

- New purchases through the approval API require a posted purchase order. Supplier, stock item, unit price and remaining quantity must match. Partial receipts are supported; receipt and bill remain a combined transaction, not separate GRN and invoice documents.
- New sales invoices require a posted sales order. Customer, harvested species, unit price and remaining ordered weight must match. Partial invoicing is supported. Orders do not reserve stock or provide a separate dispatch module.
- Orders use the existing maker/checker/posting workflow. Unfulfilled orders can be reversed through that workflow; linked receipts/invoices must be reversed first.
- Monthly operating-expense category budgets are approved documents. Posted spending cannot exceed the latest approved limit; amendments cannot set a limit below actual spending. Unbudgeted categories and non-operating-expense transactions are not capped by this first budget model.
- Receivables/payables ageing has an as-of date, due dates, payment-date cutoffs, reversal-date handling and standard ageing buckets. Legacy entries without due dates use their invoice/bill date.
- Approval history is now server-paginated after permission filtering, with status filters and previous/next controls; it is no longer limited to only the newest 200 documents.

## Finance and identity completion update (v0.5)

- Approved chart-of-accounts additions, safe account deactivation and two-account journal adjustments. Inventory, receivable/payable and asset control accounts require their operational workflows.
- Dedicated bank ledgers, CSV statement imports (50 lines per batch), unmatched-statement voiding, one-to-one amount/direction reconciliation, and cash/bank summaries. CSV columns: `date,direction,amount,reference`; direction is `Credit` for deposits and `Debit` for withdrawals. This is statement reconciliation, not a live banking connection.
- Approved partial customer credit notes and supplier debit notes, allowances, quarantine or inspected restocking, and credit-balance refunds. Returns restore order fulfilment capacity; refunds and reversals preserve the ledger and dependencies.
- Straight-line depreciation schedules with sequential completed-month postings, integer-paise rounding and salvage limits; book profit/loss and balance-sheet reports.
- Authenticator TOTP, encrypted secrets, single-use hashed recovery codes, replay rejection, password reauthentication, failed-attempt throttling and session revocation on enrollment/disable. MFA is required for privileged routes by default.

The master key is generated at `data/mfa-master.key`, or `FISHERIES_KEY_FILE` if set. Back up this file separately from the SQLite snapshot, restrict access to the service account, and retain it when migrating the database. Startup refuses to generate a replacement when enabled MFA records exist. Recovery codes bypass a lost authenticator, not a missing encryption key. `FISHERIES_REQUIRE_MFA=0` explicitly disables privileged-route enforcement for isolated local testing; enrolled accounts still need their factor to log in. No SSO identity provider is configured.

`/api/mfa` returns current MFA status; `/api/mfa/enroll`, `/api/mfa/confirm`, `/api/mfa/disable` require the current password. Enrollment secrets and recovery codes are returned only during enrollment and are cleared from the UI on sign-out. These additions do not constitute statutory compliance or production certification. See `COMPLETION-STATUS.md` for remaining scope.

Payroll accruals now record basic earnings, allowances, explicit reviewed deductions and employer contributions. Net wage settlements and component remittances support partial payment without duplicating expense. Overlapping direct wage payments/accruals and overpayments are blocked; reversal requires dependent payments to be reversed first. The payroll statement preserves the approved employee name and period. Tax/benefit rates and prescribed statutory wage forms still require localization.

## Water, weather and fish monitoring (v0.6)

Monitoring now includes 16 water parameters, per-pond limit/freshness profiles, turbidity breach history and charts, cleaning/water exchanges, calibration logs, on-site weather, location-based seven-day forecasts, fish appetite/behaviour and camera/sonar observation ingestion. Missing measurements remain unknown. Monitoring pages refresh farm data every 60 seconds when no form is open. Browser alerts are shown in-app; SMS/email/push delivery is not configured. See MONITORING.md for metric units, provider setup and gateway examples.

## Populate local demonstration workspaces

Run `cargo run -- --seed-demo` (with the project-local toolchain environment if needed). This explicit command makes an integrity-checked SQLite backup before import, then atomically creates two populated Bhopal demo farms. Existing farms, users, records and live weather settings are preserved. Rerunning the importer recognizes its seed markers and does not duplicate transactions. It never runs during normal startup.

The farms contain linked procurement, sales, banking, payroll, assets, stock and production records, 14 days of simulated water history, fish observations and examples of approval states. Simulated maker/reviewer accounts are disabled and cannot log in. Every generated business record is marked as demonstration data; sensor and fish records explicitly identify their simulated source, and simulated devices never report a live gateway connection. No real bank/sensor transactions or notifications are sent.

Fresh login defaults to a populated demo farm; the farm picker retains your original workspace. The amber demonstration banner distinguishes these farms from operational records. The dataset is a fixed snapshot at import time; later stale-data warnings are expected rather than regenerated fake live measurements. Live weather remains separately labelled model output.

## Fish-focused guided setup and harvest outlook (v0.7)

Farm setup now walks through farm purpose, species/stocking and harvest goals, water/device setup, team/MFA, approved opening supplies/balances, and a harvest review. Progress is versioned per user and farm, resumes across sessions, and can be skipped without locking the application. Existing master-entry and financial-approval forms are reused. Demo walkthrough completion is explicitly separate from basic real-farm setup readiness.

The three-step **Start a fish cycle** form creates a pond (or uses an unoccupied pond), actual stocking and harvest plan atomically. Requests require idempotency keys; changed retries conflict and failed plans do not leave orphan ponds or stocking records. This flow supports one active species cohort per pond, not polyculture. Source, strain, life stage, target average weight/date, expected/lower whole-cycle survival, buyer assumptions and selling unit (per kg/per fish) are recorded. Prices/budget are optional and redacted from users without finance-read access.

The overview puts illustrated Rohu/Catla/Tilapia cycle cards and **Harvest outlook** ahead of accounting. Expected remaining harvest is capped by ledger live count after known losses and prior harvests; the lower scenario uses the plan's lower survival, weight and price. Actual harvest weight is shown separately. Recent growth samples and treatment withdrawal dates remain visible; neither meeting a size target nor finishing onboarding certifies fish health or harvest safety. Scenario value is not booked revenue/profit, and financial postings are never generated from forecasts.

Rerun the explicit `--seed-demo` importer to add example profiles and plans to marked demo farms without replacing existing plans or touching other farms. No actual species advice, sensor calibration, identity provisioning, statutory sign-off or deployment is inferred from the guide.


## Purchasing and fulfilment workflow

Purchasing: optionally approve a **Purchase requisition**, approve the **Purchase order**, post one or more **Goods receipts (GRN)**, then create **Supplier invoices** against their uninvoiced quantities. Post supplier payments against those invoices. Goods receipts add stock; supplier invoices clear the received-not-invoiced liability. Legacy combined purchase records are preserved and supported by the compatibility API path.

Sales: approve a **Sales order**, optionally reserve harvested fish using **Harvest reservations**, post the harvest-backed invoice, then post **Dispatches** and **Delivery acknowledgements**. Partial quantities are checked at every stage. Other orders cannot consume a reservation. Cancel/reverse downstream documents before reversing their sources. These workflows use the existing Approvals & posting screen and require a separate reviewer account.

Current test evidence and the unresolved intermittent native test-process failure are recorded in `WORKFLOW-VERIFICATION.md`. Do not interpret a successful build or individual tests as a clean production-readiness result.


## Vendor-neutral IoT - December 12, 2026

Open `/#iot` for gateway contact, offline detection, water alerts and demo scenarios. Sensor field mappings translate vendor numeric fields into standard water parameters with scale/offset conversion; latest mapping per device/metric applies. Gateways can send water, camera/sonar observation and on-site weather payloads. Heartbeats update contact independently of measurement freshness. Simulation is explicitly labelled and is restricted to marked demo farms in the one-click UI.

`UNIVERSAL-IOT.md` documents standard payloads/units, mapping examples, device tokens, the MQTT/JSONL edge adapter, durable queue/quarantine and CLI simulation. The ERP remains Rust; the optional edge adapter is Python with Paho MQTT, installed into `.tools/gateway` in this workspace. Physical device protocols, calibration and any actuator controls still require their specific integrations and acceptance.

The debug/test profiles now use basic optimization without incremental objects, and standalone startup/runtime workers explicitly reserve 16 MiB stacks. These changes do not establish a fix for every native failure: the large demo-import test still intermittently crashes. The 67 other Rust tests passed together after the IoT changes, alongside 85 frontend contracts and five gateway tests, including a real MQTT client against local MQTT/HTTP fixtures. The bulk import was explicitly excluded from that 67-test result; no clean 68-test result is claimed. Existing demo farms can use the new one-sample simulator without rerunning the bulk importer.
