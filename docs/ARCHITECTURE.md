# CamGuard Architecture

## 1. Overview

CamGuard is a Tauri 2 application:

- **Rust backend** (`src-tauri/src`) owns all monitoring, correlation, recovery, persistence and
  Windows integration. It runs a deterministic `Engine` state machine fed by a runtime loop.
- **React frontend** (`src`) is a thin presentation layer. It polls `get_snapshot` once per second
  and calls explicit Tauri commands for charts, lists, exports and user actions. No monitoring value
  is ever generated in the frontend.

```
 Windows APIs / mock sources                 Runtime loop (250 ms tick)                 SQLite
 ┌───────────────────────────┐   observations ┌───────────────────────────┐  writes  ┌──────────────┐
 │ SetupAPI camera enumer.   │───────────────▶│ Engine::update_camera     │─────────▶│ incidents    │
 │ RegisterDeviceNotification│───────────────▶│ Engine::update_processes  │          │ system_events│
 │ Media Foundation verify   │───────────────▶│ Engine::set_stream_result │          │ recovery_... │
 │ Sysinfo CPU/RAM           │───────────────▶│ Engine::update_resources │          │ network_...  │
 │ ConsentStore camera usage │───────────────▶│ Engine::set_camera_usage  │          └──────────────┘
 │ Kernel-PnP Event Log      │───────────────▶│ Engine::note_os_events   │
 │ Network diagnostics task  │───────────────▶│ Engine::push_network_sample│──▶ actions (restart/start
 └───────────────────────────┘                │ Engine::tick               │     controller, toggle device)
                                              │ snapshot()                 │──▶ notifications
                                              └───────────────────────────┘
```

The engine is deterministic and fully testable without hardware: tests call the same `Engine`
methods with mock observations and a controlled clock and an in-memory database
(`Db::open_memory()`).

## 2. Module map (specification → code)

| Spec module | Code |
|---|---|
| A — Camera Watchdog | `windows/devices.rs` (SetupAPI enumeration, hidden-window device notification watcher, `CM_*` device enable/disable), `windows/mf.rs` (Media Foundation names + one-frame verify), `camera/mod.rs` (identity helpers, mock), `monitoring/engine.rs` (`update_camera`, `set_stream_result`, `wants_stream_verify`), `monitoring/runtime.rs` (intervals). |
| B — Network Watchdog | `windows/netinfo.rs` (adapter, gateway, ICMP ping, DNS resolve), `network/mod.rs` (probe cycle: gateway ping, multi-target ICMP, DNS, TCP, HTTPS; classification; manual speed test), `Engine::push_network_sample`, `run_network` task. |
| C — Meeting Detector | `meeting/mod.rs` (evaluate processes, browser-uses-camera heuristic, confidence levels), `settings.rs` (`meeting_apps` configurable list), `Engine::update_processes`, `set_meeting_mode`. |
| D — Insta360 Controller Monitor | `controller/mod.rs` (registry discovery, configurable process names/path), `Engine` controller state inside `update_processes`, manual restart command and action executor. |
| E — Event Correlation | `correlation/mod.rs` (evidence extraction, `diagnose`), `Engine::open_incident`, `recompute_diagnosis`, event buffer with backfill. |
| F — Automatic Recovery | `recovery/mod.rs` (`RecoveryState`, `SystemAction`, `ActionOutcome`), `Engine` recovery state machine (`tick`, `begin_controller_recovery`, `offer_or_exhaust`, `approve_recovery`, `apply_action_outcome`, `exhaust_recovery`), executor in `runtime.rs` → `windows/devices.rs::set_device_enabled`. |
| G — System Resource Monitor | `Engine::update_resources` (Sysinfo, every 5 s), context event `resource_pressure`. |
| H — Incident Logger | `database/mod.rs`, `database/repo.rs`, `migrations/0001_init.sql`, `reporting.rs`, commands `list_events`, `list_incidents`, `get_incident`, `export_data`, `export_incident_report`. |
| Tray / notifications / startup | `lib.rs` (tray icon, menu, close-to-tray, autostart plugin), `Engine::notify` + `take_notifications`, runtime sends via `tauri-plugin-notification`. |

Notes on deliberate mapping choices:

- There is no separate `notifications/` or `security/` directory. Notification construction and
  de-duplication are in `Engine::notify` (engine.rs); security-relevant Windows checks
  (`is_elevated`, path/process helpers) are in `windows/system.rs`. Reporting lives in
  `reporting.rs`.
- `monitoring/sim.rs` holds the runtime simulation state used only when the user enables
  **Simulation Mode** in Settings; it never activates on its own and is marked in the UI.

## 3. Engine state machine

`Engine` (in `monitoring/engine.rs`) holds:

- **Camera:** `known_devices`, preferred device, `camera_present`, `camera_absent_since`
  (debounce), `stream` (`verified | failed | in_use | unverified | unknown`), `last_verify_at`,
  `verify_failures`, `controller` runtime, `camera_in_use_by`, `last_disconnect_at`,
  `disconnects_today`, `just_recovered_until`.
- **Meeting:** evaluated `MeetingSection`, manual toggle, previous app list.
- **Network:** latest assessment, thresholds, outage tracking, samples.
- **Resources:** latest CPU/RAM and pressure flag.
- **Incident:** `Option<IncidentRuntime>` (row + linked events), recent incidents, last closed
  incident, event ring buffer used for backfill, diagnosis-dirty flag.
- **Recovery:** `RecoveryRuntime` (state, cycle counters, due timestamps, pending proposal/attempt,
  cooldown), statistics.
- **Outputs:** pending `actions` (executed by the runtime), `notifier` (pending notifications with
  per-kind de-duplication window, default 120 s).

### Tick (every 250 ms in the runtime)

1. Retention pruning (at most every 30 min) and recovery-stat refresh (every 30 s).
2. If paused or no incident: refresh camera status and return.
3. Recompute diagnosis if dirty.
4. Process every due recovery state transition in a bounded loop (up to 8 iterations) so a delayed
   tick catches up through passive wait → re-check → Controller recovery.
5. Refresh camera status.

### Status model

Camera status combines device presence, stream state, controller state, recovery state and
"recently recovered" window. It uses only the required vocabulary: Healthy, Monitoring, Warning,
Critical, Disconnected, Recovering, Recovered, Unverified, Unknown. Rules (abridged):

- Device absent → **Recovering** during an active recovery, otherwise **Disconnected**.
- Device present and stream `verified` → **Healthy**.
- Device present, stream `failed` → **Critical** (capture incident).
- Device present, verification not available (in use, disabled, awaiting check, or unknown) →
  **Unverified** / **Monitoring** / **Recovered** — never Healthy.
- Paused → **Unknown** (or last known presence without claiming health).

## 4. Camera monitoring details

- **Arrival/removal:** a hidden message-only window registers `GUID_DEVINTERFACE_IMAGE` via
  `RegisterDeviceNotificationW`; the wndproc pushes `Arrival`/`Removal` hints into an
  `mpsc` channel. The runtime drains hints every 250 ms and forces an immediate re-enumeration.
- **Fallback polling:** SetupAPI enumeration of the image device interface class every
  `camera.poll_interval_ms` (default 3000 ms).
- **Identity:** instance ID, friendly name, manufacturer; Insta360 detected by name containing
  "insta360" or manufacturer, stored in `camera_devices`. The preferred device is auto-selected
  when exactly one camera exists or none is selected; the user can pick another.
- **Disconnect confirmation:** removal hint confirms immediately; otherwise the device must be
  absent for `disconnect_debounce_ms` (default 1500 ms).
- **Stream verification:** only when a camera is present, verification is enabled, no confirmed
  meeting is active (`meeting_safe_mode`), the camera is not in use by another process
  (ConsentStore `LastUsedTimeStop == 0` for the device's interface), and the interval (default
  5 s) has elapsed. Media Foundation opens the camera, reads one RGB32/NV32 frame with a timeout
  and closes it. `verify_failures >= 2` logs `stream_failed` and opens a capture-failure incident.
  When the device is in use, stream state is `in_use` and no capture session is opened.

## 5. Network diagnostics

One probe cycle every `network.interval_ms` (default 5000 ms) inside a dedicated async task, so a
slow or unreachable network never blocks camera monitoring:

- Primary interface from `GetAdaptersAddresses` (name, description, type wifi/ethernet/other,
  gateway).
- Gateway ICMP echo.
- ICMP echo to enabled public targets (Cloudflare `1.1.1.1`, Google `8.8.8.8`) — minimum,
  average, maximum latency, jitter (mean absolute difference of consecutive RTTs), loss %.
- DNS resolution timing, TCP connect timing to a public endpoint, HTTPS health of enabled
  connectivity endpoints (`https://cp.cloudflare.com/generate_204`,
  `https://connectivitycheck.gstatic.com/generate_204`) or a user-provided HTTPS URL.
- ICMP blocked by the network is detected separately and not reported as instability; TCP/HTTPS
  checks then carry the assessment.
- Outage tracking: `internet_ok == false` starts an outage timer; Warning at 3 s, Critical at
  10 s (configurable); end of outage records duration and increments `outages_today`.
- Classification: healthy / warning / critical from latency, jitter, loss and outage thresholds;
  diagnosis text distinguishes local adapter-down, gateway problem (local Wi-Fi/router), DNS
  failure, HTTPS blocked and Internet/WAN instability using the observed evidence.
- A manual speed test (download from Cloudflare, fallback Google, capped at ~20 s, ≥ 8 MB) is
  only executed on user request from the Network page.
- The DNS lookup and TCP connect checks use the first enabled target and that target's own port.

## 6. Correlation and diagnosis

An incident records whether it is a capture-failure incident and the Controller state observed
while it is open, so a later Controller restart does not erase the evidence in the diagnosis.

Events get metadata `kind` (e.g. `device_removed`, `pnp_removed`, `pnp_problem`,
`capture_stack_missing`, `controller_exited`, `stream_failed`, `net_warning`, `net_critical`,
`net_outage_start`, `net_outage_end`, `net_gateway_down`, `resource_pressure`). When an incident
opens, buffered events from the last 30 s are backfilled and linked. Kernel-PnP configuration
events (420 device removed, 411 problem, 410 started) are read from
`Microsoft-Windows-Kernel-PnP/Configuration` and mapped onto the camera instance.

`correlation::diagnose` computes confidence per category in a window around incident time `t0`:

| Category | Evidence | Confidence |
|---|---|---|
| CONTROLLER_PROCESS_FAILURE | `controller_exited` within −10 s…+8 s; or installed & not running; or not installed | 0.80 / 0.60 / 0 |
| CAMERA_DRIVER_FAILURE | `pnp_problem`; `capture_stack_missing` | 0.75 / 0.65 |
| VIDEO_CAPTURE_FAILURE | stream verification failed while device present | 0.75 |
| USB_DEVICE_REMOVAL | OS removal event (`device_removed`/`pnp_removed`); weak fallback when device just disappeared | 0.85 / 0.50 |
| NETWORK_INSTABILITY | outage; critical; warning in window | 0.70 / 0.65 / 0.55 |
| CONFERENCING_APPLICATION_ISSUE | meeting app exited near incident | 0.45 |
| SYSTEM_RESOURCE_PRESSURE | `resource_pressure` in window | 0.35 |

The primary classification is the highest confidence ≥ 0.5, with fixed priority on exact ties
(controller > driver > capture > USB > network > conferencing > resource); otherwise
`UNKNOWN_FAILURE` (0.35). Factors with confidence > 0 but below the primary are `contributing`;
zero-confidence factors are `excluded` with an explanatory text. The summary always states that
network instability is a temporal association and that causation has not been established — it
never claims a root cause as proven.

## 7. Recovery engine

States (`recovery/mod.rs`): `Idle`, `PassiveWait`, `Recheck`, `ControllerRecovery`,
`ControllerPending`, `AdvancedPending`, `AdvancedExecuting`, `VerifyingReturn`, `Cooldown`,
`ManualRequired`.

| Level | Step | Default timing / rules |
|---|---|---|
| 0 | Detection, incident row, evidence, network snapshot, meeting state | immediate |
| 1 | Passive wait, re-enumerate, second check | 3 s, then 5 s |
| 2 | Controller recovery: start if not running, controlled restart if running | due 15 s after incident; skipped if controller restart permission is off, or if the Controller is running while another application is using the camera (meeting-safe policy during a meeting, camera-in-use policy otherwise). A restart is also skipped when a PID no longer matches the Controller image, and no second Controller is started while an old process survives |
| 3 | Advanced device disable/enable of the selected camera instance only | requires `advanced_usb_recovery_allowed`, administrator rights, and explicit user confirmation via `approve_recovery`; never touches other devices |
| — | Bounded retries | max 3 automatic attempts per cycle (passive, re-check, controller), then cooldown 60 s × 2^cycles; at most 2 cycles, then `ManualRequired` with a notification |
| — | After each action | `VerifyingReturn` window (4 s controller, 6 s device reset) re-checks the device; return closes the incident as `recovered` (stream verified) or `recovered_unverified`, and records success |

A camera that returns on its own during any waiting state closes the incident immediately.
Repeated identical notifications within `notifications.dedup_seconds` (default 120 s) are
suppressed.

## 8. Database

SQLite file `camguard.db` in the application data directory, migrations embedded with
`sqlx::migrate!` from `migrations/`.

| Table | Contents |
|---|---|
| `settings` | Key/value JSON settings (`app_settings`) with timestamps |
| `camera_devices` | Known cameras: instance ID, friendly name, manufacturer, first/last seen, preferred flag |
| `network_interfaces` | Reserved in the schema; the active interface is stored with every network sample |
| `network_samples` | Per-cycle metrics (latency, jitter, loss, DNS/HTTPS, status) with timestamps |
| `meeting_applications` | Reserved in the schema; configured meeting apps live in settings JSON |
| `system_events` | Event log with UTC timestamp, monotonic ms where available, category, severity, component, message, JSON metadata, incident reference, recovery status |
| `incidents` | Incident rows: start/close time, classification, status, summary, confidence, camera, JSON factors, evidence count, acknowledgement |
| `recovery_attempts` | One row per recovery step (level, action, started/finished, outcome, detail), linked to incident |
| `diagnostic_reports` | Generated report metadata (incident, type, path, timestamps) |

All timestamps are stored in UTC ISO-8601. Incident creation/update, attempt recording and status
changes use the database transaction/executor per statement; foreign keys are declared with
`ON DELETE` rules. Indexes cover timestamps, incident references, categories and statuses.
Retention pruning removes events and samples older than the configured windows.

## 9. Runtime loop and failure isolation

`monitoring/runtime.rs::run` (250 ms loop):

- Drains device hints; re-enumerates cameras when hinted or every poll interval.
- Checks camera usage every 1 s, stream verification when `wants_stream_verify` returns a device
  and verification is due, processes every 2 s, resources every 5 s, Kernel-PnP Event Log every
  30 s, tick every iteration.
- Executes queued `SystemAction`s (spawned blocking tasks for restart/start and device toggle),
  reporting `ActionOutcome` back to the engine.
- Sends pending notifications via the Tauri notification plugin and updates the tray tooltip
  (camera + network status) at most every 2 s.
- `run_network` is a separate Tokio task. Each Win32/network failure is caught, logged and turned
  into an "unknown/unavailable" state; no monitoring component can crash the process.

## 10. Frontend

- `services/api.ts` wraps all `invoke` calls and types (`types/index.ts` mirrors the serde
  camelCase contract in `models.rs`).
- `hooks/useSnapshot.ts` polls `get_snapshot` at 1 Hz; `usePolledAsync` drives charts.
- Pages: Dashboard, Camera, Network, Meeting, Recovery Center, Incident History, Reports, Settings,
  About. Design tokens live in `styles/index.css` (dark theme, custom Tailwind colors); shared
  primitives in `components/ui.tsx`, charts in `components/charts.tsx`.
- Mutation commands re-fetch the snapshot immediately so the UI never shows stale state after an
  action.
