# CamGuard Installation

## 1. System requirements

- Windows 10 (1903 or later) or Windows 11, x64.
- Microsoft Edge WebView2 Runtime (included with Windows 11; on Windows 10 the installer can
  fetch it or install it from Microsoft).
- No administrator rights for normal operation. Administrator rights are needed only for the
  optional Level 3 advanced device recovery (disable/enable the camera device in Windows).
- No Internet connection is required for monitoring. Internet is used only for the network health
  probes and the optional manual speed test.

## 2. Install from the installer

1. Run `CamGuard_0.1.0_x64-setup.exe` (NSIS, per-user installation; no UAC prompt).
2. Windows SmartScreen may warn because the build is not code-signed. Choose **More info →
   Run anyway** if you trust the source, or build it yourself (section 4).
3. The installer copies CamGuard into your user profile (`%LOCALAPPDATA%\CamGuard`) and creates
   Start Menu and desktop shortcuts.
4. CamGuard starts and opens the Dashboard. On first start it enumerates cameras, discovers the
   Insta360 Link Controller (if installed) and selects a preferred camera.

The installer is created for the current user (`installMode: currentUser`), so it does not
require elevation and does not write to `Program Files`.

## 3. Uninstall and data removal

- Uninstall through **Settings → Apps → Installed apps → CamGuard → Uninstall** (or the Start Menu
  shortcut).
- User data is kept after uninstall so history is not lost silently. To delete everything, remove
  the data folder:

  ```
  %APPDATA%\com.camguard.desktop
  ```

  It contains `camguard.db` (SQLite database), `logs\camguard.log` and the default settings
  (exports go to `Documents\CamGuard Exports` unless changed in Settings).
- If **Launch on Windows startup** was enabled, uninstalling removes the startup entry; you can
  also disable it in Settings → General before uninstalling.

## 4. Build from source

Prerequisites:

- Node.js 20 or newer (tested with 24) and npm
- Rust stable with the `x86_64-pc-windows-msvc` toolchain (`rustup default stable`)
- Visual Studio Build Tools with the **Desktop development with C++** workload and a Windows 10/11
  SDK (for the MSVC linker and the `windows` crate)
- Microsoft Edge WebView2 runtime

Steps (Git Bash, PowerShell or cmd, from the project root):

```bash
npm install
npm test                         # frontend Vitest tests
cd src-tauri
cargo test                       # Rust unit + simulation tests
cd ..
npx tauri build                  # builds frontend, Rust release binary and the NSIS installer
```

Outputs:

- `src-tauri/target/release/camguard.exe` — the application binary
- `src-tauri/target/release/bundle/nsis/CamGuard_0.1.0_x64-setup.exe` — the installer

The NSIS bundler downloads its toolset on the first `tauri build`; an Internet connection is
required for that step only.

## 5. Development mode

```bash
npx tauri dev
```

This starts Vite on `http://localhost:1420` and launches the Tauri window with a debug build.
Logs are written to `%APPDATA%\com.camguard.desktop\logs\camguard.log` (the log folder is created
on startup).

To start minimized to the tray (as the autostart entry does), pass `--minimized`:

```
camguard.exe --minimized
```

## 6. First-run checklist

1. **Dashboard** shows the selected camera, controller status, network metrics after the first
   probe cycle (up to ~5 s) and "Waiting for first check" until then.
2. **Camera** page: verify the Insta360 Link 2 is selected as preferred; use **Verify now** to read
   one frame when the camera is not in use.
3. **Meeting** page: review the configured meeting applications and their process names.
4. **Settings → General**: enable **Launch on Windows startup** and **Start minimized** if you want
   CamGuard to run silently from boot.
5. **Settings → Recovery**: keep **Meeting-safe recovery mode** on; advanced device recovery is
   off by default and needs administrator rights plus confirmation for each use.

## 7. Version and metadata

- Product name: CamGuard — "Intelligent Webcam Monitoring & Recovery"
- Version: 0.1.0 (set in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`)
- Identifier: `com.camguard.desktop`
- Publisher / copyright: CamGuard / © 2026 CamGuard
- Icons: generated from `src-tauri/app-icon.svg` via `npx tauri icon`
