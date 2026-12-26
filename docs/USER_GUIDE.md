# CamGuard User Guide

CamGuard runs in the background, watches your webcam and network, records what happened, and tries
to bring the camera back safely when it disappears. This guide walks through the window and the
system tray.

## 1. Status vocabulary

Every status badge uses one of these values:

| Status | Meaning |
|---|---|
| **Healthy** | Confirmed good: device present and a frame was verified, or the network probe is within thresholds. |
| **Monitoring** | Normal background monitoring without a positive health confirmation (e.g. not yet checked). |
| **Warning** | Degraded: network above warning thresholds, controller stopped unexpectedly, recovery cooling down. |
| **Critical** | Serious: capture failure with the device present, network outage over 10 s, unsuccessful recovery. |
| **Disconnected** | The preferred camera is not present in Windows. |
| **Recovering** | The camera is missing and the recovery engine is working on it. |
| **Recovered** | The camera is available again; the video stream has not been verified (yet). |
| **Unverified** | The device is present, but the stream state is unknown because verification was skipped (camera in use, meeting-safe mode, disabled, or awaiting the next check). |
| **Unknown** | No reliable information yet, or monitoring is paused. |

CamGuard never shows **Healthy** when the real state is unknown.

## 2. The window

The window has a left navigation bar and nine pages. The header shows the current camera badge,
network badge, a **Meeting in Progress** switch and a Pause/Resume button. The window can be closed
at any time; CamGuard keeps running in the tray unless you choose **Exit CamGuard**.

### Dashboard

Live overview of the four systems:

- **Camera Status:** selected camera name and instance ID, device availability, stream
  verification state, Controller status, which application is using the camera, last disconnect
  time, disconnects today.
- **Network Status:** interface, Internet and gateway reachability, latency, jitter, packet loss,
  DNS, HTTPS check, last check time, plain-language diagnosis.
- **Recovery Status:** engine state, last attempt, last success, success rate, recovered
  incidents / attempts.
- **Meeting Status:** detected application, confidence, manual meeting mode, meeting-safe policy,
  active monitoring.
- Charts: network latency & jitter (60 min), packet loss (60 min), camera connection events
  (24 h per hour), incident frequency (14 days). Empty charts show "no data yet" instead of fake
  curves.
- An active incident banner appears at the top with a shortcut to the Recovery Center.
- Recent Incidents, Recent Events and System Resources (CPU, memory, pressure context).

### Camera Monitoring

- Preferred camera selector and the list of detected cameras (Insta360 devices are marked).
- Current status, stream verification detail, last verified time, device availability, Controller
  status and executable path, last start/exit, restarts today.
- **Verify now:** reads one frame immediately. If another application is using the camera, or a
  confirmed meeting is active with meeting-safe mode on, verification is refused with an
  explanation instead of opening a conflicting capture session.
- **Restart Controller:** asks the Controller to restart (running) or start (not running).
- Camera stream events chart and recent camera events for the last 24 hours.

### Network Diagnostics

- Current interface, gateway, Internet availability, DNS, HTTPS, TCP connect, outage statistics
  (last outage, duration, outages today).
- Live latency, jitter and loss numbers with configurable thresholds shown alongside. Each
  cycle sends four ICMP probes per internet target. Loss, latency and jitter are averaged over
  the last three measurements. Quality warnings (gateway and internet still answer) are logged
  and shown in the UI without a toast. A quality Critical reading needs a full three-measurement
  window, and only then sends a notification.
- 60-minute charts for latency/jitter and packet loss, and recent network events.
- **Run speed test:** manual only. Downloads a small amount of data from Cloudflare (fallback
  Google) for a few seconds and shows the measured throughput. It is never scheduled
  automatically; do not run it during a video conference.

### Meeting Detection

- Manual **Meeting in Progress** toggle — the only way to mark a meeting as *confirmed*.
- Recommended toggle handling: turn it on when you join a meeting, off when you leave.
- Detected applications with their process name and per-app confidence:
  - **Application detected** — a dedicated app (Teams, Zoom, OBS) is running, or a browser is
    running. Meeting mode becomes active only for dedicated apps (a running browser alone does not
    prove a meeting).
  - **Potential meeting application** — a configured browser is using the camera.
  - **Confirmed** — manual toggle on.
- Meeting-safe policy state and recent meeting events.
- Settings for this page are under Settings → Meeting Applications (add/remove apps, kinds
  `teams`, `zoom`, `browser`, `studio`, `other`, and process names).

### Recovery Center

- Recovery engine state, the automatic steps and their outcomes for the active incident, next
  retry time, retry budget, cooldown.
- **Proposed advanced action** (Level 3): appears only when automatic recovery did not work,
  advanced recovery is allowed in Settings and CamGuard runs as administrator. It names the exact
  device and explains what will happen. Nothing is executed until you click **Approve**. A
  **Decline** button leaves the camera for manual handling.
- Recovery history: attempts with level, action, outcome, detail and time; success rate.
- Manual **Restart Controller** action.
- **Important:** CamGuard restores camera *availability in Windows*. It cannot force Teams, Zoom
  or a browser to resume its old video session; if video does not come back in the meeting app,
  re-select the camera or toggle the camera off/on in that app.

### Incident History

- Filters: date range (from/to), severity, category/component, status, classification and free
  text search.
- Incident list with classification, status, confidence, event count, start/close times.
- Selecting an incident opens the detail view: summary, evidence factors with confidence and role
  (primary / contributing / excluded), a merged timeline of all linked events, linked recovery
  attempts, acknowledgement and **Export report** (diagnostic report for that incident).
- An incident that was still open when CamGuard last stopped is closed as **Recovery
  unsuccessful** on the next start. CamGuard does not know whether the camera recovered while it
  was not running.

### Diagnostic Reports

- Export data as **CSV** or **JSON** (events, incidents, recovery attempts, network samples) to
  the configured export directory.
- Generate a full diagnostic report (Markdown/text) for a time range, with an explanation of what
  the report contains.
- **Open export folder** button and the path of the most recent export.
- Read-only view of recent Windows Kernel-PnP device events (420 removed, 411 problem, 410
  started) that CamGuard could read.

### Settings

- **General:** launch on Windows startup, start minimized, auto-start monitoring, minimize to
  tray, start Insta360 Link Controller at startup. The interface is dark and in English only.
- **Camera:** preferred camera, enumeration poll interval, disconnect debounce, verification
  enabled, verification interval.
- **Network:** probe interval, thresholds (latency, jitter, packet loss, outage warn/critical),
  targets (Cloudflare, Google, custom HTTPS URL — must start with `https://`).
- **Recovery:** automatic recovery, Controller restart permission, advanced USB recovery
  permission, max retry attempts, cooldown, passive wait, second check delay, Controller recovery
  delay, meeting-safe mode.
- **Meeting applications:** add, remove or edit apps and their process names.
- **Instance360 Controller:** controller executable path (leave empty for automatic discovery) and
  process names.
- **Notifications:** per-event toggles (camera disconnected, camera recovered, network instability,
  controller failure, recovery unsuccessful, critical incident) and de-duplication window.
- **Logging & data:** retention days (default 30), network sample retention hours, export
  directory.
- **Simulation mode:** for testing without hardware — simulate camera removal/return, stream
  failure/fix, controller crash/start, network instability, outage, gateway down, recovery and a
  reset. Clearly badged in the UI.
- **Restore Defaults** and **Save**. Every value is validated and clamped; invalid input shows an
  error and is not saved.

### About CamGuard

Version, description, data directory, database and log paths, elevation state, links to docs and
licence/attribution notes.

## 3. System tray

- Left-click the tray icon or choose **Open CamGuard** to show the window.
- The tooltip shows camera status and network status, updated a few seconds apart.
- Menu: **Open CamGuard**, **Pause Monitoring / Resume Monitoring**, **Exit CamGuard**.
- Closing the main window hides it to the tray when **Minimize to tray** is enabled (default).
  Monitoring continues. Only **Exit CamGuard** stops the application.

## 4. Notifications

Windows toast notifications are sent for critical events when enabled in Settings:

- Camera disconnected, camera recovered, controller failure, recovery unsuccessful, critical
  incident (e.g. advanced recovery needs confirmation), network instability.
- Duplicate notifications of the same kind within the de-duplication window (default 120 s) are
  suppressed.
- If notifications do not appear, check Windows **Settings → System → Notifications** and enable
  notifications for CamGuard; also make sure Do Not Disturb / Focus Assist is off.

## 5. How recovery works in practice

1. The camera disappears. CamGuard records an incident, collects evidence (Windows device events,
   controller state, network state, resources) and starts the passive wait.
2. If the camera returns within the passive wait or the second check, the incident closes as
   **Recovered · stream unverified**. When the next safe verification succeeds, it becomes fully
   **recovered**.
3. Otherwise, after 15 s, CamGuard checks the Controller. If the Controller is not running it is
   started; if it is running it is restarted — except when another application is using the
   camera (meeting-safe policy during a meeting, or the camera-in-use policy at any time), in
   which case the restart is skipped so an active session is not interrupted.
4. If the camera is still missing, automatic recovery cools down (60 s, then longer) and retries
   in a second bounded cycle. After that, automatic attempts stop and you are notified.
5. If advanced recovery is allowed and CamGuard runs as administrator, it proposes disabling and
   re-enabling only the selected camera device. You approve or decline. The action may interrupt
   the device for a few seconds and never affects other USB devices.
6. After any action, CamGuard verifies whether the camera returned and records the result.

## 6. Data and exports

- Database: `%APPDATA%\com.camguard.desktop\camguard.db`
- Log file: `%APPDATA%\com.camguard.desktop\logs\camguard.log`
- Default export folder: `Documents\CamGuard Exports`
- Exports happen only when you click an export button. See [SECURITY.md](SECURITY.md) for exactly
  what each export contains.
