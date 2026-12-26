# CamGuard Security & Privacy

CamGuard is a local monitoring utility. Privacy is a product requirement, not an option.

## 1. Guarantees

CamGuard:

- Operates fully locally; **no cloud backend, no account, no telemetry, no analytics, no crash
  reporting**.
- **Never captures, stores or transmits webcam images or video.** Stream verification reads one
  frame into memory solely to check that the camera delivers data, then releases it; the frame is
  discarded and never written to disk or sent anywhere.
- **Never records microphone audio, meeting content, participant names or meeting metadata.**
- **Never stores passwords or credentials.**
- **Does not upload anything** on its own. Network traffic originates only from:
  - ICMP echo, DNS, TCP and HTTPS health probes to the configured targets (Cloudflare, Google or a
    user-provided HTTPS endpoint) — small, periodic, no upload of local data; the HTTPS request
    body is empty.
  - The manual speed test, only when you press the button (empty HTTPS GET to Cloudflare/Google).
- Exports and diagnostic reports are created **only** when you explicitly trigger them.

## 2. Data stored locally

Location: `%APPDATA%\com.camguard.desktop\` (per-user profile ACLs apply; other standard users
cannot read it).

| Item | Content | Why |
|---|---|---|
| `camguard.db` | Settings JSON, camera device records (instance ID, name, manufacturer, timestamps), network interface names, network samples (latency, jitter, loss, DNS/HTTPS timings, status), meeting app names/process names, system events (messages + technical metadata), incidents (classification, summary, factors, confidence), recovery attempts, diagnostic report metadata | Monitoring history, correlation, recovery audit, exports |
| `logs\camguard.log` | Technical log lines (component, level, message), rotated/limited | Error diagnosis |
| Exports (default `Documents\CamGuard Exports`) | Files you explicitly generate | User-requested export/report |

CamGuard does **not** store: images, audio, screen content, clipboard data, browsing history,
keystrokes, process command lines, other users' files, or any data from outside the monitoring
scope. Camera usage detection reads only the Windows ConsentStore "last used stop time" value for
the camera device interface to know whether another app is using the camera.

Retention: events and network samples are pruned automatically (default events 30 days, samples
7 days; configurable). Incidents, attempts and reports stay until you delete the database.

## 3. Exports — what they contain

All exports are started by the user from the Reports page or an incident detail view, and are
written to the configured export directory. The Reports page explains the contents before export.

- **CSV export:** events (timestamp, category, severity, component, message, recovery status,
  incident ID) or incidents / recovery attempts, depending on the chosen dataset.
- **JSON export:** the same structured records including incident summaries, factors and metadata.
- **Diagnostic report (Markdown):** a readable incident or range report: summary, classification
  with confidence and the explicit statement that associations are not proven causes, evidence
  factors, event timeline, recovery attempts, network metrics around the incident, camera device
  name/instance ID, application version. It does **not** include images, audio, user names,
  account information, passwords or unrelated process data.

Review a report before sharing it: it contains local device identifiers (for example the camera
instance ID and network interface name).

## 4. Privileges and privileged operations

- Normal operation runs **without administrator rights** (per-user NSIS install, `currentUser`).
- The only privileged operation is **Level 3 advanced device recovery**: disabling and re-enabling
  the exact selected camera device via Windows Configuration Manager
  (`CM_Locate_DevNodeW` → `CM_Disable_DevNode` / `CM_Enable_DevNode`).
- Requirements for Level 3:
  1. the user enables **Advanced USB recovery** in Settings → Recovery;
  2. CamGuard is running elevated (checked with the Windows token elevation API; reported in the
     About page and Recovery Center);
  3. automatic recovery (passive wait, re-enumerate, Controller recovery) did not bring the camera
     back;
  4. the user explicitly **approves** the proposal, which names the exact device and explains the
     effect. Declining does nothing.
- CamGuard never disables unrelated USB devices, never restarts Windows, never force-removes a
  device it did not identify as the selected camera, and never executes advanced recovery without
  confirmation.
- Controller restart is permission-gated in Settings and skipped when the meeting-safe policy
  applies and the camera is in use; the process is terminated only when the configured executable
  matches the configured Controller process names and the path was discovered or provided by the
  user.

## 5. Application hardening

- **Tauri capabilities:** the frontend may only call the registered commands; the capability file
  enables window show/hide/minimize, tray, notification and autostart permissions and nothing else.
- **CSP:** the webview restricts content to `self`, inline styles and Tauri IPC; no remote scripts,
  no remote frames, no external connections from the UI.
- **No shell execution** and no arbitrary file read/write commands: exports write only into the
  configured export directory; paths are validated.
- **Input validation:** all settings are validated and clamped in `Settings::normalize`; custom
  HTTPS URLs must use `https://`; at least one network target always remains enabled; export
  directories must be non-empty/writable.
- **SQL:** all database access uses bound parameters (SQLx), no string-concatenated queries.
- **IDs:** incident IDs are random UUID v4 values.
- **Error handling:** Windows API and I/O failures are logged and represented as "unknown" or
  "error" states; they do not crash the app and never result in a false Healthy status.

## 6. Network endpoints

Default outbound checks (only these):

- ICMP echo to the local gateway, `1.1.1.1` (Cloudflare) and `8.8.8.8` (Google) — configurable
  off.
- DNS resolution of `cloudflare.com`.
- TCP connect to port 443 of Cloudflare/Google.
- HTTPS `GET` with empty body to `https://cp.cloudflare.com/generate_204` and
  `https://connectivitycheck.gstatic.com/generate_204`, or your custom HTTPS URL.
- Manual speed test (button): HTTPS `GET` to the Cloudflare speed endpoint, fallback Google, capped.

No request contains local monitoring data, identifiers or user information.

## 7. Reporting a security issue

Report suspected vulnerabilities privately to the project maintainer rather than in a public
issue. Include the CamGuard version, Windows version and reproduction steps; do not attach
personal exports unless necessary.
