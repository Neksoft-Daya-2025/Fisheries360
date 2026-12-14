# Fisheries 360 ERP implementation scope

## Agreed product

Multi-farm aquaculture ERP in Rust with INR accounting. Each farm has independent records, stock, batch balances and journal entries. Users receive explicit farm access. Browser UI is served by the Rust application.

## Connected workflows

1. Farms and users: first-run administrator setup, login/logout, administrator/manager/operator/viewer roles, explicit farm grants.
2. Master records: ponds, suppliers, customers, stock items, employees, assets and devices.
3. Production: batches, stocking, growth samples, mortality, stock-consuming feeding, water readings, treatments, partial/final harvests. No negative live count, stock or harvest availability.
4. Purchasing: received purchases increase stock and supplier liability. Supplier payments settle a specific purchase without overpayment.
5. Sales: invoices consume available harvest weight and create receivables. Customer receipts settle a specific sale without overpayment.
6. Accounts: INR integer-paise postings, balanced journal, trial balance, income/expense summary, outstanding bills and invoices, paid operating expenses.
7. Workforce and equipment: employees, attendance, manually approved wage payments, assets, maintenance and tasks.
8. Oversight: recorded device readings, configurable oxygen warning per pond, audit trail, search, register CSV export and JSON farm backup.

## Safety and migration

Migrate the earlier workspace into the first farm without deleting the original. Preserve old feed entries as legacy records: do not retrospectively deduct stock or infer profit. Opening inventory is explicitly distinguished from purchases. Financial and production transactions are append-only; status updates are explicit. Server validates all references within the selected farm. SQLite immediate transactions make linked changes atomic. Backend-derived balances are authoritative.

## Verification

Targeted Rust tests for validation, stock and population limits, receipts/payments, balanced postings, rollback, farm isolation and roles. Node checks for frontend contracts and failed requests. No browser QA or deployment unless requested.

## Boundaries

No assertion of statutory GST/TDS/PF/ESI filing, bank integrations, automated payroll tax calculations, physical sensor certification, production network exposure, or autonomous hardware control. The IoT registry and readings support farm oversight; hardware-specific adapters require device specifications. SQLite snapshot storage remains suitable for a local pilot and needs normalization/pagination/load testing before large-scale use.

## Structure and conventions

`src/main.rs`: HTTP and SQLite; `src/auth.rs`: accounts/sessions/farm grants; `src/domain.rs`: production/commercial invariants; `src/domain_tests.rs`: workflow tests; frontend in `app.js`, `erp.js`, `styles.css`; data never committed. Use snake_case in Rust, camelCase JSON records, stable UUIDs, server-generated journal/audit entries. Return JSON errors with appropriate 400/401/403/404/409 statuses.

Commands: `cargo test`, `node --check app.js`, `node --check erp.js`, `node smoke.cjs`. Launch via `cargo run` or local-toolchain `run.ps1`.

## Implemented follow-through

- Multi-farm selection and authorized consolidated portfolio are implemented.
- Admins can edit farms/accounts and disable users; disabling revokes existing sessions.
- Pond, supplier, customer and employee master editing is supported; posted transactions remain append-only.
- Physical inventory adjustments are recorded with reasons and balanced postings.
- Local HTTP gateway ingestion is implemented with hashed, rotatable per-device tokens. Hardware-specific protocol adapters remain outside this build.
- Project-local Rust is installed under `.tools/` without a global PATH change. Compilation and targeted Rust checks can now run through `run.ps1 -Check`.

## Superseding enterprise controls

The later enterprise scope in `ENTERPRISE-CONTROLS.md` supersedes earlier statements that viewers can read all assigned-farm finance, that money entries post immediately, or that financial corrections are unavailable. Current behavior uses resource/action redaction, independent approval for controlled financial entries, expected versions, posting-period locks and approved full reversals. Storage now uses per-record rows with typed inventory/journal tables; old snapshots are migration artifacts. The current README describes limitations and launch/check commands.

## v0.5 superseding scope

Bank statement reconciliation, chart-of-accounts administration, manual journals, depreciation, partial returns/notes, refunds and authenticator MFA are now implemented. See README for configuration and COMPLETION-STATUS.md for remaining requirements. The initial snapshot-storage limitation is superseded by per-record storage; whole-farm bootstrap and aggregate queries still require scale validation.
