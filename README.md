<p align="center">
  <img src="docs/images/banner.svg" alt="CamGuard — Intelligent Webcam Monitoring & Recovery" width="100%" />
</p>

<p align="center">
  <a href="https://erdalbirinci.github.io/camguard/"><img src="https://img.shields.io/badge/Website-erdalbirinci.github.io%2Fcamguard-22d3ee?style=for-the-badge&logo=githubpages&logoColor=white" alt="Website" /></a>
  <a href="https://github.com/ErdalBirinci/camguard/releases/latest"><img src="https://img.shields.io/badge/Download-Windows%20installer-34d399?style=for-the-badge&logo=windows&logoColor=white" alt="Download for Windows" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0ea5e9?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 10 and 11 x64" />
  <img src="https://img.shields.io/badge/Tauri-2-24c8db?style=for-the-badge&logo=tauri&logoColor=white" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Rust-stable-b7410e?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/React-19-61dafb?style=for-the-badge&logo=react&logoColor=white" alt="React 19" />
</p>

**CamGuard** is a local-first Windows desktop application that watches webcams (built and tuned for the
**Insta360 Link 2**), measures network stability (reference link: DNA Finland 5G / Wi‑Fi), correlates
camera failures with Windows and network events, and recovers camera availability whenever that can
be done safely.

It is not a webcam viewer, not a speed-test app, and it has no cloud backend, no account and no
telemetry. All data stays on your computer.

<p align="center">
  <a href="https://erdalbirinci.github.io/camguard/"><b>🌐 Landing page</b></a> ·
  <a href="https://github.com/ErdalBirinci/camguard/releases/latest"><b>⬇️ Download for Windows</b></a> ·
  <a href="docs/USER_GUIDE.md"><b>📘 User guide</b></a> ·
  <a href="docs/TROUBLESHOOTING.md"><b>🛠️ Troubleshooting</b></a>
</p>

---

## 📸 Screenshots

Real screenshots from the installed application on Windows 11 with an Insta360 Link 2 connected.

| Dashboard | Camera |
| :---: | :---: |
| ![Dashboard](docs/images/dashboard.png) | ![Camera monitoring](docs/images/camera.png) |
| Live status, camera, network, recovery and meeting cards | Watched camera, safe single-frame stream verification, Controller state |

| Network diagnostics | Recovery center |
| :---: | :---: |
| ![Network diagnostics](docs/images/network.png) | ![Recovery center](docs/images/recovery.png) |
| Real Wi‑Fi interface, gateway, latency, jitter, loss, DNS and HTTPS checks | Recovery state, permissions, attempts and last results |

<p align="center">
  <a href="https://erdalbirinci.github.io/camguard/">
    <img src="docs/images/landing-page.png" alt="CamGuard landing page" width="420" />
  </a>
  <br />
  <sub>The public landing page at <a href="https://erdalbirinci.github.io/camguard/">erdalbirinci.github.io/camguard</a></sub>
</p>

---

## ✨ What it does

| Area | Behaviour |
|---|---|
| **Camera watchdog** | Enumerates Windows video capture devices via the `KSCATEGORY_VIDEO_CAMERA` and `KSCATEGORY_VIDEO` device classes, identifies Insta360 Link 2 (name, manufacturer, instance ID), monitors arrival/removal with `RegisterDeviceNotificationW` **and** a configurable polling fallback (default 3 s), and confirms disconnections after a debounce window. |
| **Stream verification** | Opens the camera only when safe (not in use by another app, not in a confirmed meeting), reads **one** frame through Media Foundation and reports `verified`, `failed`, `in_use`, `unverified` or `unknown`. It never reports Healthy without evidence and never opens a second capture session. Images and audio are never stored. |
| **Network watchdog** | Interface, gateway and Internet reachability, ICMP latency, jitter, packet loss, DNS resolution, TCP connect and HTTPS health checks against Cloudflare, Google or a custom HTTPS URL. Quality metrics are averaged over the last three measurements so a single lost ping never raises an alarm. No automatic bandwidth tests; the manual speed test runs only when you press the button. |
| **Meeting detector** | Configurable process detection (Teams, Zoom, Chrome, Edge, OBS and any custom app) with confidence levels: application detected, potential meeting app (browser using the camera), user-confirmed meeting (manual toggle). |
| **Controller monitor** | Detects Insta360 Link Controller installation and process, records start/stop, detects unexpected termination, distinguishes controller failure from device failure and offers a manual or automatic restart. Optional start at login. |
| **Event correlation** | Every event (UTC + monotonic timestamp, category, severity, component, description, metadata, recovery status) is stored. A rule-based engine lists evidence factors with confidence and never states an unconfirmed cause as fact. |
| **Recovery engine** | Levels 0–3: detection → passive wait / re-enumerate → controlled Controller start or restart → permission-controlled, user-confirmed device disable/enable. Cooldown, retry limit, exponential backoff, meeting-safe policy and verification of return. |
| **Resource monitor** | Low-frequency CPU and RAM sampling recorded as context around incidents, never treated as proof of a camera failure. |
| **Incident logger** | SQLite storage with incidents, events, recovery attempts, network samples and diagnostic reports; history, detail timeline, filters, search, CSV/JSON/report export, configurable retention (default 30 days). |
| **Desktop integration** | System tray with camera/network status tooltip, Pause Monitoring, Open, Exit; close-to-tray; launch on Windows startup; Windows toast notifications with de-duplication. |
| **Reliability details** | Single-instance guard (a second launch focuses the existing window), 5 MB log rotation (`camguard.log` → `camguard.log.1`), stale incidents from a previous session closed as `unresolved` on startup. |

---

## 🔄 How recovery works

<p align="center">
  <img src="docs/images/recovery-flow.svg" alt="Recovery flow diagram" width="100%" />
</p>

1. **Detect** – a camera disappears, or the device is present but the stream fails to deliver a frame.
2. **Collect evidence** – CamGuard backfills the last 30 seconds of events and correlates camera, network,
   Controller, device and resource context. Correlation is shown as temporal association, never as proven cause.
3. **Recover** – passive wait, second device check, then a controlled Controller start/restart. Each step
   is bounded by cooldown, maximum attempts and safety rules.
4. **Verify** – an incident closes as `recovered_unverified` when the device returns, and is upgraded to
   `recovered` only after the camera delivers a frame again.
5. **Escalate** – after repeated failures the incident becomes `manual_required`. Advanced device reset
   (disable/enable the camera device) requires administrator rights, the setting enabled and explicit confirmation.

**Meeting-safe rules:**

- No second capture session while another app uses the camera.
- No Controller restart while a meeting is active or the camera is in use.
- Optional stream verification is skipped during a confirmed meeting.
- Recovery works without internet; network instability is only evidence, not a proven cause.

---

## 📶 Network quality window

<p align="center">
  <img src="docs/images/network-window.svg" alt="Network quality window diagram" width="100%" />
</p>

- Each cycle sends **4 ICMP probes per internet target** (plus up to 2 gateway probes), one DNS lookup,
  one TCP connect and one HTTPS `204` request. No continuous bandwidth testing.
- Loss, latency and jitter are averaged over the **last 3 measured cycles**.
- Quality **warnings** (gateway and internet still answer) are logged and shown in the UI **without a toast**.
- A quality **Critical** reading needs a full three-measurement window; only then a notification is sent
  (subject to the notification de-duplication window).
- Internet outage and gateway failure are different: they come from direct reachability checks and are
  reported immediately without waiting for the quality window.

---

## 🏗️ Architecture

<p align="center">
  <img src="docs/images/architecture.svg" alt="CamGuard architecture diagram" width="100%" />
</p>

| Layer | Technology |
|---|---|
| Desktop shell | Tauri 2 (Rust backend, WebView2 frontend) |
| Frontend | React 19, TypeScript, Vite 8, Tailwind CSS 4, Lucide icons, Recharts |
| Backend | Rust, Tokio, SQLx 0.8 (SQLite, runtime queries, embedded migrations), `windows` 0.61 crate for Win32 APIs, `sysinfo`, `reqwest` (rustls) |
| Storage | Local SQLite at `%APPDATA%\com.camguard.desktop\camguard.db`; technical log at `logs\camguard.log` |
| Testing | Rust unit tests + engine simulation/integration tests (mock hardware + mock network), Vitest + Testing Library component tests |
| Installer | NSIS (per-user install, no admin required) |
| Website | Static 3D landing page in [`site/`](site/) published with GitHub Pages |

<details>
<summary><b>Project structure</b> (click to expand)</summary>

```text
camguard/
  src/                        React frontend
    pages/                    9 pages (Dashboard, Camera, Network, Meeting, Recovery,
                              Incidents, Reports, Settings, About)
    components/               UI primitives, charts, layout, event list
    hooks/ services/ types/ lib/ styles/ test/
  src-tauri/
    src/
      commands/               Tauri commands (thin layer, all logic lives in Engine)
      camera/                 Device identity + mock camera backend
      network/                Network diagnostics engine + classification
      meeting/                Meeting-app evaluation
      controller/             Insta360 Link Controller discovery/process state
      correlation/            Evidence correlation and rule-based diagnosis
      recovery/               Recovery state/action types
      monitoring/             Engine (state machine), runtime loop, simulation state
      database/               SQLite pool + repository
      windows/                SetupAPI, device notifications, Media Foundation, Event Log,
                              ConsentStore, single-instance guard, Win32 helpers, netinfo
      reporting.rs            Incident report builder
      models.rs settings.rs logging.rs lib.rs main.rs
    migrations/0001_init.sql
    capabilities/default.json
    tests/                    Rust integration tests (simulation/ and unit/)
  site/                       Public 3D landing page (GitHub Pages)
  docs/                       ARCHITECTURE, INSTALLATION, USER_GUIDE, TROUBLESHOOTING,
                              SECURITY and images/
```

</details>

---

## 🔒 Privacy & safety commitments

- **No capture storage.** CamGuard never saves webcam images, video or microphone audio. Stream
  verification reads one frame in memory and discards it.
- **No cloud, no account, no telemetry.** Network checks go only to the configured public endpoints
  (Cloudflare, Google or your custom HTTPS URL). Data stays in local SQLite.
- **No conflicting sessions.** It never opens a second capture session while another app is using the
  camera, and never restarts the Controller during an active session.
- **No unproven claims.** Reports list evidence factors with confidence; network instability is shown
  as temporal association, not as a confirmed cause.
- **Consent for destructive actions.** Advanced recovery (device disable/enable) needs administrator
  rights, an explicit setting and user confirmation for each proposal.
- **Bounded automation.** Retry limits, cooldowns and exponential backoff stop endless recovery loops;
  the user is notified and manual action is requested.

More in [docs/SECURITY.md](docs/SECURITY.md).

---

## ⬇️ Download & install

1. Open the [latest release](https://github.com/ErdalBirinci/camguard/releases/latest) or the
   [landing page](https://erdalbirinci.github.io/camguard/).
2. Download **`CamGuard_0.1.0_x64-setup.exe`**.
3. Run the installer. It installs for the current user only — no administrator rights needed.
4. Start CamGuard. Monitoring begins automatically and the window closes to the system tray.

**Requirements:** Windows 10 or 11 x64, Microsoft Edge WebView2 Runtime (preinstalled on Windows 11),
and an Insta360 Link 2 webcam for the full experience (other cameras are listed and monitored too).

> [!NOTE]
> The 0.1.0 installer is **unsigned**, so Windows SmartScreen can show a warning. Choose
> **More info → Run anyway** if you trust the download source.

> [!TIP]
> To use the advanced Level 3 recovery (disable/enable the camera device in Windows), start CamGuard
> as administrator and enable **Advanced USB recovery** in Settings → Recovery. Every proposal still
> needs your confirmation.

---

## 🚀 Quick start (development)

Requirements: Windows 10/11 x64, Node.js 20+, Rust stable (MSVC toolchain), Visual Studio Build Tools
with the Windows SDK, WebView2 runtime.

```bash
npm install
npm run build                 # type-check + production frontend build
npm test                      # frontend tests (Vitest)
cd src-tauri && cargo test    # Rust unit + simulation tests
npx tauri dev                 # run the app with hot reload
```

### Build the Windows installer

```bash
npx tauri build
```

This produces the NSIS installer at
`src-tauri/target/release/bundle/nsis/CamGuard_<version>_x64-setup.exe`.

> **Git Bash note:** silent install with `/S` needs argument conversion disabled:
> `MSYS2_ARG_CONV_EXCL='*' ./CamGuard_0.1.0_x64-setup.exe /S`

---

## ✅ Test coverage

| Suite | What it checks |
|---|---|
| `cargo test` – library unit tests | Network classification, quality averaging and confirmation, meeting evaluation, correlation rules, log rotation, single-instance mutex |
| `cargo test` – `tests/simulation.rs` | Settings validation, status vocabulary, Insta360 identification and the **10 required simulation scenarios** plus capture-failure, permission and network-window tests, driven through the real `Engine` with in-memory SQLite and a mock camera backend |
| `npm test` | Formatting helpers, UI primitives (status tones, toggles, panels) and Dashboard rendering with mocked backend calls |

Current status: **19 Rust unit tests**, **23 simulation tests**, **15 frontend tests**, all passing.

---

## 📚 Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Installation](docs/INSTALLATION.md)
- [User Guide](docs/USER_GUIDE.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Security & Privacy](docs/SECURITY.md)

---

## ⚠️ Known limitations

See [TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#known-limitations). In short:

- Event Log queries need read access to the Kernel-PnP channel. A missing channel is reported as
  "not observed", never as "no event occurred".
- Device disable/enable (Level 3) needs administrator rights and always requires explicit confirmation.
- CamGuard cannot force a conferencing app to resume its video session after recovery.
- Network instability is reported as a temporal association, never as the proven cause of a USB disconnection.
- The 0.1.0 installer is unsigned; there is no MSI package.
- The landing page 3D hero loads Three.js from a public CDN; the rest of the page works offline.

---

<p align="center">
  <sub>CamGuard — local-first webcam monitoring and recovery. Built with Tauri, Rust and React.</sub>
</p>
