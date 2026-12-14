# Fisheries 360: universal IoT interface

The ERP and validation run in Rust. Devices integrate through a vendor-neutral JSON contract, directly over local HTTP or through the optional MQTT edge adapter. A proprietary sensor, RS-485/Modbus instrument, LoRaWAN network or camera still needs a gateway/driver that reads its documented protocol and emits this contract. This is not a claim that arbitrary hardware works without configuration.

## Start with the demo

Open **IoT command centre** (`/#iot`) in a marked demo farm. Select a water gateway and generate one normal, low-oxygen or turbid sample. Every generated record is labelled DEMO. The simulator is rejected in unmarked farms. It operates no physical equipment.

The command centre shows gateway contact, simulation contact, offline state, last received time, last measurement time, configured timeout and active mapping count. Water alerts use the existing pond thresholds. Contact is not evidence of water freshness, calibration, fish health or an operating aerator.

## Register a real gateway

1. Register a device against its pond using **Devices & gateways**. Select HTTP gateway or MQTT adapter for water/weather stations, Camera gateway for camera estimates, or Sonar gateway for sonar estimates.
2. Issue its gateway token using the existing device action. Keep the token private; rotating it invalidates the previous token. Tokens bind a gateway to its registered farm and pond; payloads cannot select another farm.
3. Set its offline timeout in **Gateway contact settings**. Latest settings per device apply; default is 300 seconds.
4. For canonical payloads, send the standard fields below. For vendor-specific field names or units, add **Sensor field mappings**.
5. Configure **Water monitoring limits** per pond/species and record actual calibrations. Default/demo thresholds are examples, not husbandry advice.

The app listens on `127.0.0.1:3600`. Run the bridge on this computer or use a separately configured secured tunnel/deployment. No LAN exposure, public broker or production deployment is enabled automatically.

## Canonical water payload

`POST http://127.0.0.1:3600/api/telemetry`

Headers: `Content-Type: application/json`, `Authorization: Bearer <device token>`.

```json
{
  "eventId": "station-7:sequence-1001",
  "measuredAt": "2026-12-12T07:30:00Z",
  "temperature": 26.4,
  "oxygen": 6.1,
  "ph": 7.4,
  "turbidity": 18.0
}
```

Use an actual timezone-aware measurement timestamp and a stable unique event ID. The API accepts readings up to seven days old and five minutes ahead. Retrying an identical event returns its existing record; changing data while reusing the event ID returns conflict. The MQTT adapter requires event IDs even though the compatibility API permits requests without them. Unknown measurements stay absent; do not send zero as a replacement for missing or failed sensors. `simulated: true` explicitly marks generated readings.

| Standard fields | Unit |
| --- | --- |
| temperature | °C |
| oxygen, ammonia, nitrite, nitrate, tds | mg/L (record ammonia test basis) |
| ph | pH |
| turbidity | NTU |
| secchiDepth | cm |
| salinity | ppt |
| conductivity | µS/cm |
| alkalinity, hardness | mg/L as CaCO₃ |
| orp | mV |
| waterLevel | m |
| flowRate | L/min |

## Vendor mappings

Example device payload:

```json
{
  "eventId": "vendor-unit-a:1001",
  "measuredAt": "2026-12-12T07:30:00Z",
  "values": {"water": {"temp_f": 77.0, "dissolved_o2": 6.2}}
}
```

Create mappings for the registered device:

| Standard metric | Source path | Scale | Offset | Source unit |
| --- | --- | --- | --- | --- |
| temperature | water.temp_f | 0.5555555555555556 | -17.77777777777778 | Fahrenheit |
| oxygen | water.dissolved_o2 | 1 | 0 | mg/L |

Conversion is `raw × scale + offset`; the example temperature becomes 25 °C. Latest mapping per device/metric applies. Paths use dot-separated object keys. Raw values must be numeric; strings, sensor error codes, non-finite results and physically out-of-range results are rejected. Do not mix canonical metric fields and `values` in one request. Verify the instrument's units and calibration independently. Nonlinear conversions such as oxygen saturation percentage require a properly validated upstream conversion; this mapper does not infer them.

## Heartbeats

`POST /api/iot/heartbeat`, same device-token header, body `{}` (or `{"simulated":true}` for a simulator). The server records receipt time itself. A heartbeat updates gateway contact and creates no water measurements. A stale sensor can therefore still show stale readings while its gateway remains connected.

## Cameras, sonar and weather stations

Camera/sonar payloads use `kind: "fishObservations"`, measurement time, stable event ID, optional batch ID, estimatedCount, confidence (0–100), zone, signs, evidenceReference, appetite and behaviour. Camera/sonar gateway type determines the estimate method. Submit the model's actual estimates; the ERP neither processes raw video nor replaces stock counts with detections. Required observation text fields follow the Fish health form/API validation.

Weather stations can submit `kind: "weatherReadings"`, time/event ID, airTemperature (°C), humidity (%), rainfall (mm), windSpeed (km/h), pressure (hPa), and a note describing station and rainfall accumulation period. On-site readings remain distinct from forecast-provider data.

## Optional MQTT adapter

The adapter is Python; it forwards messages to the Rust ERP and does not own business rules. It is installed locally at `.tools/gateway` for this workspace. To recreate it:

```powershell
python -m venv .tools/gateway
.\.tools\gateway\Scripts\python.exe -m pip install -r gateway/requirements.txt
```

Set secrets in the process environment, not in committed configuration:

```powershell
$env:FISHERIES_DEVICE_TOKEN = '<issued device token>'
$env:MQTT_USERNAME = '<broker username>'
$env:MQTT_PASSWORD = '<broker password>'
.\.tools\gateway\Scripts\python.exe gateway/bridge.py --mqtt-host broker.example.com --mqtt-port 8883 --topic fisheries/pond-1/water --client-id fisheries-pond-1
```

Remote MQTT requires verified TLS. Plaintext is permitted only for explicit `--local-mqtt --mqtt-host 127.0.0.1 --mqtt-port 1883`. Use one device identity/token and unique client ID/outbox per gateway. Do not route different ponds/farms through one identity. Publishers should use QoS 1. MQTT messages must contain the JSON envelope above; the bridge does not fabricate measurement timestamps for opaque payloads.

The adapter uses a persistent broker session and commits a bounded SQLite outbox before acknowledging a QoS 1 message. Temporary network/HTTP 408/429/5xx failures retain queued messages. Other 4xx responses quarantine the record for inspection. Invalid messages or a full queue stop the adapter without acknowledging the input. Credentials and raw payloads are not printed; the queue stores measurement payloads, not the device token. HTTP redirects are refused to prevent forwarding its Authorization header.

Retry pending messages once:

```powershell
.\.tools\gateway\Scripts\python.exe gateway/bridge.py --flush
```

After fixing a rejected payload/configuration or rotated token, explicitly retry quarantine:

```powershell
.\.tools\gateway\Scripts\python.exe gateway/bridge.py --retry-quarantined --flush
```

Exit code 2 means records remain or operator attention is needed. Outboxes default to `data/gateway-outbox.db`, maximum 10,000 records. Back up/secure them and monitor disk space. Source adapters for serial/Modbus/LoRaWAN can also pipe one JSON envelope per line into `bridge.py` without installing the MQTT dependency.

CLI simulator (use only a dedicated demo device token):

```powershell
python gateway/simulate.py --samples 12 --scenario low-oxygen | .\.tools\gateway\Scripts\python.exe gateway/bridge.py
```

## Verification and boundaries

Run `python -m unittest discover -s gateway -p test_bridge.py` for queue/retry validation. Use the gateway virtual environment and `test_*.py` to include the real Paho client against local MQTT/HTTP protocol fixtures. Rust API tests check mapping, invalid data, replay, tokens, heartbeat/offline states and demo-only simulation. Fixtures do not certify any physical instrument, broker deployment, camera algorithm or sonar model.

Paho manual acknowledgement and persistent-session behaviour follow its [official client documentation](https://eclipse.dev/paho/files/paho.mqtt.python/html/client.html). No automatic switching of feeders, pumps or aerators is implemented; physical actuation requires device-specific commands, interlocks, acknowledgement and operator acceptance.
