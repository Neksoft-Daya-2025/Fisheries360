# Mobile role acceptance — December 14, 2026

Run `python tests/role_workflows.py --mobile` with Chrome, Python Playwright, requests and the Rust dependencies installed. This creates a disposable server on port 13600. The mobile suite uses Chrome touch emulation at 390 × 844 and checks the role dialog at 320 × 680 and 667 × 375 as well. Omit the flag for desktop.

The account release covered 109 administrator routes, 103 manager routes, 41 operator routes, 40 viewer routes, 90 accountant routes, 103 each for approver and auditor, and 24 custom specialist routes. The suite checked 2,063 register permissions. It also exercised the demo viewer login, quick water entry dialog, alerts, expense approvals and reversal, leave review, bank reconciliation, simulation, role reset and session revocation. Procurement, stock, sales, payroll and telemetry chains use the HTTP API. This is workflow coverage, not every possible input combination.

Run `python tests/role_workflows.py --mobile --accounts` for the separate account suite. It checks user creation, editing, disabling, reactivation, password reset, invitation cancellation and expiry, one-time redemption, profile photo upload and removal, preferences, login history, MFA enrollment and recovery, session revocation and global logout. It checks admin layout at 320, 390, 768 and 1366 pixels. No real messages are sent. Invitations are private links that the administrator shares manually.

## Demo viewer provisioning

The ordinary `--seed-demo` import creates no usable logins. After the Lakeview demonstration farm has been seeded, a server operator can run `fisheries360 --seed-demo-viewer` with the existing service database and a unique password supplied over protected standard input. Keep passwords out of shell arguments, source control and logs. This is a one-time operation. It creates only `demo.viewer` with the Viewer role at the seeded Lakeview farm, records a security event and refuses an existing username. Use Users & permissions to disable the account when the demo ends. Administration through the app requires MFA.

## Earlier desktop role acceptance — December 14, 2026

The Chrome and HTTP checks used a temporary SQLite database, generated logins and MFA enrollment with a separate key. The existing local database was kept out of the write tests. The test executable uses port 13600. The normal local app uses port 3600.

| Account | Accessible pages rendered | Add forms opened |
| --- | ---: | ---: |
| Administrator | 105 | 75 |
| Manager | 100 | 73 |
| Operator | 38 | 15 |
| Viewer | 37 | 0 |
| Accountant | 87 | 39 |
| Approver | 100 | 0 |
| Auditor | 100 | 0 |
| Custom role with production read access | 21 | 0 |

All 588 page and role combinations rendered without a detected browser error or a shortcut to a restricted page. The suite opened 202 forms across roles. It checked 2,063 register requests against the effective permissions for reads, exports and denied creates and updates. Separate checks exercised farm boundaries, MFA, account deactivation, logout and a role change during an active session.

### Workflow evidence

- The SmartHR Chrome run used the accountant to prepare and post bank documents and an independent approver to authorize them. The auditor saw a ₹50 difference after the first ₹1,000 CSV match. The second match cleared it, leaving ₹1,050 in both books and statement and zero unmatched entries. The reconciliation picker excluded the other deposit.
- In a temporary seeded demo farm, the administrator simulated low oxygen and the manager simulated high turbidity and normal conditions. A separate viewer saw the low and high warnings and then their clearance on the selected pond. The operator could read the generated records. Six restricted roles could not generate samples. The application also refused simulation in unmarked farms.
- Chrome exercised expense creation, submission, rejection, correction, independent approval, posting and approved reversal. The auditor's export and final record state were checked over HTTP.
- Chrome exercised task creation by an operator and visibility to a viewer, employee leave submission and independent review, and removal of a farm role override.
- HTTP checks covered requisition through payment, stock consumption, stocking, sampling, mortality, harvest, sales reservation, invoicing, dispatch, delivery and collection. They also covered payroll accrual and settlement, a balanced journal, period closing and reopening, simulated sensor and camera events, duplicate delivery and token rotation.
- The existing suites passed 80 Rust tests, 103 mocked frontend screen checks and five gateway tests including the MQTT client fixture.

### Repeat locally

Run `python tests/role_workflows.py` from the project root with Chrome, Python requests, Playwright, Rust and the locked Cargo dependencies available locally. Per-role results are written under `data/qa`. The suite creates a temporary build from the current source and deletes the test database when finished.

The form counts measure opening a dialog. Valid submissions and business outcomes were exercised for the workflows listed above. Physical devices, external identity providers, statutory submissions and arbitrary custom permission combinations remain outside this run.

## Earlier local acceptance — December 12, 2026

## Results

- Project-defined `run.ps1 -Check`: **80 Rust tests passed**, zero failures, ignored tests or filters. The aggregate run includes the full fresh/repeated demo importer. No native exception diagnostic hook or importer exclusion is compiled in.
- **103 frontend screen/contract checks passed** using mocked API responses. This does not claim browser/visual acceptance.
- **5 gateway tests passed, zero skipped**, using `.tools/gateway/Scripts/python.exe`. The actual Paho client communicates with local MQTT/HTTP fixtures; physical hardware is not represented by those fixtures.
- The importer/delta-storage fix also passed three consecutive earlier aggregate 69-test runs before the new enterprise modules were added. Existing balance rows are not rewritten when unchanged; immutable journal lines are compared from one loaded snapshot and only new entries append. The prior native failure instruction was not conclusively isolated, so no upstream SQLite defect is claimed.
- Local demo extension succeeded in both existing marked demo farms, after creating a verified pre-import SQLite backup. No login-enabled simulated reviewers were created.
- Local database integrity and foreign-key checks pass. Every farm journal has zero net difference; inventory quantities/values are nonnegative.

Evidence: `verification-results.json`, `data/completion-check.log`, `data/local-demo-import.log`, `data/local-state-check.json`, and `data/local-build.log`. Ignored local logs/backups can contain operational information and should not be published.

## Local runtime

Rebuilt the Rust executable and restarted only the Fisheries process at `http://127.0.0.1:3600` (PID 32264 at verification). Current index and embedded app/management assets return HTTP 200. Existing administrator login succeeds. Both demo farms return the new enterprise state, calculate the illustrated payroll preview (INR 980 net / INR 30 employer contribution), and persist a labelled low-oxygen simulation sample with gateway contact. Unlinked accounts receive no employee profile. A privileged write without enrolled MFA is rejected with HTTP 428. The temporary verification login was logged out. SSO correctly reports unconfigured until provider details are supplied.

Evidence: `data/local-api-check.json`. No browser was used for these checks.

## Implemented scope

Existing production, stocking/growth/mortality, water/weather monitoring, procurement/GRN/invoice matching, reservations/dispatch/delivery, inventory valuation, returns/refunds, banking, accounts, assets, approval/audit/MFA and universal IoT workflows remain covered by regression checks.

New vertical slices cover cost centres/projects and scoped budgets, authoritative private cost aggregates, approved reproducible payroll calculations, own employee records and wage downloads, independent leave review, versioned tax/entity configuration and reconciled tax supplements/remittances, unfiled accountant working papers, biological actual-cost capitalization/harvest/sale cost reconciliation, and configurable OIDC SSO with explicit identity provisioning.

See `ENTERPRISE-SETUP.md` for setup and accounting behavior.

## Acceptance boundary

This is a locally tested ERP implementation, not a certification that every enterprise requirement or statutory regime is satisfied. The following require their actual environment:

- Physical sensors, gateway drivers, camera/sonar inference, calibration and on-farm acceptance. Simulation never operates equipment.
- Provider registration/credentials and a real external SSO login. Security-path tests pass; live provider acceptance has not been performed.
- Entity-specific statutory rates, wage templates, taxability/place of supply, credit eligibility, portal upload/submission and government acknowledgements. Demo percentages are fictional. Internal tax drafts are never labelled filed.
- Biological fair value, impairment/mortality decisions and cycle-close policy beyond reviewed actual-cost reclassification.
- Production hosting/TLS, offsite key/database recovery, load/soak, penetration testing and business-owner UAT.

No production deployment or browser automation was performed.
