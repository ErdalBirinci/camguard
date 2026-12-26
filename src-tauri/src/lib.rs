//! CamGuard — Intelligent Webcam Monitoring & Recovery.

pub mod camera;
pub mod commands;
pub mod controller;
pub mod correlation;
pub mod database;
pub mod logging;
pub mod meeting;
pub mod models;
pub mod monitoring;
pub mod network;
pub mod recovery;
pub mod reporting;
pub mod settings;
pub mod windows;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tokio::sync::Mutex;

use crate::monitoring::engine::Engine;
use crate::monitoring::runtime::RuntimeShared;
use crate::monitoring::sim::SimState;
use crate::settings::Settings;

pub struct AppState {
    pub engine: Arc<Mutex<Engine>>,
    pub sim: Arc<SimState>,
    pub exiting: AtomicBool,
    pub minimize_to_tray: AtomicBool,
    pub pause_item: CheckMenuItem<tauri::Wry>,
    pub data_dir: String,
    pub db_path: String,
    pub log_path: String,
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Only one CamGuard instance may run. A second launch focuses the existing window
    // and exits so two engines never share the camera, the tray icon or the database.
    let _instance_guard = match crate::windows::single_instance::acquire() {
        crate::windows::single_instance::AcquireOutcome::First(guard) => Some(guard),
        crate::windows::single_instance::AcquireOutcome::AlreadyRunning => {
            crate::windows::single_instance::focus_existing();
            return;
        }
        crate::windows::single_instance::AcquireOutcome::Unavailable => None,
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::list_cameras,
            commands::select_preferred_camera,
            commands::verify_camera_now,
            commands::set_meeting_mode,
            commands::set_paused,
            commands::restart_controller,
            commands::approve_recovery,
            commands::get_network_chart,
            commands::get_camera_event_chart,
            commands::get_incident_frequency,
            commands::list_events,
            commands::list_incidents,
            commands::get_incident,
            commands::acknowledge_incident,
            commands::export_data,
            commands::export_incident_report,
            commands::reveal_path,
            commands::run_speed_test,
            commands::get_os_events,
            commands::get_app_info,
            commands::simulate,
            commands::minimize_to_tray,
            commands::exit_app,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir_buf = match app.path().app_data_dir() {
                Ok(p) => p,
                Err(_) => std::path::PathBuf::from("."),
            };
            let data_dir = data_dir_buf.to_string_lossy().to_string();
            let db_path_buf = data_dir_buf.join("camguard.db");
            let log_path_buf = data_dir_buf.join("logs").join("camguard.log");
            crate::logging::init(log_path_buf.clone());
            crate::logging::write(
                "INFO",
                "app",
                &format!("CamGuard {} starting", env!("CARGO_PKG_VERSION")),
            );

            let default_export_dir = app
                .path()
                .document_dir()
                .map(|d| d.join("CamGuard Exports").to_string_lossy().to_string())
                .unwrap_or_else(|_| data_dir_buf.join("exports").to_string_lossy().to_string());

            let db = tauri::async_runtime::block_on(crate::database::Db::open(&db_path_buf))
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let mut settings: Settings = tauri::async_runtime::block_on(
                crate::database::repo::load_setting(&db.pool, "app_settings"),
            )
            .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
            .unwrap_or_default();
            let _ = settings.normalize(&default_export_dir);

            let is_elevated = crate::windows::system::is_elevated();
            let mut engine = tauri::async_runtime::block_on(Engine::new(
                db,
                settings.clone(),
                default_export_dir.clone(),
                is_elevated,
            ));
            let minimized_arg = std::env::args().any(|a| a == "--minimized");
            let start_minimized = settings.general.start_minimized || minimized_arg;
            if !settings.general.auto_start_monitoring {
                engine.paused = true;
                engine.refresh_camera_status(chrono::Utc::now());
            }
            let paused_init = engine.paused;
            if settings.general.start_controller_on_startup && !engine.paused {
                let exe = crate::controller::discover_executable(&settings);
                tauri::async_runtime::spawn(async move {
                    let result = tokio::task::spawn_blocking(move || {
                        crate::controller::start_controller(exe.as_deref())
                    })
                    .await;
                    match result {
                        Ok(Ok(())) => crate::log_info!("controller", "Insta360 Link Controller started at startup"),
                        Ok(Err(e)) => crate::log_warn!("controller", "Controller could not be started at startup: {e}"),
                        Err(e) => crate::log_warn!("controller", "Controller startup task failed: {e}"),
                    }
                });
            }
            let minimize_to_tray = settings.general.minimize_to_tray;
            let launch_on_startup = settings.general.launch_on_startup;

            let engine = Arc::new(Mutex::new(engine));
            let sim = Arc::new(SimState::new());
            let http = reqwest::Client::builder()
                .timeout(Duration::from_secs(4))
                .user_agent(format!("CamGuard/{}", env!("CARGO_PKG_VERSION")))
                .build()?;

            // Autostart registration reflects the stored setting.
            let autolaunch = app.autolaunch();
            let autostart_result = if launch_on_startup {
                autolaunch.enable()
            } else {
                autolaunch.disable()
            };
            if let Err(err) = autostart_result {
                crate::log_warn!("settings", "Autostart registration failed: {err}");
            }

            // System tray
            let pause_item = CheckMenuItem::with_id(
                app,
                "pause",
                if paused_init { "Resume Monitoring" } else { "Pause Monitoring" },
                true,
                paused_init,
                None::<&str>,
            )?;
            let show_item = MenuItem::with_id(app, "show", "Open CamGuard", true, None::<&str>)?;
            let exit_item = MenuItem::with_id(app, "exit", "Exit CamGuard", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&show_item, &pause_item, &sep, &exit_item])?;
            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "Application icon is missing"))?;
            TrayIconBuilder::with_id("main-tray")
                .icon(icon)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "pause" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let state = app_handle.state::<AppState>();
                            let target = {
                                let mut e = state.engine.lock().await;
                                let target = !e.paused;
                                e.set_paused(chrono::Utc::now(), target).await;
                                target
                            };
                            let _ = state.pause_item.set_checked(target);
                            let _ = state.pause_item.set_text(if target {
                                "Resume Monitoring"
                            } else {
                                "Pause Monitoring"
                            });
                        });
                    }
                    "exit" => {
                        let state = app.state::<AppState>();
                        state.exiting.store(true, Ordering::SeqCst);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            // Set the first tooltip after the icon is registered. A tooltip passed at
            // registration time stays as the accessible name prefix on Windows 11 and gets
            // combined with every later tooltip text, which duplicates the name for screen readers.
            if let Some(tray) = app.tray_by_id("main-tray") {
                let _ = tray.set_tooltip(Some("CamGuard — starting"));
            }

            app.manage(AppState {
                engine: engine.clone(),
                sim: sim.clone(),
                exiting: AtomicBool::new(false),
                minimize_to_tray: AtomicBool::new(minimize_to_tray),
                pause_item,
                data_dir,
                db_path: db_path_buf.to_string_lossy().to_string(),
                log_path: log_path_buf.to_string_lossy().to_string(),
            });

            // Device notifications (event driven camera arrival/removal)
            let (device_tx, device_rx) = std::sync::mpsc::channel();
            if let Err(err) = crate::windows::devices::spawn_device_watcher(device_tx) {
                crate::log_warn!("camera", "Device watcher thread could not start: {err}");
            }

            // Background runtime
            let shared = RuntimeShared {
                engine: engine.clone(),
                sim: sim.clone(),
                http,
            };
            tauri::async_runtime::spawn(crate::monitoring::runtime::run(
                shared.clone(),
                device_rx,
                handle.clone(),
            ));
            tauri::async_runtime::spawn(crate::monitoring::runtime::run_network(shared));

            if let Some(window) = app.get_webview_window("main") {
                if !start_minimized {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<AppState>();
                if state.exiting.load(Ordering::SeqCst) {
                    return;
                }
                if state.minimize_to_tray.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running CamGuard");
}
