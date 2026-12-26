# CamGuard

**Intelligent Webcam Monitoring & Recovery**

[Website](https://erdalbirinci.github.io/camguard/) · [Download for Windows](https://github.com/ErdalBirinci/camguard/releases/latest) · [Releases](https://github.com/ErdalBirinci/camguard/releases)

CamGuard is a local-first Windows desktop application that watches webcams (built and tuned for the
Insta360 Link 2), measures network stability (reference link: DNA Finland 5G, 300 Mbps), correlates
camera failures with Windows and network events, and recovers camera availability whenever that can
be done safely.

It is not a webcam viewer, not a speed-test app, and it has no cloud backend, no account, and no
telemetry. All data stays on the local computer.

## What it does

| Area | Behaviour |
|---|---|
| Camera watchdog | Enumerates Windows video capture devices via Media Foundation, identifies Insta360 Link 2 (name, manufacturer, instance ID), monitors device arrival/removal with `RegisterDeviceNotificationW` **and** a configurable polling fallback (default 3 s), confirms disconnections after a debounce window. |
| Stream verification | Opens the camera only when safe (not in use by another app, not in a confirmed meeting), reads **one** frame through Media Foundation and reports `verified`, `failed`, `in_use`, `unverified` or `unknown`. It never reports Healthy without evidence and never opens a second capture session. |
| Network watchdog | Interface/gateway/Internet reachability, ICMP latency, jitter, packet loss, DNS resolution, TCP connect and HTTPS health checks against Cloudflare, Google or a custom HTTPS URL. No continuous bandwidth tests; the manual speed test only runs when you press the button. |
| Meeting detector | Configurable process detection (Teams, Zoom, Chrome, Edge, OBS and any custom app) with confidence levels: application detected, potential meeting app (browser using the camera), user-confirmed meeting (manual toggle). |
| Controller monitor | Detects Insta360 Link Controller installation and process, records start/stop, detects unexpected termination, distinguishes controller failure from device failure and offers a manual restart. |
| Event correlation | Every event (UTC + monotonic timestamp, category, severity, component, description, metadata, recovery status) is stored. A rule-based engine lists evidence factors with confidence and never states an unconfirmed cause as fact. |
| Recovery engine | Levels 0–3: detection → passive wait/re-enumerate → controlled Controller restart → permission-controlled, user-confirmed device disable/enable. Cooldown, retry limit, exponential backoff, meeting-safe policy, verification of return. |
| Resource monitor | Low-frequency CPU and RAM sampling recorded as context around incidents, never treated as proof of a camera failure. |
| Incident logger | SQLite storage with incidents, events, recovery attempts, network samples and diagnostic reports; history, detail timeline, filters, search, CSV/JSON/report export, configurable retention (default 30 days). |
| Desktop integration | System tray with camera/network status tooltip, Pause Monitoring, Open, Exit; close-to-tray; launch on startup; Windows toast notifications with de-duplication. |

## Technology

- **Desktop shell:** Tauri 2 (Rust backend, WebView2 frontend)
- **Frontend:** React 19, TypeScript, Vite 8, Tailwind CSS 4, Lucide icons, Recharts
- **Backend:** Rust, Tokio, SQLx 0.8 (SQLite, runtime queries, embedded migrations), `windows` 0.61 crate for Win32 APIs, `sysinfo`, `reqwest` (rustls)
- **Testing:** Rust unit tests, engine simulation/integration tests (mock hardware + mock network), Vitest + Testing Library component tests
- **Installer:** NSIS (per-user install, no admin required)

## Project structure

```
camguard/
  src/                        React frontend
    pages/                    9 pages (Dashboard, Camera, Network, Meeting, Recovery, Incidents, Reports, Settings, About)
    components/               UI primitives, charts, layout, event list
    hooks/ services/ types/ lib/ styles/ test/
  src-tauri/
    src/
      commands/               Tauri commands (thin layer, all logic lives in Engine)
      camera/                 device identity + mock camera backend
      network/                network diagnostics engine + classification
      meeting/                meeting-app evaluation
      controller/             Insta360 Link Controller discovery/process state
      correlation/            evidence correlation and rule-based diagnosis
      recovery/               recovery state/action types
      monitoring/             engine (state machine), runtime loop, simulation state
      database/               SQLite pool + repository
      windows/                SetupAPI, device notifications, Media Foundation, Event Log, ConsentStore, Win32 helpers, netinfo
      reporting.rs            incident report builder
      models.rs settings.rs logging.rs lib.rs main.rs
    migrations/0001_init.sql
    capabilities/default.json
    tests/                    Rust integration tests (simulation/ and unit/)
  docs/                       ARCHITECTURE, INSTALLATION, USER_GUIDE, TROUBLESHOOTING, SECURITY
```

The Rust integration tests live in `src-tauri/tests/` (the only location Cargo compiles for an
integration test target of the `camguard_lib` crate) instead of a root `tests/` folder.

## Quick start (development)

Requirements: Windows 10/11 x64, Node.js 20+, Rust stable (MSVC toolchain), Visual Studio Build
Tools with the Windows SDK, WebView2 runtime (preinstalled on Windows 11).

```bash
npm install
npm run build          # type-check + production frontend build
npm test               # frontend tests (Vitest)
cd src-tauri && cargo test   # Rust unit + simulation tests
npx tauri dev          # run the app with hot reload
```

## Building the Windows installer

```bash
npx tauri build
```

This produces the NSIS installer at
`src-tauri/target/release/bundle/nsis/CamGuard_<version>_x64-setup.exe`.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Installation](docs/INSTALLATION.md)
- [User Guide](docs/USER_GUIDE.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Security & Privacy](docs/SECURITY.md)

## Test coverage

- `cargo test` in `src-tauri`:
  - library unit tests: network classification, meeting evaluation, event correlation rules
  - `tests/simulation.rs`: settings validation, status vocabulary, Insta360 identification and the
    **10 required simulation scenarios** plus capture-failure and permission checks, all driven
    through the real `Engine` with the in-memory SQLite database and mock camera backend.
- `npm test`: formatting helpers, UI primitives (status tones, toggles, panels) and Dashboard
  rendering with mocked backend calls.

## Known limitations

See [TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#known-limitations). In short: Event Log queries
need read access to the Kernel-PnP channel (normally available to standard users; a missing
channel is reported as "not observed", never as "no event occurred"); device disable/enable
(Level 3) needs administrator rights and always requires explicit confirmation; CamGuard cannot
force a conferencing app to resume its video session after recovery; network instability is
reported as a temporal association, never as the proven cause of a USB disconnection.
