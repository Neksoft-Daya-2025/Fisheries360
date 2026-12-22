# Fisheries 360 delivery roadmap

This is a working record reconstructed from released features. The original numbered proposal was unavailable. Phases 7 and 8 are the implementation sequence chosen after the field operations release.

| Phase | Scope | Where to start |
| --- | --- | --- |
| 1 | Role-specific daily work | Farm overview |
| 2 | Unit map, culture profiles and QR labels | My farm · map |
| 3 | Gateway diagnostics, water alerts and farm weather | IoT command centre and Alert centre |
| 4 | Production forecasts, comparisons and financial reporting | Production insights |
| 5 | Mobile and offline rounds | Shift handover |
| 6 | Independent review and corrective work | Operations review |
| 7 | Inventory counts, discrepancy approval and purchasing | Stock planning |
| 8 | Catch-to-buyer tracing, holds and independent release | Catch traceability |
| 9 | Screening plans, isolation and independent clearance | Biosecurity |
| 10 | Recurring jobs, escalation, parts and downtime | Service board |

## Acceptance paths

- A stock recorder saves a physical count. On-hand stock changes only when a linked adjustment is posted through the existing approval workflow. A stale or mismatched count cannot be used. Uncovered demand uses the minimum, posted requests and outstanding orders. Check drafts separately.
- A sales user traces a proof of delivery to a catch and places a hold. New reservations, sales and dispatches are blocked. Another sales approver records a release. Auditors can export the summary. Holds do not notify customers, track external shipments or replace an external recall procedure.

- Record a screening and isolate the unit. Confirm the farm map flags it and the server refuses catch and sales activity. Recheck, then clear with a separate production approver. Existing catch holds remain independent.
- Schedule a recurring visit. An operator starts and escalates the job. On completion, record downtime and parts, optionally linking one posted consumables decrease. Confirm that the original owner receives the next job and no second stock deduction occurs.

## Proposed next work

11. Supplier and customer management, including contacts and contract renewals.
12. Management reporting schedules and consolidated multi-farm comparisons.

These proposals require scope confirmation before implementation.
