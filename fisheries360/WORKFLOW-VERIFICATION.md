> Current acceptance and importer stability results: [LOCAL-ACCEPTANCE.md](LOCAL-ACCEPTANCE.md). Older dated crash observations below are retained as history.

# Fisheries 360 workflow verification

December 9, 2026. Scope: correctness audit and purchasing/fulfilment implementation using the existing Rust backend and supplied template.

## Implemented and checked

- Purchase requisition quantity bounds and item matching across linked orders.
- Partial goods receipts against approved purchase orders.
- Three-way supplier invoice matching: order, receipt and invoice quantities/prices/references.
- Invoice posting clears GRNI without adding stock again; partial invoice rounding clears the exact receipt value.
- Harvest reservations protect stock from invoices for other sales orders.
- Partial invoice dispatches and dispatch delivery acknowledgements with quantity limits.
- Farm permissions, direct-post denial, independent maker/checker posting and approval-inbox visibility for new document kinds.
- Dependencies block source reversals; reversing a matched supplier invoice leaves the goods receipt and inventory intact.
- Existing backwards-compatible combined purchase API records and original demo data remain supported.

## Evidence

`node smoke.cjs`: 82 screen/contract checks passed. This uses mocked APIs, not browser visual QA.

66 Rust test cases each produced a passing result when run individually, including new domain and API integration tests. `verification-results.json` preserves the isolated run with its original failed demo-import attempt; that demo case then passed using `cargo test --bin fisheries360 demo_import_is_linked -- --nocapture --test-threads=1`.

**Aggregate regression remains blocked.** Multiple runs terminated intermittently with Windows native failures. The initial aggregate run exited with `0xc0000005`; the isolated demo attempt exited with `0xc0000374`; the full uncaptured run reported `thread 'tokio-rt-worker' ... has overflowed its stack` and then `0xc0000005`. A trial with `RUST_MIN_STACK=67108864` also failed and was not retained as a source change. An application-only optimization trial was interrupted without usable test results and was reverted. No root cause or resolution is claimed. Evidence: `local-regression.log`, `local-regression-stack.log`, `verification-results.json`.

Tokio's documented runtime stack configuration was consulted during diagnosis: https://docs.rs/tokio/latest/tokio/runtime/struct.Builder.html#method.thread_stack_size . This documentation does not establish the cause of the observed native crashes.

## Remaining scope

The final Rust build passed. The updated app was started on `127.0.0.1:3600`; HTML, commercial workflow JavaScript and template CSS returned HTTP 200. Administrator sign-in and authenticated state reads succeeded for all three assigned farms, with all five new registers present. Verification sessions were logged out. Existing business records were not populated or rewritten by these read checks. The process was launched with `RUST_MIN_STACK=16777216`, matching the project Cargo configuration; this is not evidence that the intermittent regression failure is resolved.

The new screens have source and API/contract verification. No browser or visual QA was performed. Real sensor/camera/sonar integration remains dependent on actual devices and protocols. Statutory automation, employee self-service, cost-centre budgets, accounting policy, SSO and production acceptance remain open in `COMPLETION-STATUS.md`.

Do not label the whole ERP complete or production-ready while those items and the native stability blocker remain unresolved.


## December 12 follow-up

The vendor-neutral IoT extension is described in `UNIVERSAL-IOT.md`. 67 Rust tests (including new mapping/heartbeat/weather/simulation checks) passed in one invocation with the bulk demo-import test explicitly excluded. 85 frontend contracts and five adapter tests passed, including the real Paho client communicating with local MQTT and HTTP fixtures. This remains a qualified result: the bulk demo test still exits intermittently with a native access violation. The earlier Dec 9 record above is historical; no clean current 68-test pass is claimed.

The updated application was built and started directly on December 12 with explicit runtime thread stacks. Authenticated reads succeeded for all three assigned farms. One labelled low-oxygen sample was posted and verified in each Bhopal demo farm, without running the bulk importer. See `IOT-VERIFICATION.md` for the latest delivery evidence.
