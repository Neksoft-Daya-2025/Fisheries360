# Enterprise ERP controls — implementation contract

## Objective

Move Fisheries 360 from a local operational prototype toward an enterprise-control baseline. Retain the Rust application, multi-farm isolation and INR accounting. Implement enforceable controls rather than treating module count as readiness.

## Work sequence

1. Configurable resource/action RBAC, per-farm role assignments and filtered reads/responses.
2. Draft → submitted → approved/rejected → posted workflow, distinct maker/checker, optimistic versions and idempotent posting.
3. Financial period locks and reasoned reversals with dependency/stock checks.
4. Append-only hash-chained security/change events, user session management and full SQLite backup.
5. Relational persistence for records, inventory balances and journal lines; retain legacy snapshots for migration recovery. Add paged register APIs.
6. Integrate controls into ERP screens; verify authorization, stale/concurrent transitions, financial invariants, migration and rollback with targeted tests.

## Required behavior

- Deny ungranted resources/actions at the server, including reads and mutation responses.
- Farm-specific roles cannot create access to a farm not assigned to the user.
- A creator cannot approve their own document, including administrators.
- No direct-post bypass for controlled financial transactions.
- Approval alone never mutates stock/journal; posting is atomic and at most once.
- Closed posting periods reject direct, approved and reversal transactions.
- Correct financial records by reasoned reversals, preserving originals and balanced audit/journal entries.
- Backup and security administration require dedicated authorization.
- Database migration does not delete the prior workspace/farm snapshots.

## Readiness boundary

Passing implementation tests is not proof of enterprise production readiness. SSO/MFA rollout, statutory tax/payroll localization, security penetration testing, deployment HA, disaster-recovery drills and representative load tests remain separately verifiable acceptance areas. Do not describe them as implemented unless executable code and evidence exist.

## Implemented status

| Control                | Implemented evidence                                                                                   |
| ---------------------- | ------------------------------------------------------------------------------------------------------ |
| Resource/action RBAC   | `src/policy.rs`, role/farm-assignment UI, restricted-read and mutation tests                           |
| Maker/checker          | Draft/submitted/approved/rejected/posted/cancelled state machine; self-review denied including admin   |
| Idempotent posting     | Immediate transactions and already-posted guard; concurrent-post tests                                 |
| Request deduplication  | Mandatory draft keys and operational `Idempotency-Key` support; payload conflict detection             |
| Optimistic concurrency | Expected versions on document/master/task mutations                                                    |
| Period close/reopen    | Reasoned/versioned period controls, pending-document and closed-date checks                            |
| Corrections            | Independently approved full financial reversals; dependency/stock checks and opposite journal lines    |
| Audit integrity        | Append-only security events with hash-chain validation and protected journal lines                     |
| Session administration | Own/admin session listing and revocation; user disable invalidates sessions                            |
| Recovery artifact      | Native SQLite backup, integrity check and automated database read-back test                            |
| Data structure         | Per-record/versioned storage, typed stock balances and immutable typed journal; old snapshots retained |
| Paging/export          | Bounded server pages and permission-enforced exports; compatibility bootstrap remains                  |

## Broader enterprise acceptance areas still outstanding

These are not represented as completed merely because a menu exists:

- Identity: configured SSO, provisioning/deprovisioning integration and credential lifecycle policy.
- Commercial depth: purchase requisitions, separate goods-receipt/vendor-invoice three-way matching, dispatch workflows and broader cost-centre/project budgets.
- Accounting/localization: biological inventory capitalization and cost allocations, statutory Indian tax/payroll computations and filing integrations.
- Infrastructure: production database/tenant scale validation, elimination of whole-farm bootstrap/aggregate paths, HA/failover, monitoring/alerting, scheduled encrypted offsite backups and deployment recovery drills.
- Assurance: browser accessibility/responsive QA, representative load/soak testing, penetration testing, role-policy sign-off, reconciled opening balances and operational UAT.

Current delivery is an implemented and tested enterprise-control baseline for the existing ERP. It is not a claim that every enterprise business process or production-readiness criterion is complete.

## Commercial workflow increment

Implemented approved purchase orders and matched partial receipts, approved sales orders and matched partial invoices, monthly operating-expense category budgets and approved amendments, as-of receivable/payable ageing, and permission-aware paginated approval history. These close the initial order-matching, category-budget and ageing gaps; they do not constitute full three-way procurement, dispatch, statutory accounts or enterprise-wide budgeting.

## Finance and MFA increment

Implemented bank accounts and statement reconciliation (including approved bounded CSV imports), chart-of-accounts administration, manual journal safeguards, straight-line depreciation, partial credit/debit notes, refunds, return stock controls and book financial statements. Authenticator MFA now includes encrypted secrets, one-use recovery codes, replay rejection, throttling, reauthentication and a default privileged-route gate. Full recovery requires the separately protected master key as well as the database snapshot. SSO, statutory localization, full procurement/dispatch separation and production assurance remain outstanding.

Approved payroll accruals, component liabilities, partial net wage settlements, deduction/contribution remittances and payroll statements are implemented with overlap/overpayment and reversal-dependency checks. Statutory rates and filing are not inferred.
