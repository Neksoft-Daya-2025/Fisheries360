# Water, weather and fish monitoring

Use **Monitoring → Water & IoT monitor**, **Weather & forecast**, and **Fish health & detection**. The overview links to each. No water or fish measurements are simulated or seeded by this update.

## Water measurements and alerts

Water temperature °C; dissolved oxygen mg/L; pH; turbidity NTU; Secchi transparency cm; ammonia, nitrite, nitrate, TDS, alkalinity and hardness mg/L; salinity ppt; conductivity µS/cm; ORP mV; water level m; flow L/min. Alkalinity/hardness use CaCO₃ equivalents. Record ammonia/nitrogen test basis and sample method in the note and use matching limits.

At least one water parameter is required; blank/null is unknown, zero is a measured zero. Partial probes do not overwrite other parameters. Each parameter is ordered by measurement time, not upload order. Manual readings can carry local measurement time, converted to UTC. Future water readings and mismatched timestamp/date values are rejected.

The latest saved alert profile for a pond replaces its previous profile. Configure lower/upper limits and freshness minutes after review for the species, life stage and method. Blank limits are disabled. Existing ponds without a profile retain their oxygen minimum and a six-hour freshness interval. Missing configured parameters, stale readings and limit breaches are flagged. Breach onset is the first sample in the latest consecutive observed breach; unobserved physical onset is unknown. Recent history charts use up to 100 samples.

Turbidity and transparency measure cloudiness/visibility, not microbial safety. There is no generic clean-water score or universal safe range. Cleaning, sludge/filter work, aeration checks, exchanges and lab-sample references are recorded separately. Follow-up dates and calibration due dates help review maintenance. Calibration records and gateway activity are separate indicators; neither proves a sensor is accurate.

Monitoring automatically reloads farm data every 60 seconds while the overview/water/fish page is active and no modal is open. It does not poll during data entry. Water-page auto-refresh can be disabled. Alerts are in-app; external notification channels are not configured. There is no autonomous pump/aerator/chemical actuation.

## Weather

Save each farm's latitude, longitude and provider in Farm weather location. Bhopal city coordinates are only a representative location; enter precise farm coordinates for a more relevant forecast. Weather is fetched explicitly from the Weather page, cached for ten minutes and clearly labelled as model output. The last cached forecast may be returned with a stale warning if the provider fails. No request is made with the provider disabled. On-site station observations are a separate register, and air temperature never substitutes for pond water temperature.

Open-Meteo's public endpoint is for non-commercial use. Use the commercial provider with `OPEN_METEO_API_KEY` for commercial operations. The server only calls fixed HTTPS provider hosts, with time/size limits and no redirects. Keys are not returned to the dashboard. Forecasts include current model air temperature, humidity, precipitation/wind and seven-day temperature/rain/wind forecasts; they are not official severe-weather warnings.

## Authenticated sensors and fish detection

Register a pond-scoped HTTP, Camera gateway or Sonar gateway device. Issue its bearer token through the existing administrator/MFA flow. An adapter on this computer publishes to `POST /api/telemetry`; the server remains loopback-only. Never put gateway tokens into camera evidence references.

Water payload example (use a real timestamp within the allowed window):

```json
{"measuredAt":"2026-12-04T06:00:00Z","eventId":"probe-001","temperature":25.1,"turbidity":18.4,"oxygen":5.8}
```

Camera/sonar processor payload example:

```json
{"kind":"fishObservations","measuredAt":"2026-12-04T06:00:00Z","eventId":"frame-001","estimatedCount":18,"confidence":82,"depth":1.2,"zone":"North camera sector","appetite":"Not assessed","behaviour":"Not assessed","signs":"Not assessed by detector","evidenceReference":"local-frame-001"}
```

Authorization: `Bearer <device token>`. Pond comes from the token; an optional batch must belong to that pond. Method is fixed to Camera/Sonar by registered device protocol. Counts must be whole numbers; confidence must be 0–100. Optional batch references and partial water payloads are supported. Include a stable `eventId` (maximum 120 bytes) to make retries idempotent; reusing it with changed data returns 409. A gateway timestamp may be at most seven days old or five minutes ahead, subject to reading-date validation.

The software receives validated observation results; it does not run an embedded computer-vision model, decode video, interpret raw sonar, or certify fish detection accuracy. Those require the actual camera/sonar specifications, processor and representative underwater footage. Count estimates cover the stated field of view/sample, never a certified pond census, and do not change ledger stock. Growth/biomass estimates, appetite/behaviour, mortality and treatment records remain distinct. Observed signs are not an automated disease diagnosis.

References: [FAO pond water management](https://www.fao.org/fishery/static/FAO_Training/FAO_Training/General/x6709e/x6709e16.htm), [Open-Meteo forecast API](https://open-meteo.com/en/docs), [Open-Meteo geocoding API](https://open-meteo.com/en/docs/geocoding-api).
