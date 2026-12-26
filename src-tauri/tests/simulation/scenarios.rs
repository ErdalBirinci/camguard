//! The ten required simulation scenarios from the CamGuard specification.
//! Each scenario feeds mock observations into the real engine (state machine, correlation,
//! recovery, SQLite persistence) and checks the result.

use camguard_lib::camera::StreamResult;
use camguard_lib::database::repo;
use camguard_lib::models::{Classification, Status};
use camguard_lib::recovery::{ActionOutcome, RecoveryState, SystemAction};

use super::common::*;

#[tokio::test]
async fn network_loss_is_averaged_over_recent_cycles() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;
    e.push_network_sample(at(5), healthy_sample()).await;
    e.take_notifications();

    // One lost ping in one cycle: 12.5% in that cycle, but only 4.2% across the window.
    let mut bad = healthy_sample();
    bad.probes_sent = 8;
    bad.probes_lost = 1;
    bad.loss_pct = 12.5;
    e.push_network_sample(at(10), bad.clone()).await;
    let snap = e.snapshot(at(10));
    assert_eq!(snap.network.status, Status::Warning, "one lost ping must not be Critical");
    assert!(snap.network.diagnosis.contains("packet loss"));
    assert_eq!(
        count_notifications(&e.take_notifications(), "network_instability"),
        0,
        "a quality warning is shown in the UI and logged without a toast"
    );

    // The loss repeats in the next cycle: the window average is now above the Critical threshold.
    e.push_network_sample(at(15), bad).await;
    let snap = e.snapshot(at(15));
    assert_eq!(snap.network.status, Status::Critical);
    assert!(count_notifications(&e.take_notifications(), "network_instability") >= 1);
}

#[tokio::test]
async fn network_quality_needs_a_full_window_at_start() {
    let mut e = new_engine().await;
    let mut bad = healthy_sample();
    bad.probes_sent = 8;
    bad.probes_lost = 2;
    bad.loss_pct = 25.0;

    e.push_network_sample(at(0), bad.clone()).await;
    let snap = e.snapshot(at(0));
    assert_eq!(snap.network.status, Status::Warning);
    assert!(snap.network.diagnosis.contains("Waiting for the next measurement"));

    e.push_network_sample(at(5), bad.clone()).await;
    assert_eq!(e.snapshot(at(5)).network.status, Status::Warning, "window is not full yet");

    e.push_network_sample(at(10), bad).await;
    assert_eq!(e.snapshot(at(10)).network.status, Status::Critical);
}

#[tokio::test]
async fn scenario_01_normal_operation() {
    let mut e = new_engine().await;
    let now = at(0);
    normal_start(&mut e, now).await;

    let snap = e.snapshot(now);
    assert_eq!(snap.camera.status, Status::Healthy);
    assert_eq!(snap.camera.stream.state, "verified");
    assert_eq!(snap.camera.status_label, "Insta360 Link 2 (CamGuard Simulation) connected · stream verified");
    assert!(snap.camera.controller.installed);
    assert!(snap.camera.controller.running);
    assert_eq!(snap.network.status, Status::Healthy);
    assert!(!snap.meeting.active);
    assert!(snap.active_incident.is_none());
    assert_eq!(snap.recovery.state, "idle");
    assert_eq!(snap.camera.disconnects_today, 0);
}

#[tokio::test]
async fn scenario_02_network_instability_keeps_camera_independent() {
    let mut e = new_engine().await;
    e.push_network_sample(at(0), healthy_sample()).await;
    normal_start(&mut e, at(1)).await;

    // One bad cycle among healthy cycles is averaged away. Sustained instability fills the
    // three-sample window above the warning thresholds.
    e.push_network_sample(at(3), unstable_sample()).await;
    e.push_network_sample(at(4), unstable_sample()).await;
    let snap = e.snapshot(at(4));
    assert_eq!(snap.network.status, Status::Warning, "latency, jitter and loss above warning thresholds");
    assert!(snap.network.diagnosis.contains("latency"));
    assert!(snap.network.diagnosis.contains("packet loss"));
    assert_eq!(snap.camera.status, Status::Healthy, "camera monitoring is independent of the network");
    assert!(snap.active_incident.is_none(), "network warnings alone are not camera incidents");
    assert!(e.recent_events.iter().any(|ev| ev.message.contains("Network quality warning")));

    // Network recovers; the window needs two healthy cycles to drop the unstable ones.
    // The camera stays healthy throughout.
    e.push_network_sample(at(8), healthy_sample()).await;
    e.push_network_sample(at(9), healthy_sample()).await;
    let snap = e.snapshot(at(9));
    assert_eq!(snap.network.status, Status::Healthy);
    assert_eq!(snap.camera.status, Status::Healthy);
    assert!(e.recent_events.iter().any(|ev| ev.message.contains("stable again")));
}

#[tokio::test]
async fn scenario_03_camera_disconnection_records_incident_and_starts_recovery() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;

    // Windows reports a device removal notification.
    e.update_camera(at(1), vec![], true).await;
    let snap = e.snapshot(at(1));
    assert!(!snap.camera.present);
    assert_eq!(snap.camera.status, Status::Recovering);
    let active = snap.active_incident.clone().expect("incident must open on confirmed removal");
    assert_eq!(active.status, "open");
    assert_eq!(snap.recovery.state, "passive_wait");
    assert_eq!(snap.camera.disconnects_today, 1);
    assert!(snap.camera.last_disconnect_at.is_some());

    // A passive wait of 3 seconds elapses; the camera has not returned.
    e.tick(at(4)).await;
    assert_eq!(e.recovery.state, RecoveryState::Recheck);
    let attempts = repo::get_incident_attempts(&e.db.pool, &active.id).await;
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].level, 1);
    assert_eq!(attempts[0].action, "passive_reenumerate");
    assert_eq!(attempts[0].outcome, "not_found");

    // The incident is persisted and every linked event references it.
    let events = repo::get_incident_events(&e.db.pool, &active.id).await;
    assert!(events.iter().any(|ev| ev.message.contains("Camera disconnected")));
    assert!(events.iter().any(|ev| ev.message.contains("Windows reported a camera device removal event")));
    let notes = e.take_notifications();
    assert!(count_notifications(&notes, "camera_disconnected") >= 1);
}

#[tokio::test]
async fn scenario_04_network_and_camera_failure_correlated_as_association() {
    // Part A: OS removal event present. USB removal is the direct mechanism; network is associated only.
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;
    e.push_network_sample(at(2), outage_sample()).await;
    e.push_network_sample(at(5), outage_sample()).await;
    e.update_camera(at(6), vec![], true).await;

    let snap = e.snapshot(at(6));
    let inc = snap.active_incident.clone().expect("incident");
    assert_eq!(inc.classification, "USB_DEVICE_REMOVAL");
    assert!(inc.summary.contains("temporally associated"));
    assert!(inc.summary.contains("causation has not been established"));
    assert!(!inc.summary.to_lowercase().contains("confirmed cause"));

    let detail = camguard_lib::reporting::incident_detail(&e.db, &inc.id).await.expect("detail");
    let net = detail.factors.iter().find(|f| f.category == "NETWORK_INSTABILITY").unwrap();
    assert_eq!(net.role, "contributing");
    assert!(net.confidence >= 0.7);
    assert!(net.description.contains("causation has not been established"));
    let usb = detail.factors.iter().find(|f| f.category == "USB_DEVICE_REMOVAL").unwrap();
    assert_eq!(usb.role, "primary");
    let ctrl = detail.factors.iter().find(|f| f.category == "CONTROLLER_PROCESS_FAILURE").unwrap();
    assert_eq!(ctrl.role, "excluded", "controller stayed running");

    // Part B: no OS removal event captured. Network instability is then the leading evidence.
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;
    e.push_network_sample(at(2), outage_sample()).await;
    // Absence without a removal hint needs the debounce window (1.5 s).
    e.update_camera(at(6), vec![], false).await;
    assert!(e.incident.is_none(), "absence is not confirmed before the debounce window");
    e.update_camera(at(8), vec![], false).await;
    let snap = e.snapshot(at(8));
    let inc = snap.active_incident.clone().expect("incident after debounce");
    assert_eq!(inc.classification, "NETWORK_INSTABILITY");
    assert!(inc.summary.contains("Camera disconnection occurred during a period of network instability"));
    assert!(inc.summary.contains("causation has not been established"));
}

#[tokio::test]
async fn scenario_05_controller_crash_detected_and_recovered() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;

    // Controller process terminates unexpectedly, camera disappears two seconds later.
    e.update_processes(at(1), &[]).await;
    let snap = e.snapshot(at(1));
    assert!(!snap.camera.controller.running);
    assert_eq!(snap.camera.controller.status, Status::Warning);
    assert!(e.recent_events.iter().any(|ev| ev.message.contains("terminated unexpectedly")));
    assert!(count_notifications(&e.take_notifications(), "controller_failure") >= 1);

    // The camera disappears without an OS removal event; absence is confirmed after the debounce window.
    e.update_camera(at(3), vec![], false).await;
    e.update_camera(at(5), vec![], false).await;
    let inc_id = e.incident.as_ref().expect("incident").row.id.clone();
    assert_eq!(
        e.incident.as_ref().unwrap().row.classification,
        Classification::ControllerProcessFailure
    );

    // Advance past passive wait, re-check and Controller recovery delay (15 s after the incident).
    e.tick(at(20)).await;
    assert_eq!(e.recovery.state, RecoveryState::ControllerPending);
    let actions = e.take_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].action_name(), "controller_start", "controller was not running, so it is started");
    let attempt_id = actions[0].attempt_id();

    // Runtime reports that the Controller started successfully.
    e.apply_action_outcome(
        at(21),
        ActionOutcome {
            incident_id: Some(inc_id.clone()),
            attempt_id,
            action: "controller_start".into(),
            ok: true,
            detail: "Insta360 Link Controller was started.".into(),
        },
    )
    .await;
    assert_eq!(e.recovery.state, RecoveryState::VerifyingReturn);

    // Controller process appears and the camera returns.
    e.update_processes(at(22), &[controller_proc()]).await;
    e.update_camera(at(23), vec![simulated_device()], false).await;
    let snap = e.snapshot(at(23));
    assert!(snap.active_incident.is_none());
    assert!(snap.camera.present);
    assert!(snap.camera.controller.running);
    let closed = e.last_closed_incident.as_ref().expect("closed incident");
    assert!(matches!(closed.row.status.as_str(), "recovered" | "recovered_unverified"));
    assert_eq!(snap.recovery.state, "idle");
    assert!(snap.recovery.last_success_at.is_some());
    assert!(count_notifications(&e.take_notifications(), "camera_recovered") >= 1);

    let attempts = repo::get_incident_attempts(&e.db.pool, &inc_id).await;
    assert!(attempts.iter().any(|a| a.action == "controller_start" && a.outcome == "success"));
}

#[tokio::test]
async fn scenario_06_camera_returns_updates_status_and_records_success() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;
    e.update_camera(at(1), vec![], true).await;
    let inc_id = e.incident.as_ref().expect("incident").row.id.clone();
    e.tick(at(2)).await;

    // Camera returns during the passive wait window.
    e.update_camera(at(3), vec![simulated_device()], false).await;
    let snap = e.snapshot(at(3));
    assert!(snap.active_incident.is_none());
    assert_eq!(snap.camera.status, Status::Recovered, "device recovered, stream not yet verified");
    assert_eq!(snap.recovery.state, "idle");
    let closed_row = repo::get_incident_row(&e.db.pool, &inc_id).await.expect("row");
    assert_eq!(closed_row.status, "recovered_unverified");
    assert!(closed_row.closed_at.is_some());

    // A safe stream verification now succeeds and upgrades the incident to fully recovered.
    e.set_stream_result(at(5), StreamResult::Verified("A frame was delivered".into()))
        .await;
    let snap = e.snapshot(at(5));
    assert_eq!(snap.camera.status, Status::Healthy);
    assert_eq!(snap.camera.stream.state, "verified");
    let upgraded = repo::get_incident_row(&e.db.pool, &inc_id).await.expect("row");
    assert_eq!(upgraded.status, "recovered");
    assert!(e.recovery.last_success_at.is_some());
    assert_eq!(e.recovery.successes, 1);
}

#[tokio::test]
async fn scenario_07_meeting_protection_and_confirmation() {
    let mut e = new_engine_with(|s| {
        s.recovery.advanced_usb_recovery_allowed = true;
        s.recovery.meeting_safe_mode = true;
        s.recovery.controller_restart_allowed = true;
    })
    .await;
    e.is_elevated = true;
    normal_start(&mut e, at(0)).await;

    // User confirms a meeting; the camera is used by Teams.
    e.set_meeting_mode(at(1), true).await;
    assert!(e.meeting.active);
    assert_eq!(e.meeting.confidence, "confirmed");
    assert!(e.meeting.safe_mode);
    e.set_camera_usage(at(2), Some("Teams".into()));
    assert_eq!(e.snapshot(at(2)).camera.stream.state, "in_use");

    // Camera disappears while a session is active.
    e.update_camera(at(3), vec![], true).await;
    assert!(e.incident.is_some());

    // Advance to Controller recovery time: meeting-safe policy must skip the restart.
    e.tick(at(20)).await;
    let actions = e.take_actions();
    assert!(
        count_actions(&actions, "controller_restart") == 0,
        "controller restart must be skipped while the camera is in use during a meeting"
    );
    let inc_id = e.incident.as_ref().unwrap().row.id.clone();
    let attempts = repo::get_incident_attempts(&e.db.pool, &inc_id).await;
    assert!(attempts.iter().any(|a| a.outcome == "skipped" && a.detail.contains("Meeting-safe")));

    // Advanced recovery is allowed and CamGuard is elevated: it must wait for confirmation.
    assert_eq!(e.recovery.state, RecoveryState::AdvancedPending);
    let proposal = e.recovery.pending_proposal.clone().expect("proposal");
    assert_eq!(proposal.device_instance_id, camguard_lib::camera::mock::MOCK_INSTANCE_ID);
    assert!(proposal.reason.contains("selected camera device"));
    assert!(count_actions(&actions, "device_disable_enable") == 0, "no advanced action before approval");

    // Without approval nothing is executed.
    e.tick(at(40)).await;
    assert!(e.take_actions().is_empty());
    assert_eq!(e.recovery.state, RecoveryState::AdvancedPending);

    // User approves: only the selected camera device is toggled.
    let res = e.approve_recovery(at(41), &proposal.incident_id, true).await;
    assert!(res.ok, "{}", res.message);
    let actions = e.take_actions();
    assert_eq!(actions.len(), 1);
    match &actions[0] {
        SystemAction::ToggleDevice { instance_id, device_name, .. } => {
            assert_eq!(instance_id, &proposal.device_instance_id);
            assert_eq!(device_name, &proposal.device_name);
        }
        other => panic!("unexpected action: {other:?}"),
    }
    assert_eq!(e.recovery.state, RecoveryState::AdvancedExecuting);

    // The device reset succeeds; CamGuard verifies the camera return.
    e.apply_action_outcome(
        at(43),
        ActionOutcome {
            incident_id: Some(inc_id),
            attempt_id: actions[0].attempt_id(),
            action: "device_disable_enable".into(),
            ok: true,
            detail: "Insta360 Link 2 was disabled and re-enabled.".into(),
        },
    )
    .await;
    assert_eq!(e.recovery.state, RecoveryState::VerifyingReturn);
}

#[tokio::test]
async fn scenario_08_internet_unavailable_camera_monitoring_continues() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;

    // Internet goes down completely (gateway still reachable) for more than 10 seconds.
    e.push_network_sample(at(2), outage_sample()).await;
    e.push_network_sample(at(6), outage_sample()).await;
    e.push_network_sample(at(14), outage_sample()).await;
    let snap = e.snapshot(at(14));
    assert_eq!(snap.network.status, Status::Critical);
    assert_eq!(snap.network.internet_available, Some(false));
    assert_eq!(snap.network.gateway_reachable, Some(true));
    assert!(snap.network.diagnosis.contains("WAN"));
    assert_eq!(snap.camera.status, Status::Healthy, "camera watchdog is unaffected by the outage");

    // Camera failure during the outage is still detected, persisted and recovered.
    e.update_camera(at(16), vec![], true).await;
    assert!(e.snapshot(at(16)).active_incident.is_some());
    e.tick(at(31)).await;
    let actions = e.take_actions();
    assert_eq!(count_actions(&actions, "controller_restart"), 1, "recovery runs without internet");

    e.update_camera(at(33), vec![simulated_device()], false).await;
    let snap = e.snapshot(at(33));
    assert!(snap.active_incident.is_none());
    assert_eq!(snap.network.status, Status::Critical, "network monitoring reports the truth independently");

    // When the internet returns, the outage is recorded with its duration.
    e.push_network_sample(at(36), healthy_sample()).await;
    let snap = e.snapshot(at(36));
    assert_eq!(snap.network.status, Status::Healthy);
    assert_eq!(snap.network.outages_today, 1);
    assert!(snap.network.last_outage_duration_ms.unwrap_or(0) >= 34_000);
}

#[tokio::test]
async fn scenario_09_camera_busy_does_not_open_conflicting_session() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;
    e.last_verify_at = None;

    // Another application is using the camera (ConsentStore detection).
    e.set_camera_usage(at(1), Some("Teams".into()));
    let snap = e.snapshot(at(1));
    assert_eq!(snap.camera.stream.state, "in_use");
    assert_eq!(snap.camera.camera_in_use_by.as_deref(), Some("Teams"));
    assert_eq!(snap.camera.status, Status::Healthy, "device present and actively used by an app");
    assert!(
        e.wants_stream_verify(at(1)).is_none(),
        "CamGuard must not open a second capture session while another app uses the camera"
    );

    // Application releases the camera: verification becomes possible again.
    e.set_camera_usage(at(2), None);
    assert_eq!(e.snapshot(at(2)).camera.stream.state, "unknown");
    e.last_verify_at = None;
    assert!(e.wants_stream_verify(at(2)).is_some());

    // Meeting-safe policy: optional stream verification is skipped during a confirmed meeting.
    e.set_meeting_mode(at(3), true).await;
    assert!(e.wants_stream_verify(at(3)).is_none());
    e.set_meeting_mode(at(4), false).await;

    // Verification disabled by the user: CamGuard never reports Healthy without evidence.
    let mut e = new_engine_with(|s| s.camera.verification_enabled = false).await;
    e.update_camera(at(0), vec![simulated_device()], false).await;
    e.update_processes(at(0), &[controller_proc()]).await;
    e.set_camera_usage(at(0), None);
    let snap = e.snapshot(at(0));
    assert_eq!(snap.camera.stream.state, "unverified", "never report healthy without verification evidence");
    assert_eq!(snap.camera.status, Status::Unverified);
    assert!(e.wants_stream_verify(at(0)).is_none());
}

#[tokio::test]
async fn scenario_10_recovery_failure_stops_after_limit_and_notifies() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;
    e.take_notifications();

    e.update_camera(at(1), vec![], true).await;
    let inc_id = e.incident.as_ref().expect("incident").row.id.clone();
    e.tick(at(16)).await; // passive wait (3 s), re-check (to 8 s), Controller restart (15 s)
    assert_eq!(e.recovery.state, RecoveryState::ControllerPending);
    let actions = e.take_actions();
    assert_eq!(count_actions(&actions, "controller_restart"), 1);
    assert_eq!(actions[0].action_name(), "controller_restart");

    // Controller restart fails.
    e.apply_action_outcome(
        at(17),
        ActionOutcome {
            incident_id: Some(inc_id.clone()),
            attempt_id: actions[0].attempt_id(),
            action: "controller_restart".into(),
            ok: false,
            detail: "Controller did not respond to termination.".into(),
        },
    )
    .await;
    assert_eq!(e.recovery.state, RecoveryState::Cooldown);
    assert_eq!(e.incident.as_ref().unwrap().row.status, "unresolved");

    let attempts = repo::get_incident_attempts(&e.db.pool, &inc_id).await;
    assert_eq!(attempts.len(), 3, "passive, re-check and controller restart = maximum 3 attempts");
    assert_eq!(attempts[0].outcome, "not_found");
    assert_eq!(attempts[1].outcome, "not_found");
    assert_eq!(attempts[2].outcome, "failed");

    let notes = e.take_notifications();
    assert!(count_notifications(&notes, "recovery_unsuccessful") >= 1, "the user is notified");

    // Cooldown expires: one further bounded cycle is allowed (retry protection).
    e.tick(at(80)).await;
    assert_eq!(e.recovery.state, RecoveryState::PassiveWait);
    assert_eq!(e.recovery.attempts_this_cycle, 0);

    e.tick(at(100)).await;
    assert_eq!(e.recovery.state, RecoveryState::ControllerPending);
    let actions = e.take_actions();
    assert_eq!(count_actions(&actions, "controller_restart"), 1);
    e.apply_action_outcome(
        at(101),
        ActionOutcome {
            incident_id: Some(inc_id.clone()),
            attempt_id: actions[0].attempt_id(),
            action: "controller_restart".into(),
            ok: false,
            detail: "Controller did not respond to termination.".into(),
        },
    )
    .await;

    // Second cooldown is longer (exponential backoff: 60 s × 2^cycles).
    let cooldown_until = e.recovery.cooldown_until.expect("cooldown");
    let first_cooldown = 60;
    assert!(cooldown_until - at(101) > chrono::Duration::seconds(first_cooldown));
    assert_eq!((cooldown_until - at(101)).num_seconds(), 240);

    // After the second cooldown CamGuard stops automatic attempts and requires manual action.
    e.tick(at(350)).await;
    assert_eq!(e.recovery.state, RecoveryState::ManualRequired);
    assert_eq!(e.incident.as_ref().unwrap().row.status, "manual_required");
    assert!(e.take_actions().is_empty(), "no further automatic actions after the limit");
    e.tick(at(600)).await;
    assert!(e.take_actions().is_empty());
    assert_eq!(e.recovery.state, RecoveryState::ManualRequired);

    // Every attempt is persisted.
    let attempts = repo::get_incident_attempts(&e.db.pool, &inc_id).await;
    assert_eq!(attempts.len(), 6);
}

#[tokio::test]
async fn advanced_recovery_requires_administrator_privileges() {
    // Advanced recovery allowed, but Controller restart is not permitted and CamGuard is not elevated.
    let mut e = new_engine_with(|s| {
        s.recovery.advanced_usb_recovery_allowed = true;
        s.recovery.controller_restart_allowed = false;
    })
    .await;
    assert!(!e.is_elevated);
    normal_start(&mut e, at(0)).await;
    e.update_camera(at(1), vec![], true).await;
    let inc_id = e.incident.as_ref().unwrap().row.id.clone();
    e.tick(at(16)).await;

    assert!(e.take_actions().is_empty(), "no Controller action without permission");
    assert!(e.recovery.pending_proposal.is_none(), "no proposal without administrator rights");
    assert_eq!(e.recovery.state, RecoveryState::Cooldown);
    let attempts = repo::get_incident_attempts(&e.db.pool, &inc_id).await;
    assert!(attempts
        .iter()
        .any(|a| a.action == "device_disable_enable" && a.outcome == "skipped" && a.detail.contains("Administrator")));
    let notes = e.take_notifications();
    assert!(count_notifications(&notes, "recovery_unsuccessful") >= 1);
}

#[tokio::test]
async fn capture_failure_with_device_present_is_classified_and_recovered() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;

    // Two consecutive verification failures open a capture-failure incident.
    e.set_stream_result(at(5), StreamResult::Failed("No frame was delivered by the camera".into()))
        .await;
    assert!(e.incident.is_none(), "a single failure is not yet an incident");
    e.set_stream_result(at(10), StreamResult::Failed("No frame was delivered by the camera".into()))
        .await;
    let snap = e.snapshot(at(10));
    let inc = snap.active_incident.clone().expect("capture incident");
    assert_eq!(inc.classification, "VIDEO_CAPTURE_FAILURE");
    assert_eq!(snap.camera.status, Status::Critical);
    assert!(e.snapshot(at(10)).camera.present);

    // Stream verification succeeds again: camera is healthy and the incident closes.
    e.set_stream_result(at(15), StreamResult::Verified("A frame was delivered".into()))
        .await;
    let snap = e.snapshot(at(15));
    assert_eq!(snap.camera.status, Status::Healthy);
    assert!(snap.active_incident.is_none());
    let closed = e.last_closed_incident.as_ref().unwrap();
    assert_eq!(closed.row.status, "recovered");
}

#[tokio::test]
async fn controller_not_running_evidence_survives_controller_start() {
    let mut e = new_engine().await;
    // Camera present and verified, but the Controller has never been running (no crash event).
    e.update_camera(at(0), vec![simulated_device()], false).await;
    e.update_processes(at(0), &[]).await;
    e.set_camera_usage(at(0), None);
    e.set_stream_result(at(0), StreamResult::Verified("A frame was delivered".into()))
        .await;

    // The camera disappears without an OS removal event; absence is confirmed after the debounce.
    e.update_camera(at(1), vec![], false).await;
    e.update_camera(at(3), vec![], false).await;
    let inc_id = e.incident.as_ref().expect("incident").row.id.clone();
    assert_eq!(
        e.incident.as_ref().unwrap().row.classification,
        Classification::ControllerProcessFailure,
        "Controller not running during the incident is the leading evidence"
    );

    // Automatic recovery starts the Controller; the camera returns.
    e.tick(at(19)).await;
    let actions = e.take_actions();
    assert_eq!(count_actions(&actions, "controller_start"), 1);
    e.apply_action_outcome(
        at(20),
        ActionOutcome {
            incident_id: Some(inc_id.clone()),
            attempt_id: actions[0].attempt_id(),
            action: "controller_start".into(),
            ok: true,
            detail: "Insta360 Link Controller was started.".into(),
        },
    )
    .await;
    e.update_processes(at(21), &[controller_proc()]).await;
    e.update_camera(at(22), vec![simulated_device()], false).await;
    assert!(e.incident.is_none(), "incident closes when the camera returns");

    // The Controller is running again now, but the closed incident still records that it was
    // not running during the failure.
    let row = repo::get_incident_row(&e.db.pool, &inc_id).await.expect("row");
    assert_eq!(row.classification, Classification::ControllerProcessFailure);
    assert!(row.summary.contains("not running when the camera disconnected"));
    assert_eq!(e.snapshot(at(22)).camera.controller.restarts_today, 1);
}

#[tokio::test]
async fn controller_is_not_restarted_while_camera_in_use_without_meeting() {
    let mut e = new_engine().await;
    normal_start(&mut e, at(0)).await;
    // Teams uses the camera, but no meeting is confirmed or detected.
    e.set_camera_usage(at(2), Some("Teams".into()));
    e.update_camera(at(3), vec![], true).await;
    let inc_id = e.incident.as_ref().expect("incident").row.id.clone();

    e.tick(at(18)).await;
    let actions = e.take_actions();
    assert!(
        count_actions(&actions, "controller_restart") == 0,
        "an active camera user must not lose its Controller without a meeting"
    );
    let attempts = repo::get_incident_attempts(&e.db.pool, &inc_id).await;
    assert!(attempts
        .iter()
        .any(|a| a.outcome == "skipped" && a.detail.contains("Camera-in-use policy")));
}
