> Current acceptance and importer stability results: [LOCAL-ACCEPTANCE.md](LOCAL-ACCEPTANCE.md). Older dated crash observations below are retained as history.

# IoT delivery verification - December 12, 2026

## Delivered

- Rust vendor-field mapping and numeric conversion with physical validation and mapping-record provenance.
- Device-token authentication, farm/pond binding, duplicate-event protection and canonical water/weather/camera/sonar ingestion.
- Server-timestamped gateway heartbeats and configurable offline timeouts, separate from water freshness.
- Farm-scoped IoT command centre and one-sample demo scenarios; simulation is rejected outside marked demo farms.
- Optional MQTT/JSONL edge adapter with a bounded persistent SQLite outbox, QoS 1 acknowledgement after storage, retry/quarantine, TLS verification and no token forwarding through redirects.
- Locally installed adapter environment at `.tools/gateway`; configuration guide in `UNIVERSAL-IOT.md`.

## Checks performed

| Check | Observed result |
| --- | --- |
| Rust build | Passed, optimized debug profile with assertions and symbols retained |
| Rust tests excluding bulk demo import | 67 passed together, zero failures, one explicitly filtered test |
| Complete Rust suite | Not clean: intermittent native failure in the bulk demo-import test remains open |
| Frontend screen/API contracts | 85 passed; mocked APIs, no browser visual QA |
| Gateway tests | 5 passed, including a real Paho client against local MQTT/HTTP protocol fixtures |
| Local server | Running at http://127.0.0.1:3600/ |
| Live authenticated farm reads | All three assigned farms loaded; each Bhopal demo has nine registered gateways |
| Live simulation | One labelled low-oxygen sample accepted and read back in each Bhopal demo farm; the unmarked farm was not modified |
| Monitoring script | HTTP 200, includes IoT command centre |

Rust command for the qualified passing result:

```powershell
cargo test --bin fisheries360 -- --test-threads=1 --skip demo::tests::demo_import_is_linked_balanced_repeat_safe_and_preserves_existing_farm
```

The earlier complete 66-test baseline passed once after rebuilding damaged COFF/PDB artifacts, but subsequent failures mean that was not a conclusive stability fix. Current profiles disable incremental objects, enable basic optimization and explicitly size standalone startup/runtime thread stacks; no claim is made that these resolve the intermittent native failure. The current failure and earlier investigation remain documented in `WORKFLOW-VERIFICATION.md` and local logs. Bulk demo reseeding was not run against the user's database during this pass. Existing demo records remain available.

## Scope limits

Physical sensor calibration, proprietary/serial/Modbus/LoRaWAN drivers, actual camera/sonar inference, broker deployment and hardware compatibility were not certified. They connect through the documented common gateway contract. No physical feeder, pump or aerator command is implemented. Statutory automation, SSO and other enterprise gaps remain in `COMPLETION-STATUS.md`. This delivery is an implemented local IoT integration layer within the ERP, not a claim that every enterprise or hardware requirement is complete.
