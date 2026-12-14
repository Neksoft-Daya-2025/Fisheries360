# Enterprise configuration

Use the existing local administrator and a separate assigned approver. Enable MFA before privileged writes. Example/demo rates and entities are fictional, never a statutory policy recommendation.

## Cost control

Create cost centres and projects in Finance. Set farm, centre and project category or all-cost budgets. Assign transactions/batches to the desired dimensions. Every applicable limit is checked again when posting, inside the same transaction. Consumption inherits its batch allocation. Costs by centre/project are server aggregates; finance readers do not receive private employee payroll rows.

## Payroll and employees

Approve a payroll policy version and its calculation rules. Percentage rules support Basic/Gross base ceilings and eligibility bounds. Fixed components, annual continuous slabs, ordered tax percentage/rebate/marginal relief adjustments and paise/rupee rounding are configurable. Annual rules require a reviewed annual projection, tax already withheld and remaining periods. No PF, ESI or income-tax rate is inferred.

Select the approved policy on a payroll accrual, keep manual deduction/contribution totals at zero and preview its components. Saving the draft freezes its complete rule ID list and calculation snapshot. New rules cannot silently alter an existing approval. Review and post normally, then settle wages and remit liabilities separately.

Administrators link an existing farm user ID to one employee in My farm workspace. Empty employee removes the link. No email-based matching or automatic pay access exists. Employees see only their own profile, attendance, accruals, settlements, downloadable operational wage statements and leave requests. Independent reviewers approve/reject leave with a note and version check. Leave decisions do not silently generate attendance or deductions. Jurisdiction-prescribed wage templates require actual employer configuration and review.

## Tax preparation

Approve a legal entity profile and effective-dated component rules. On Invoice tax supplements, select the posted source invoice and reviewed taxable base. Output tax increases customer receivables; recoverable input tax increases supplier payables and input credits; supplier withholding reduces supplier payables and records a separate liability. Bank/cash settlement and tax remittance reconcile to the journal. Each component is assessed once per invoice. Zero/exempt amounts need no supplementary tax journal.

Reverse settlements/return reviews/remittances and tax supplements in dependency order before changing or reversing the source invoice. Credit/debit notes require tax supplements to be resolved first, followed by reviewed reassessment. This avoids silently assuming the tax treatment of a return.

The tax workbench exports an internal CSV working paper with posted assessed/remitted figures. Tax return reviews pin the reviewed assessment IDs and remain **Reviewed draft - not filed**. No portal schema compatibility, e-invoicing, government filing, credit netting or accepted acknowledgement is claimed. Those require the actual entity and provider/portal process.

## Biological actual-cost accounting

Approve a reviewed actual-cost policy. Allocate posted feed/treatment/operating expense costs to batches; each source's available amount is enforced. This reclassifies existing costs, without another cash expense. Transfer reviewed batch WIP to a harvest, then release cost against its invoice up to the proportional weight share and remaining harvest cost. The reconciliation report shows WIP, harvested inventory and cost of sales. Reverse dependent cost entries before reversing their sources or processing produce returns. Re-release the reviewed net sale cost after returns. This is actual-cost capitalization, not automatic fair-value measurement, mortality impairment or cycle-close valuation.

## Organisation SSO

Server-side environment configuration (restart after changes):

```powershell
$env:FISHERIES_OIDC_ISSUER = 'https://your-approved-issuer.example'
$env:FISHERIES_OIDC_CLIENT_ID = 'registered-client-id'
$env:FISHERIES_OIDC_CLIENT_SECRET = 'set-securely-on-host-if-required'
$env:FISHERIES_OIDC_REDIRECT_URI = 'http://127.0.0.1:3600/api/sso/callback'
.\run.ps1
```

Register that exact loopback callback with the provider. The localhost equivalent is supported if consistently used. Only HTTPS provider endpoints are accepted and HTTP redirects are disabled. Secrets stay server-side. The implementation uses the [OpenID Connect Rust SDK](https://docs.rs/openidconnect/latest/openidconnect/) for token signature, issuer/audience/expiry and nonce verification, plus access-token hash validation when supplied.

In Security & sessions, administrators explicitly link the provider's exact stable subject to an existing user ID. Email claims never provision accounts or grant farm roles. Link changes revoke the affected user's sessions. Successful SSO creates a session without local MFA elevation. Use Verify current session with the existing local password and authenticator, or enroll MFA first. Native administrator login remains available for recovery. A real provider login has not been validated without provider credentials.

## Universal IoT

See `UNIVERSAL-IOT.md`. HTTP telemetry, heartbeat, calibrated vendor field mappings, MQTT/JSONL bridge, durable replay-safe forwarding and marked simulation are implemented. Camera/sonar estimate ingestion accepts externally computed observations; it does not turn arbitrary raw video/sonar streams into certified fish counts. Vendor drivers, installation, calibration and physical acceptance require actual hardware. No physical actuator control is enabled by the simulator.
