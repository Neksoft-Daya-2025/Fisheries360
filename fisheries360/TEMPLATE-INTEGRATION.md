# Fisheries 360: template and enterprise scope

Source adaptation dated December 9, 2026. No build, browser verification, runtime restart or deployment was performed for this pass.

## Selected template

Use the supplied FieldForce operations template (`tempelate/fsm/laravel`) as the primary reference. Its operational sidebar, warm surfaces, KPI cards and clipped grid hero fit farm management. Reuse selected HR layouts from `hrm/laravel` when implementing corresponding business workflows. The MLM template is outside the aquaculture scope. Keep Rust/Axum and existing SQLite business logic; Laravel templates supply presentation assets rather than a replacement backend.

## Adapted now

The application loads the actual packaged template stylesheet and local fonts through an explicit Rust asset allowlist. Shared tokens use its paper, teal, lime, panel radii and shadows. Navigation adopts its active treatment and sidebar status pattern; status displays the actual workspace mode and registered pond count. Dashboard metrics adopt the KPI tile pattern. The fish harvest hero adopts its clipped corners and fine grid while retaining calculated harvest scenarios. Existing farm selection, permissions, forms, fish cards, weather graphics and data-source labels remain connected to existing handlers.

External font imports were removed; local Instrument Sans is supplied by the package. No fake network availability, SLA numbers, notifications or nonfunctional template search controls were added. See `assets/template/fsm/README.md` for provenance.

## Enterprise delivery sequence

| Priority | Workstream | Concrete completion condition |
| --- | --- | --- |
| 1 | Purchasing and receiving | Requisition, purchase order, partial GRN, vendor invoice and three-way matching; rejected/duplicate documents cannot post stock or money twice. |
| 2 | Sales and harvest fulfilment | Harvest allocation, stock reservations, partial dispatch, delivery and invoice reconciliation; trace fish batch through buyer delivery and returns. |
| 3 | Indian finance and workforce | Validate GST/TDS/PF/ESI applicability and statutory rules, payroll calculations and prescribed documents; independent accounting review before compliance claims. |
| 4 | Management accounting | Cost centres, approved budgets, overhead allocation and documented biological-asset accounting policy with reconciled journals. |
| 5 | Identity and operations | SSO/provisioning and credential lifecycle; TLS, monitoring, offsite encrypted backups, tested recovery and availability requirements. |
| 6 | Release acceptance | Real farm UAT, role/approval separation checks, accessibility/browser checks, load and security assessments, and reconciled opening balances. |

## Template-to-product mapping

| Template pattern | Fisheries use | Data boundary |
| --- | --- | --- |
| Operations dashboard | Farm overview and harvest outlook | Current farm records; estimates labelled |
| Customer and job tables | Procurement, stock and sales registers | Existing permissions and approval rules |
| Workforce/HR screens | Employees, attendance, payroll and equipment | Implement statutory and self-service gaps separately |
| Onboarding cards | Farm, ponds, species and fish-cycle setup | Existing guided setup and validation |
| Operational charts | Water, fish health and weather | Simulated readings remain labelled; forecasts show their source |

The template is predominantly view scaffolding. Visual coverage is not evidence of completed ERP business logic. Existing detailed functional limitations remain tracked in `COMPLETION-STATUS.md`. This pass establishes the shared presentation foundation; it does not close those limitations.
