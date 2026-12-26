//! Tauri command handlers exposed to the React frontend.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use chrono::{Datelike, Duration as ChronoDuration, Timelike, Utc};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::models::*;
use crate::reporting;
use crate::settings::Settings;

use super::AppState;

#[tauri::command]
pub async fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    let e = state.engine.lock().await;
    Ok(e.snapshot(Utc::now()))
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let e = state.engine.lock().await;
    Ok(e.settings.clone())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let now = Utc::now();
    let saved = {
        let mut e = state.engine.lock().await;
        e.update_settings(now, settings).await?
    };
    apply_settings_side_effects(&app, &state, &saved);
    Ok(saved)
}

/// Effects outside the engine that must follow every settings change (save or reset).
fn apply_settings_side_effects(app: &AppHandle, state: &State<'_, AppState>, saved: &Settings) {
    let autolaunch = app.autolaunch();
    let result = if saved.general.launch_on_startup {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    if let Err(err) = result {
        crate::log_warn!("settings", "Autostart registration failed: {err}");
    }
    state
        .minimize_to_tray
        .store(saved.general.minimize_to_tray, Ordering::SeqCst);
}

#[tauri::command]
pub async fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> Result<Settings, String> {
    let default_export = {
        let e = state.engine.lock().await;
        e.default_export_dir.clone()
    };
    let mut defaults = Settings::default();
    defaults.logging.export_directory = default_export;
    let saved = {
        let mut e = state.engine.lock().await;
        e.update_settings(Utc::now(), defaults).await?
    };
    apply_settings_side_effects(&app, &state, &saved);
    Ok(saved)
}

#[tauri::command]
pub async fn list_cameras(state: State<'_, AppState>) -> Result<Vec<CameraDevice>, String> {
    let e = state.engine.lock().await;
    Ok(e.snapshot(Utc::now()).camera.devices)
}

#[tauri::command]
pub async fn select_preferred_camera(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<ActionResult, String> {
    let mut e = state.engine.lock().await;
    Ok(e.select_preferred_camera(Utc::now(), &instance_id).await)
}

#[tauri::command]
pub async fn verify_camera_now(state: State<'_, AppState>) -> Result<ActionResult, String> {
    let mut e = state.engine.lock().await;
    if !e.camera_present {
        return Ok(ActionResult::err("The camera is not present."));
    }
    if !e.settings.camera.verification_enabled {
        return Ok(ActionResult::err(
            "Stream verification is disabled in Settings → Camera.",
        ));
    }
    if let Some(app) = &e.camera_in_use_by {
        return Ok(ActionResult::err(format!(
            "The camera is in use by {app}. CamGuard will not open a conflicting capture session."
        )));
    }
    if e.meeting.safe_mode {
        return Ok(ActionResult::err(
            "A meeting is in progress. Stream verification is skipped to protect the active session.",
        ));
    }
    e.last_verify_at = None;
    Ok(ActionResult::ok("Stream verification scheduled."))
}

#[tauri::command]
pub async fn set_meeting_mode(
    state: State<'_, AppState>,
    active: bool,
) -> Result<ActionResult, String> {
    let mut e = state.engine.lock().await;
    e.set_meeting_mode(Utc::now(), active).await;
    Ok(ActionResult::ok(if active {
        "Meeting mode enabled."
    } else {
        "Meeting mode disabled."
    }))
}

#[tauri::command]
pub async fn set_paused(state: State<'_, AppState>, paused: bool) -> Result<ActionResult, String> {
    {
        let mut e = state.engine.lock().await;
        e.set_paused(Utc::now(), paused).await;
    }
    let _ = state.pause_item.set_checked(paused);
    let _ = state.pause_item.set_text(if paused {
        "Resume Monitoring"
    } else {
        "Pause Monitoring"
    });
    Ok(ActionResult::ok(if paused {
        "Monitoring paused."
    } else {
        "Monitoring resumed."
    }))
}

#[tauri::command]
pub async fn restart_controller(state: State<'_, AppState>) -> Result<ActionResult, String> {
    let mut e = state.engine.lock().await;
    Ok(e.manual_restart_controller(Utc::now()).await)
}

#[tauri::command]
pub async fn approve_recovery(
    state: State<'_, AppState>,
    incident_id: String,
    approve: bool,
) -> Result<ActionResult, String> {
    let mut e = state.engine.lock().await;
    Ok(e.approve_recovery(Utc::now(), &incident_id, approve).await)
}

#[tauri::command]
pub async fn get_network_chart(
    state: State<'_, AppState>,
    minutes: i64,
) -> Result<Vec<NetworkPoint>, String> {
    let pool = {
        let e = state.engine.lock().await;
        e.db.pool.clone()
    };
    Ok(crate::database::repo::network_chart(&pool, minutes).await)
}

#[tauri::command]
pub async fn get_camera_event_chart(
    state: State<'_, AppState>,
    hours: u32,
) -> Result<Vec<CameraEventBucket>, String> {
    let hours = hours.clamp(1, 72);
    let pool = {
        let e = state.engine.lock().await;
        e.db.pool.clone()
    };
    let now = Utc::now();
    let marks = crate::database::repo::event_kinds_since(&pool, now - ChronoDuration::hours(hours as i64 + 1)).await;
    let mut map: HashMap<String, (i64, i64)> = HashMap::new();
    for (ts, kind) in marks {
        let key = ts.format("%Y-%m-%dT%H").to_string();
        let entry = map.entry(key).or_insert((0, 0));
        match kind.as_str() {
            "camera_disconnect" | "stream_failed" => entry.0 += 1,
            "camera_recovered" => entry.1 += 1,
            _ => {}
        }
    }
    let current_hour = now
        .with_minute(0)
        .and_then(|t| t.with_second(0))
        .and_then(|t| t.with_nanosecond(0))
        .unwrap_or(now);
    let mut out = Vec::new();
    for i in (0..hours as i64).rev() {
        let t = current_hour - ChronoDuration::hours(i);
        let key = t.format("%Y-%m-%dT%H").to_string();
        let (disconnects, recoveries) = map.get(&key).cloned().unwrap_or((0, 0));
        let label = if hours > 24 {
            t.format("%d %H:00").to_string()
        } else {
            t.format("%H:00").to_string()
        };
        out.push(CameraEventBucket {
            label,
            disconnects,
            recoveries,
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn get_incident_frequency(
    state: State<'_, AppState>,
    days: i64,
) -> Result<Vec<FrequencyBucket>, String> {
    let days = days.clamp(1, 90);
    let pool = {
        let e = state.engine.lock().await;
        e.db.pool.clone()
    };
    let dates = crate::database::repo::incident_dates(&pool, days).await;
    let mut map: HashMap<String, i64> = HashMap::new();
    for d in dates {
        let key = d.format("%Y-%m-%d").to_string();
        *map.entry(key).or_insert(0) += 1;
    }
    let today = Utc::now().date_naive();
    let mut out = Vec::new();
    for i in (0..days).rev() {
        let day = today - ChronoDuration::days(i);
        let key = day.format("%Y-%m-%d").to_string();
        let label = if days <= 7 {
            day.format("%a").to_string()
        } else {
            format!("{:02}-{:02}", day.month(), day.day())
        };
        out.push(FrequencyBucket {
            label,
            count: map.get(&key).cloned().unwrap_or(0),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn list_events(
    state: State<'_, AppState>,
    filter: EventFilter,
) -> Result<Vec<EventItem>, String> {
    let pool = {
        let e = state.engine.lock().await;
        e.db.pool.clone()
    };
    Ok(crate::database::repo::list_events(&pool, &filter).await)
}

#[tauri::command]
pub async fn list_incidents(
    state: State<'_, AppState>,
    filter: IncidentFilter,
) -> Result<Vec<IncidentSummary>, String> {
    let pool = {
        let e = state.engine.lock().await;
        e.db.pool.clone()
    };
    Ok(crate::database::repo::list_incidents(&pool, &filter).await)
}

#[tauri::command]
pub async fn get_incident(
    state: State<'_, AppState>,
    id: String,
) -> Result<IncidentDetail, String> {
    let db = {
        let e = state.engine.lock().await;
        e.db.clone()
    };
    reporting::incident_detail(&db, &id)
        .await
        .ok_or_else(|| "Incident was not found.".to_string())
}

#[tauri::command]
pub async fn acknowledge_incident(
    state: State<'_, AppState>,
    id: String,
) -> Result<ActionResult, String> {
    let (db, mut recent) = {
        let e = state.engine.lock().await;
        (e.db.clone(), e.recent_incidents.clone())
    };
    crate::database::repo::acknowledge_incident(&db.pool, &id).await?;
    if let Some(item) = recent.iter_mut().find(|i| i.id == id) {
        item.acknowledged = true;
    }
    {
        let mut e = state.engine.lock().await;
        e.recent_incidents = recent;
    }
    Ok(ActionResult::ok("Incident acknowledged."))
}

#[tauri::command]
pub async fn export_data(
    state: State<'_, AppState>,
    format: String,
    kind: String,
) -> Result<ExportResult, String> {
    let (db, settings) = {
        let e = state.engine.lock().await;
        (e.db.clone(), e.settings.clone())
    };
    let now = Utc::now();
    let dir = settings.logging.export_directory.clone();
    if format == "report" {
        return Ok(reporting::export_diagnostic_report(&db, &settings, &dir, now).await);
    }
    Ok(reporting::export_data(&db, &dir, &format, &kind, now).await)
}

#[tauri::command]
pub async fn export_incident_report(
    state: State<'_, AppState>,
    id: String,
) -> Result<ExportResult, String> {
    let (db, settings) = {
        let e = state.engine.lock().await;
        (e.db.clone(), e.settings.clone())
    };
    Ok(reporting::export_incident_report(&db, &settings.logging.export_directory, &id, Utc::now()).await)
}

#[tauri::command]
pub async fn reveal_path(path: String) -> Result<ActionResult, String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Ok(ActionResult::err("Path does not exist."));
    }
    let result = if p.is_file() {
        // explorer expects /select,"path" — quote the path so spaces work.
        std::process::Command::new("explorer")
            .arg(format!("/select,\"{}\"", p.display()))
            .spawn()
    } else {
        std::process::Command::new("explorer").arg(p).spawn()
    };
    match result {
        Ok(_) => Ok(ActionResult::ok("Opened in File Explorer.")),
        Err(e) => Ok(ActionResult::err(format!("Could not open File Explorer: {e}"))),
    }
}

#[tauri::command]
pub async fn run_speed_test(state: State<'_, AppState>) -> Result<SpeedTestResult, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent(format!("CamGuard/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let result = crate::network::speed_test(&client).await;
    {
        let mut e = state.engine.lock().await;
        e.set_speed_test_result(Utc::now(), result.download_mbps);
    }
    Ok(result)
}

#[tauri::command]
pub async fn get_os_events(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<OsEventInfo>, String> {
    let e = state.engine.lock().await;
    let mut events = e.os_events();
    events.truncate(limit.unwrap_or(50).clamp(1, 200) as usize);
    Ok(events)
}

#[tauri::command]
pub async fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let is_elevated = {
        let e = state.engine.lock().await;
        e.is_elevated
    };
    Ok(AppInfo {
        name: "CamGuard".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        subtitle: "Intelligent Webcam Monitoring & Recovery".into(),
        tauri_version: "2".into(),
        os: "Windows 10 / 11".into(),
        arch: std::env::consts::ARCH.into(),
        data_dir: state.data_dir.clone(),
        db_path: state.db_path.clone(),
        log_path: state.log_path.clone(),
        is_elevated,
    })
}

#[tauri::command]
pub async fn simulate(state: State<'_, AppState>, action: String) -> Result<ActionResult, String> {
    let simulation = {
        let e = state.engine.lock().await;
        e.settings.simulation_mode
    };
    if !simulation {
        return Ok(ActionResult::err(
            "Simulation Mode is off. Enable it in Settings → Advanced to use demo actions.",
        ));
    }
    match state.sim.apply(&action) {
        Ok(msg) => Ok(ActionResult::ok(msg)),
        Err(e) => Ok(ActionResult::err(e)),
    }
}

#[tauri::command]
pub async fn minimize_to_tray(app: AppHandle) -> Result<ActionResult, String> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    Ok(ActionResult::ok("CamGuard is running in the system tray."))
}

#[tauri::command]
pub async fn exit_app(app: AppHandle, state: State<'_, AppState>) -> Result<ActionResult, String> {
    state.exiting.store(true, Ordering::SeqCst);
    app.exit(0);
    Ok(ActionResult::ok("Exiting CamGuard."))
}
