# Fisheries 360 completion status

Current software acceptance details are in `LOCAL-ACCEPTANCE.md`. Earlier dated regression warnings below are historical; use the latest acceptance results for current importer status.

Implemented locally: multi-farm INR ERP with production, inventory, procurement/sales orders and matched receipt/invoice posting, settlements, expenses, category budgets, workforce/attendance, wage payments, payroll accruals, deductions/contributions, settlements and remittances, assets/depreciation, devices/telemetry, reports, banking reconciliation, returns/refunds, custom RBAC, independent approvals, locked periods, version checks, idempotency, audit-chain verification, backup snapshots, and authenticator MFA.

## Enterprise additions - December 12, 2026

- Cost-centre/project masters, global and scoped category/all-cost budgets, atomic posting limits and a payroll-private aggregate cost report.
- Approved effective-dated payroll schedules: capped percentage/fixed components, annual slabs and ordered adjustments, exact paise totals and immutable rule/calculation snapshots. Preview and policy forms are connected to the server.
- Explicit employee/account assignment, own attendance and wage statements, leave requests and versioned independent review. Own pay cannot be edited through self-service.
- Approved entity/tax-rule versions, calculated invoice tax supplements, supplier withholding, reconciled invoice balances, tax remittances, reviewed return drafts and an accountant CSV working paper.
- Approved actual-cost capitalization from existing expenses into batch WIP, harvest inventory transfers, proportional sale cost releases, reconciliation and dependency-aware reversals.
- Configurable OIDC authorization-code/PKCE integration, verified ID tokens, browser-bound one-use sign-ins, explicit issuer/subject provisioning, revoked sessions on identity changes and local MFA verification for privileged SSO sessions.

## External configuration and acceptance still required

Entity-specific statutory wage formats and rates, taxability/place-of-supply/input-credit review, government portal submission and acknowledgement, provider credentials and live SSO validation remain external acceptance requirements. Tax working papers are explicitly unfiled drafts. Actual-cost biological valuation does not implement automatic market fair value or infer impairment decisions.

## Required configuration and acceptance

Actual farm masters, opening balances, roles/approval assignments, bank statements and accounting policy require business-owner reconciliation and UAT. Sensor protocols/calibration require hardware details. Production infrastructure, TLS/network exposure, monitoring, offsite key/database backups, recovery drill, accessibility/browser QA, load/soak and penetration tests require a selected environment and separate validation. No production deployment has been performed.

The listed implemented features are not a claim that an unrestricted enterprise ERP is complete. README describes how to run and check the local application. Automated test results verify specified cases, not statutory compliance or production capacity.

## Fish-first onboarding and output planning

A six-step, per-user/farm saved onboarding guide, atomic three-step fish-cycle creation, farm profiles and species/harvest plans are implemented. Demo examples cover Rohu, Catla and Tilapia, with food-fish output in kilograms and fingerling output in fish counts. Forecasts include expected/lower remaining output capped by ledger live stock, sample/target size, target dates, selling units and optional finance-restricted value assumptions. Walkthrough completion does not convert demo farms into real operations or satisfy the production/statutory assurance items above.


## Workflow corrections - December 9, 2026

Implemented purchase requisitions, partial goods receipts and separately matched supplier invoices. Receipt posting debits inventory and credits goods-received-not-invoiced; invoicing clears that liability into supplier payables without receiving stock twice. Invoice splits allocate the receipt value exactly in paise. Existing combined receipts/bills remain supported for backward compatibility; the normal supplier invoice form requires a goods receipt.

Implemented harvest reservations by sales order, partial dispatches against posted invoices and partial delivery acknowledgements. Reserved harvest cannot be invoiced by another order. Dispatch and delivery do not duplicate stock or revenue posting. Reversals are blocked while dependent documents remain active. All five new registers use farm-scoped permissions, independent approval, period checks, idempotent posting and the approval inbox.

Verification: 82 frontend screen/contract checks passed. All 66 Rust test cases passed individually, including the new purchasing and logistics API flows. However, aggregate runs and an initial isolated demo-import run intermittently terminated with Windows native access-violation/heap-corruption errors; one aggregate run explicitly reported a Tokio worker stack overflow. The demo import passed a subsequent isolated run. Root cause is not established, and raising the test stack environment setting did not resolve it. This is an unresolved stability blocker, not a clean full-suite pass. See `WORKFLOW-VERIFICATION.md` and local regression logs.

The unrestricted enterprise scope is not complete. Statutory automation/filing, employee self-service, accounting policy, SSO and production acceptance remain listed above. No real hardware connection or regulatory compliance claim is made.


## Universal IoT integration - December 12, 2026

Added farm-scoped gateway contact records and authenticated heartbeats; configurable offline timeouts; per-device vendor field mappings with numeric scale/offset conversion; standard water, weather-station and camera/sonar estimate ingestion; immutable mapping references on mapped readings; and an IoT command centre. Generated samples are labelled and one-click simulation is rejected outside marked demo farms. Optional MQTT/JSONL forwarding has a durable bounded outbox, QoS 1 acknowledgement after persistence, retry/quarantine and verified TLS defaults. `UNIVERSAL-IOT.md` gives exact supported interfaces and physical-driver limitations.

Current checks: 67 Rust tests passed together with the bulk demo importer explicitly excluded; 85 frontend contracts and five gateway tests passed. The demo importer continues to exhibit an intermittent native Windows failure. An earlier 66-test run passed after rebuilding corrupt cached COFF/PDB artifacts, but later failures mean the underlying stability issue remains open. Basic optimization, disabled incremental objects and explicit standalone runtime stacks are retained; they are not represented as a conclusive root-cause fix. Existing demo data is preserved, and bulk reseeding should wait for that issue to be resolved.
