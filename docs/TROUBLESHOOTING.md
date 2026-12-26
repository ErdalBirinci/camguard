# CamGuard Troubleshooting

Start with the log file: `%APPDATA%\com.camguard.desktop\logs\camguard.log`. Errors from monitoring
components are logged there with a `[WARN]` or `[ERROR]` level and never stop the rest of the app.
The **About** page shows the exact data, database and log paths and whether CamGuard runs elevated.

## Common problems

### The camera is not listed / "No camera selected"

- Check Windows **Camera** app and Device Manager → **Cameras** / **Imaging devices**.
- Replug the Insta360 Link 2 or try another USB port (direct port, not a passive hub).
- The Insta360 Link 2 usually appears in two modes (USB camera and a second interface); CamGuard
  monitors the image capture device reported by Windows.
- Press **Verify now** on the Camera page after the camera reappears.
- Enumeration is event-driven with a 3 s fallback; give it up to 3 s after hot-plugging.

### Camera status is "Unverified" and never becomes "Healthy"

This is intentional when CamGuard cannot safely verify a frame:

- Another application is using the camera — the Dashboard shows **In use by**. CamGuard does not
  open a second capture session. It verifies within 5 s after the application releases the camera.
- A meeting is confirmed and **Meeting-safe recovery mode** is on — verification is skipped during
  the meeting.
- **Camera verification** is disabled in Settings → Camera.
- Verification failed because the device is present but not delivering frames: status becomes
  **Critical**, a capture-failure incident opens, and it closes automatically as **Recovered**
  when frames are delivered again.

### Insta360 Link Controller is "Not detected yet" or "Not installed"

- CamGuard discovers the Controller from its usual installation locations, the uninstall registry
  entries and configured process names (`Insta360 Link Controller.exe`, `Insta360 Link.exe`,
  `LinkController.exe`).
- If you installed it in a non-standard folder, set the full executable path in
  Settings → Insta360 Controller.
- No Insta360 SDK or private API is used, so CamGuard only relies on the executable path and
  process names.

### Automatic Controller restart was skipped during a meeting

This is the meeting-safe policy: when meeting mode is active, the Controller is running and the
camera appears to be in use by an active application, CamGuard records a **skipped** recovery step
("Meeting-safe policy…") instead of restarting the Controller and interrupting the session. The same
skip applies at any time ("Camera-in-use policy…") when another application is using the camera. After
the meeting ends, use **Restart Controller** or let the next cycle try. You can disable the
meeting-safe policy in Settings → Recovery, but that allows disruptive restarts during meetings.

### "Advanced recovery requires administrator privileges"

Level 3 (disable/enable the camera device) is gated:

1. Enable **Advanced USB recovery** in Settings → Recovery.
2. Exit CamGuard from the tray and start it again with **Run as administrator**. The About page and
   Recovery Center show whether CamGuard is elevated.
3. When automatic recovery fails, review the proposal and click **Approve**. CamGuard never performs
   this operation without confirmation and never touches devices other than the selected camera.

If you do not want to run as administrator, keep advanced recovery off; the Recovery Center tells
you what to try manually (replug the camera, check Device Manager).

### Windows Event Log shows "not observed" or no Kernel-PnP events

CamGuard reads `Microsoft-Windows-Kernel-PnP/Configuration` (420 removed, 411 problem, 410 started).
If the channel is not readable on your system, the report explicitly says that no OS removal event
was captured ("event logging may be limited") and the classification falls back to the other
evidence — for example `NETWORK_INSTABILITY` with a lower-confidence USB factor. It never claims
that Windows recorded nothing.

### Network shows "Unknown" or all probes fail

- "Waiting for first check" for the first few seconds after startup is normal.
- If ICMP (ping) is blocked by your network or router, CamGuard detects this and relies on TCP
  and HTTPS checks; latency/jitter may be shown as unavailable.
- A failed HTTPS check can be caused by a captive portal, VPN or firewall. Configure a different
  **custom HTTPS endpoint** in Settings → Network, or disable one of the built-in targets.
- The speed test needs Internet access and may be rate-limited; it is manual only and never runs
  during normal monitoring.

### Network instability did not cause the camera failure — why does the incident mention it?

Because CamGuard reports **correlation, not causation**. If network trouble and a camera
disconnection overlap in the correlation window, the incident lists network instability as a
*contributing* factor with the sentence "temporally associated … causation has not been
established". A network interruption on the WAN side does not physically disconnect a USB webcam;
therefore an OS removal event or Controller exit is ranked above the network factor.

### Notifications do not appear

- Enable notifications for CamGuard in Windows Settings → System → Notifications; turn off Do Not
  Disturb / Focus Assist.
- Check the toggles in Settings → Notifications and the de-duplication window (default 120 s).
- Notifications are generated by the background engine when it is running; if the app was started
  minimized before Windows finished starting, wait for the first notification cycle.

### Tray icon missing after closing the window

The window closes to the tray when **Minimize to tray** is on (default). Check the hidden-icons
overflow in the taskbar. To fully quit, right-click the tray icon → **Exit CamGuard**. If Windows
Explorer restarted, the tray icon is recreated with the next tray update (≤ 2 s).

### Launch on Windows startup does not work

Toggle the setting off and on again in Settings → General. It uses the per-user startup entry
(Tauri autostart plugin). Starting with `--minimized` hides the window at boot. Some system
"startup apps" managers disable new entries automatically.

### Database or export errors

- Database: `%APPDATA%\com.camguard.desktop\camguard.db`. If it is locked by another process or the
  disk is full, the error is logged and the UI shows the failure; monitoring continues in memory
  where possible.
- Exports: if the export directory is not writable, choose another folder in Settings → Logging.
- Retention pruning removes events and samples older than the configured days/hours, at most every
  30 minutes.
- The technical log `logs\camguard.log` is rotated to `camguard.log.1` when it reaches 5 MB.

### App does not start / blank window

- Install or repair the Microsoft Edge WebView2 Runtime.
- Check `logs\camguard.log` for a startup error.
- If the database migration fails (e.g. corrupted file), rename `camguard.db` to
  `camguard.db.bak` and restart; a fresh database is created. Incident history in the old file is
  not migrated automatically.

## Known limitations

- **No MSI:** only the NSIS installer is produced (per-user, no admin). An MSI would require WiX
  and an elevated install.
- **No code signing:** Windows SmartScreen may warn; sign the installer for distribution.
- **Stream verification reads one frame** through Media Foundation and immediately closes the
  device. It is skipped while another app uses the camera. There is no passive frame inspection.
- **Conferencing session resume:** after recovery CamGuard cannot make Teams/Zoom/a browser resume
  its old video track; re-select or toggle the camera in the meeting app.
- **Advanced recovery** needs administrator rights and always needs confirmation. CamGuard does not
  restart Windows, power-cycle hardware or touch other USB devices.
- **Insta360 specifics:** only documented OS mechanisms are used (device list, Registry/ConsentStore
  camera usage, process list, executable discovery). No undocumented SDK or private protocol.
- **Event Log access:** Kernel-PnP reads need read permission on that channel; a missing channel
  is reported as "not observed".
- **Simulation mode:** simulated camera/network/controller events are labelled as simulation in the
  UI and stored as normal events with simulated device names ("CamGuard Simulation"); do not
  confuse them with real hardware tests.
- **Language and theme:** English UI and dark design only. The unimplemented language and theme
  options were removed from Settings.
- **Windows 10:** the Win32 APIs used are available on Windows 10 1903+, but the release was tested
  on Windows 11 only.
