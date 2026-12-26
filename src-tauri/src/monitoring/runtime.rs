//! Real-time monitoring runtime. Feeds observations into the engine and executes
//! actions that the recovery engine requests.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Mutex;

use crate::camera::{CameraBackend, StreamResult};
use crate::log_warn;
use crate::models::ProcInfo;
use crate::monitoring::engine::{Engine, PendingNotification};
use crate::monitoring::sim::SimState;
use crate::recovery::{ActionOutcome, SystemAction};

#[derive(Clone)]
pub struct RuntimeShared {
    pub engine: Arc<Mutex<Engine>>,
    pub sim: Arc<SimState>,
    pub http: reqwest::Client,
}

fn show_notification(app: &AppHandle, notification: &PendingNotification) {
    crate::logging::write("NOTIFY", &notification.kind, &format!("{} — {}", notification.title, notification.body));
    let result = app
        .notification()
        .builder()
        .title(&notification.title)
        .body(&notification.body)
        .show();
    if let Err(e) = result {
        log_warn!("notifications", "Could not show notification: {e}");
    }
}

async fn execute_action(action: SystemAction) -> ActionOutcome {
    let incident_id = action.incident_id().map(|s| s.to_string());
    let attempt_id = action.attempt_id();
    let name = action.action_name().to_string();
    match action {
        SystemAction::RestartController { exe, pids, .. } => {
            let result = tokio::task::spawn_blocking(move || {
                crate::controller::restart_controller(Some(&exe), &pids, true)
            })
            .await
            .unwrap_or_else(|e| Err(format!("Controller task failed: {e}")));
            ActionOutcome {
                incident_id,
                attempt_id,
                action: name,
                ok: result.is_ok(),
                detail: result.unwrap_or_else(|e| e),
            }
        }
        SystemAction::StartController { exe, .. } => {
            let result = tokio::task::spawn_blocking(move || crate::controller::start_controller(Some(&exe)))
                .await
                .unwrap_or_else(|e| Err(format!("Controller task failed: {e}")));
            ActionOutcome {
                incident_id,
                attempt_id,
                action: name,
                ok: result.is_ok(),
                detail: result
                    .map(|_| "Insta360 Link Controller was started.".to_string())
                    .unwrap_or_else(|e| e),
            }
        }
        SystemAction::ToggleDevice {
            instance_id,
            device_name,
            ..
        } => {
            let result = tokio::task::spawn_blocking(move || {
                crate::windows::devices::set_device_enabled(&instance_id, false)?;
                std::thread::sleep(Duration::from_millis(1500));
                crate::windows::devices::set_device_enabled(&instance_id, true)?;
                Ok::<String, String>(format!("{device_name} was disabled and re-enabled."))
            })
            .await
            .unwrap_or_else(|e| Err(format!("Device task failed: {e}")));
            ActionOutcome {
                incident_id,
                attempt_id,
                action: name,
                ok: result.is_ok(),
                detail: result.unwrap_or_else(|e| e),
            }
        }
    }
}

/// Main monitoring loop. Runs every 250 ms and performs due observations.
pub async fn run(shared: RuntimeShared, device_events: std::sync::mpsc::Receiver<crate::windows::devices::DeviceWatchEvent>, app: AppHandle) {
    let mut sys: Option<sysinfo::System> = match sysinfo::System::new() {
        Ok(s) => Some(s),
        Err(e) => {
            log_warn!("system", "System information could not be initialized: {e}");
            None
        }
    };
    let mut last_poll: Option<Instant> = None;
    let mut last_proc: Option<Instant> = None;
    let mut last_res: Option<Instant> = None;
    let mut last_usage: Option<Instant> = None;
    let mut last_tray: Option<Instant> = None;
    let mut last_os_poll_instant: Option<Instant> = None;
    let mut last_os_since: Option<DateTime<Utc>> = None;
    let mut running_names: Vec<String> = Vec::new();

    loop {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let now = Utc::now();

        // Device notification hints are always drained, even while paused.
        let mut removal_hint = false;
        let mut any_hint = false;
        while let Ok(ev) = device_events.try_recv() {
            any_hint = true;
            if matches!(ev, crate::windows::devices::DeviceWatchEvent::Removal) {
                removal_hint = true;
            }
        }

        let (paused, sim_on, poll_ms) = {
            let e = shared.engine.lock().await;
            (e.paused, e.settings.simulation_mode, e.settings.camera.poll_interval_ms)
        };
        if paused {
            continue;
        }

        // 1. Camera enumeration (event-driven hint or polling fallback).
        let poll_due = last_poll
            .map(|t| t.elapsed().as_millis() >= poll_ms as u128)
            .unwrap_or(true);
        if poll_due || any_hint {
            last_poll = Some(Instant::now());
            let devices = if sim_on {
                Ok(shared.sim.enumerate())
            } else {
                tokio::task::spawn_blocking(|| crate::camera::WindowsCameraBackend.enumerate())
                    .await
                    .unwrap_or_else(|e| Err(format!("Camera enumeration task failed: {e}")))
            };
            match devices {
                Ok(devs) => {
                    let mut e = shared.engine.lock().await;
                    e.update_camera(now, devs, removal_hint).await;
                }
                Err(err) => {
                    log_warn!("camera", "Camera enumeration failed: {err}");
                }
            }
        }

        // 2. Camera usage by other apps (ConsentStore), once per second.
        if last_usage.map(|t| t.elapsed() >= Duration::from_millis(1000)).unwrap_or(true) {
            last_usage = Some(Instant::now());
            let usage = if sim_on {
                None
            } else {
                let names = running_names.clone();
                tokio::task::spawn_blocking(move || crate::windows::usage::camera_in_use(&names))
                    .await
                    .ok()
                    .flatten()
            };
            shared.engine.lock().await.set_camera_usage(now, usage);
        }

        // 3. Stream verification when it is safe to do so.
        let want = {
            let e = shared.engine.lock().await;
            e.wants_stream_verify(now)
        };
        if let Some(dev) = want {
            let result = if sim_on {
                shared.sim.verify_stream()
            } else {
                // A wedged camera driver must never block the monitoring loop.
                match tokio::time::timeout(
                    Duration::from_secs(10),
                    tokio::task::spawn_blocking(move || crate::camera::WindowsCameraBackend.verify_stream(&dev)),
                )
                .await
                {
                    Ok(Ok(r)) => r,
                    Ok(Err(e)) => StreamResult::Failed(format!("Verification task failed: {e}")),
                    Err(_) => StreamResult::Failed("Stream verification did not finish within 10 seconds".into()),
                }
            };
            shared.engine.lock().await.set_stream_result(now, result).await;
        }

        // 4. Process list every 2 seconds (meeting detection, controller monitoring).
        if last_proc.map(|t| t.elapsed() >= Duration::from_millis(2000)).unwrap_or(true) {
            last_proc = Some(Instant::now());
            let procs: Vec<ProcInfo> = if sim_on {
                let settings = shared.engine.lock().await.settings.clone();
                shared.sim.processes(&settings)
            } else if let Some(sys) = sys.as_mut() {
                sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
                sys.processes()
                    .iter()
                    .map(|(pid, p)| ProcInfo {
                        name: p.name().to_string_lossy().to_string(),
                        exe: p.exe().map(|x| x.to_string_lossy().to_string()),
                        pid: pid.as_u32(),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            running_names = procs.iter().map(|p| p.name.clone()).collect();
            shared.engine.lock().await.update_processes(now, &procs).await;
        }

        // 5. System resources every 5 seconds.
        if last_res.map(|t| t.elapsed() >= Duration::from_millis(5000)).unwrap_or(true) {
            last_res = Some(Instant::now());
            if let Some(sys) = sys.as_mut() {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                let cpu = sys.global_cpu_usage() as f64;
                let total_mb = sys.total_memory() as f64 / 1024.0 / 1024.0;
                let used_mb = sys.used_memory() as f64 / 1024.0 / 1024.0;
                let mem_pct = if total_mb > 0.0 { used_mb / total_mb * 100.0 } else { 0.0 };
                shared
                    .engine
                    .lock()
                    .await
                    .update_resources(now, Some(cpu), Some(mem_pct), Some(used_mb), Some(total_mb))
                    .await;
            }
        }

        // 6. Windows Event Log (Kernel-PnP) every 30 seconds.
        if last_os_poll_instant
            .map(|t| t.elapsed() >= Duration::from_secs(30))
            .unwrap_or(true)
        {
            last_os_poll_instant = Some(Instant::now());
            let since = last_os_since.unwrap_or(now - ChronoDuration::seconds(90));
            last_os_since = Some(now - ChronoDuration::seconds(3));
            let events =
                tokio::task::spawn_blocking(move || crate::windows::eventlog::query_pnp_events(since))
                    .await
                    .unwrap_or_default();
            if !events.is_empty() {
                shared.engine.lock().await.note_os_events(now, events).await;
            }
        }

        // 7. Engine tick, actions and notifications.
        let (actions, notifications) = {
            let mut e = shared.engine.lock().await;
            e.tick(now).await;
            (e.take_actions(), e.take_notifications())
        };
        for action in actions {
            let outcome = execute_action(action).await;
            shared
                .engine
                .lock()
                .await
                .apply_action_outcome(Utc::now(), outcome)
                .await;
        }
        for n in &notifications {
            show_notification(&app, n);
        }

        // 8. Tray tooltip every 2 seconds.
        if last_tray.map(|t| t.elapsed() >= Duration::from_secs(2)).unwrap_or(true) {
            last_tray = Some(Instant::now());
            let (cam_label, net_label, paused_flag) = {
                let e = shared.engine.lock().await;
                (e.camera_status_label.clone(), e.net_label.clone(), e.paused)
            };
            if let Some(tray) = app.tray_by_id("main-tray") {
                let text = format!(
                    "CamGuard — {}{} · {}",
                    if paused_flag { "Paused. " } else { "" },
                    cam_label,
                    net_label
                );
                let _ = tray.set_tooltip(Some(text));
            }
        }
    }
}

/// Network diagnostics loop. Uses the configured interval and never runs while paused.
pub async fn run_network(shared: RuntimeShared) {
    loop {
        let (paused, sim_on, interval_ms, settings) = {
            let e = shared.engine.lock().await;
            (
                e.paused,
                e.settings.simulation_mode,
                e.settings.network.interval_ms,
                e.settings.network.clone(),
            )
        };
        if paused {
            tokio::time::sleep(Duration::from_millis(500)).await;
            continue;
        }
        let sample = if sim_on {
            shared.sim.network_sample(&settings)
        } else {
            crate::network::run_network_check(&shared.http, &settings).await
        };
        let now = Utc::now();
        shared.engine.lock().await.push_network_sample(now, sample).await;

        // Sleep in small slices so pause/settings changes are noticed quickly.
        let mut slept = 0u64;
        while slept < interval_ms {
            tokio::time::sleep(Duration::from_millis(250)).await;
            slept += 250;
            let p = shared.engine.lock().await.paused;
            if p {
                break;
            }
        }
    }
}
