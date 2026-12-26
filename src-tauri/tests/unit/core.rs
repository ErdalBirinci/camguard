//! Unit-level checks for settings validation, classification mapping and export helpers.

use camguard_lib::camera::{is_insta360, names_match};
use camguard_lib::models::{incident_status_label, Classification, NetworkThresholds, Status};
use camguard_lib::settings::Settings;

#[test]
fn settings_are_clamped_to_safe_ranges() {
    let mut s = Settings::default();
    s.camera.poll_interval_ms = 10;
    s.camera.verification_interval_ms = 999_999;
    s.network.interval_ms = 1;
    s.network.thresholds.latency_warn_ms = 400.0;
    s.network.thresholds.latency_crit_ms = 100.0; // lower than warning -> raised above warning
    s.network.thresholds.loss_warn_pct = -5.0;
    s.network.thresholds.outage_crit_seconds = 1.0; // must stay above warn
    s.recovery.max_retries = 99;
    s.recovery.cooldown_seconds = 0;
    s.logging.retention_days = 0;
    s.logging.export_directory = "   ".into();
    s.notifications.dedup_seconds = 1;
    s.normalize("C:\\Exports").unwrap();

    assert_eq!(s.camera.poll_interval_ms, 1000);
    assert_eq!(s.camera.verification_interval_ms, 60_000);
    assert_eq!(s.network.interval_ms, 2000);
    assert_eq!(s.network.thresholds.latency_warn_ms, 400.0);
    assert!(s.network.thresholds.latency_crit_ms > s.network.thresholds.latency_warn_ms);
    assert_eq!(s.network.thresholds.loss_warn_pct, 0.1);
    assert!(s.network.thresholds.outage_crit_seconds > s.network.thresholds.outage_warn_seconds);
    assert_eq!(s.recovery.max_retries, 5);
    assert_eq!(s.recovery.cooldown_seconds, 10);
    assert_eq!(s.logging.retention_days, 1);
    assert_eq!(s.logging.export_directory, "C:\\Exports");
    assert_eq!(s.notifications.dedup_seconds, 10);
}

#[test]
fn custom_endpoint_must_be_https() {
    let mut s = Settings::default();
    s.network.custom_https_url = Some("http://example.com/health".into());
    let err = s.normalize("C:\\Exports").unwrap_err();
    assert!(err.contains("https://"));
}

#[test]
fn at_least_one_network_target_remains_enabled() {
    let mut s = Settings::default();
    s.network.use_cloudflare = false;
    s.network.use_google = false;
    s.normalize("C:\\Exports").unwrap();
    assert!(s.network.use_cloudflare, "CamGuard must always have a target to check");
}

#[test]
fn default_thresholds_match_specification() {
    let t = NetworkThresholds::default();
    assert_eq!(t.latency_warn_ms, 100.0);
    assert_eq!(t.latency_crit_ms, 250.0);
    assert_eq!(t.loss_warn_pct, 2.0);
    assert_eq!(t.loss_crit_pct, 5.0);
    assert_eq!(t.jitter_warn_ms, 30.0);
    assert_eq!(t.jitter_crit_ms, 60.0);
    assert_eq!(t.outage_warn_seconds, 3.0);
    assert_eq!(t.outage_crit_seconds, 10.0);
}

#[test]
fn insta360_identification_uses_name_manufacturer_and_id() {
    assert!(is_insta360("Insta360 Link 2", None, "USB\\VID_0001"));
    assert!(is_insta360("Camera", Some("Insta360"), "USB\\VID_0001"));
    assert!(is_insta360("USB Camera", None, "USB\\VID_2E04&PID_0001\\INSTA360"));
    assert!(!is_insta360("Logitech BRIO", Some("Logitech"), "USB\\VID_046D&PID_085E"));
    assert!(names_match("Insta360 Link 2", "Insta360 Link 2 (UVC)"));
    assert!(!names_match("Insta360 Link 2", "HD Webcam"));
}

#[test]
fn public_status_vocabulary_is_complete() {
    let expected = [
        "healthy",
        "monitoring",
        "warning",
        "critical",
        "disconnected",
        "recovering",
        "recovered",
        "unverified",
        "unknown",
    ];
    let actual = [
        Status::Healthy.as_str(),
        Status::Monitoring.as_str(),
        Status::Warning.as_str(),
        Status::Critical.as_str(),
        Status::Disconnected.as_str(),
        Status::Recovering.as_str(),
        Status::Recovered.as_str(),
        Status::Unverified.as_str(),
        Status::Unknown.as_str(),
    ];
    assert_eq!(expected, actual);
}

#[test]
fn diagnostic_categories_match_specification() {
    let all = [
        Classification::NetworkInstability,
        Classification::UsbDeviceRemoval,
        Classification::CameraDriverFailure,
        Classification::ControllerProcessFailure,
        Classification::VideoCaptureFailure,
        Classification::ConferencingApplicationIssue,
        Classification::SystemResourcePressure,
        Classification::UnknownFailure,
    ];
    assert_eq!(all.len(), 8);
    for c in all {
        assert_eq!(Classification::from_str(c.as_str()), c);
        assert!(!c.label().is_empty());
    }
    assert_eq!(incident_status_label("recovered_unverified"), "Recovered · stream unverified");
}
