#![allow(dead_code)]

use camguard_lib::camera::{EnumeratedCamera, StreamResult};
use camguard_lib::controller::ControllerRuntime;
use camguard_lib::database::Db;
use camguard_lib::models::*;
use camguard_lib::monitoring::engine::{Engine, PendingNotification};
use camguard_lib::monitoring::sim::simulated_camera;
use camguard_lib::recovery::SystemAction;
use camguard_lib::settings::Settings;
use chrono::{DateTime, Duration, TimeZone, Utc};

/// Fixed reference time used by all scenario tests.
pub fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 25, 10, 30, 0).unwrap()
}

pub fn at(secs: i64) -> DateTime<Utc> {
    t0() + Duration::seconds(secs)
}

pub async fn new_engine() -> Engine {
    new_engine_with(|_| {}).await
}

pub async fn new_engine_with(mutator: impl FnOnce(&mut Settings)) -> Engine {
    let db = Db::open_memory().await.expect("in-memory database");
    let mut settings = Settings::default();
    settings.logging.export_directory = std::env::temp_dir()
        .join("camguard-test-exports")
        .to_string_lossy()
        .to_string();
    mutator(&mut settings);
    let export_dir = settings.logging.export_directory.clone();
    let mut engine = Engine::new(db, settings, export_dir, false).await;
    // Deterministic controller identity; the host machine's registry is not used in tests.
    engine.controller = ControllerRuntime::new(Some("C:\\CamGuardTest\\Insta360 Link Controller.exe".into()));
    engine
}

pub fn simulated_device() -> EnumeratedCamera {
    simulated_camera()
}

pub fn controller_proc() -> ProcInfo {
    ProcInfo {
        name: "Insta360 Link Controller.exe".into(),
        exe: Some("C:\\CamGuardTest\\Insta360 Link Controller.exe".into()),
        pid: 4242,
    }
}

pub fn proc_named(name: &str) -> ProcInfo {
    ProcInfo {
        name: name.into(),
        exe: None,
        pid: 1000,
    }
}

/// Bring the engine into the normal operating state: camera present and verified,
/// controller running, network healthy and not in use by any application.
pub async fn normal_start(engine: &mut Engine, now: DateTime<Utc>) {
    engine.update_camera(now, vec![simulated_device()], false).await;
    engine.update_processes(now, &[controller_proc()]).await;
    engine.set_camera_usage(now, None);
    engine
        .set_stream_result(now, StreamResult::Verified("A frame was delivered".into()))
        .await;
    engine.push_network_sample(now, healthy_sample()).await;
}

pub fn healthy_sample() -> NetworkSample {
    NetworkSample {
        interface_name: Some("Wi-Fi (test)".into()),
        interface_description: Some("Simulated adapter".into()),
        interface_type: "wifi".into(),
        gateway: Some("192.168.10.1".into()),
        gateway_ok: true,
        internet_ok: true,
        dns_ok: true,
        https_ok: true,
        icmp_blocked: false,
        latency_ms: Some(22.0),
        latency_min_ms: Some(20.0),
        latency_max_ms: Some(24.0),
        jitter_ms: Some(3.0),
        loss_pct: 0.0,
        dns_ms: Some(14.0),
        https_ms: Some(110.0),
        tcp_ms: Some(28.0),
        probes_sent: 4,
        probes_lost: 0,
        https_target: Some("https://cp.cloudflare.com/generate_204".into()),
        dns_target: "cloudflare.com".into(),
    }
}

pub fn unstable_sample() -> NetworkSample {
    NetworkSample {
        latency_ms: Some(180.0),
        jitter_ms: Some(45.0),
        loss_pct: 4.0,
        probes_sent: 4,
        probes_lost: 1,
        ..healthy_sample()
    }
}

pub fn outage_sample() -> NetworkSample {
    NetworkSample {
        internet_ok: false,
        dns_ok: false,
        https_ok: false,
        latency_ms: None,
        latency_min_ms: None,
        latency_max_ms: None,
        jitter_ms: None,
        loss_pct: 100.0,
        dns_ms: None,
        https_ms: None,
        tcp_ms: None,
        probes_lost: 4,
        ..healthy_sample()
    }
}

pub fn gateway_down_sample() -> NetworkSample {
    NetworkSample {
        gateway_ok: false,
        ..outage_sample()
    }
}

pub fn count_notifications(notes: &[PendingNotification], kind: &str) -> usize {
    notes.iter().filter(|n| n.kind == kind).count()
}

pub fn count_actions(actions: &[SystemAction], name: &str) -> usize {
    actions.iter().filter(|a| a.action_name() == name).count()
}
