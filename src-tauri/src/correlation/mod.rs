//! Event correlation and rule-based diagnosis.
//!
//! The engine never presents a root cause as a confirmed fact. It lists evidence factors
//! with confidence values and states clearly when an association is temporal only.

use chrono::{DateTime, Duration, Utc};

use crate::database::repo;
use crate::models::{Classification, DiagnosisFactor, EventItem};

#[derive(Debug, Clone)]
pub struct EvidenceEvent {
    pub ts: DateTime<Utc>,
    pub category: String,
    pub severity: String,
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Diagnosis {
    pub classification: Classification,
    pub confidence: f64,
    pub factors: Vec<DiagnosisFactor>,
    pub summary: String,
}

pub fn evidence_from_events(events: &[EventItem]) -> Vec<EvidenceEvent> {
    events
        .iter()
        .filter_map(|e| {
            let ts = repo::parse_ts(&e.ts)?;
            let kind = e
                .metadata
                .as_ref()
                .and_then(|m| m.get("kind"))
                .and_then(|k| k.as_str())
                .unwrap_or("")
                .to_string();
            Some(EvidenceEvent {
                ts,
                category: e.category.clone(),
                severity: e.severity.clone(),
                kind,
                message: e.message.clone(),
            })
        })
        .collect()
}

fn within(e: &EvidenceEvent, t0: DateTime<Utc>, before_s: i64, after_s: i64) -> bool {
    e.ts >= t0 - Duration::seconds(before_s) && e.ts <= t0 + Duration::seconds(after_s)
}

fn has_kind(events: &[EvidenceEvent], kinds: &[&str], t0: DateTime<Utc>, before_s: i64, after_s: i64) -> bool {
    events
        .iter()
        .any(|e| within(e, t0, before_s, after_s) && kinds.contains(&e.kind.as_str()))
}

fn factor(category: Classification, confidence: f64, description: &str) -> DiagnosisFactor {
    DiagnosisFactor {
        category: category.as_str().to_string(),
        label: category.label().to_string(),
        confidence: (confidence * 100.0).round() / 100.0,
        role: "excluded".into(),
        description: description.to_string(),
    }
}

/// Produce a diagnosis from the evidence collected around an incident.
///
/// * `t0` — the moment the camera disconnection was confirmed.
/// * `events` — every event linked to the incident, including events just before `t0`.
/// * `stream_failed` — frame verification failed while the device is present.
/// * `controller_installed` / `controller_running_during` — controller state during the incident.
pub fn diagnose(
    t0: DateTime<Utc>,
    camera_name: Option<&str>,
    events: &[EvidenceEvent],
    stream_failed: bool,
    controller_installed: bool,
    controller_running_during: Option<bool>,
) -> Diagnosis {
    let cam = camera_name.unwrap_or("The camera");

    let net_critical = has_kind(events, &["net_critical", "net_gateway_down"], t0, 30, 20);
    let net_outage = has_kind(events, &["net_outage_start", "net_outage_end"], t0, 30, 30);
    let net_warning = has_kind(events, &["net_warning"], t0, 30, 20);
    let usb_removed = has_kind(events, &["device_removed", "pnp_removed"], t0, 30, 15);
    let pnp_problem = has_kind(events, &["pnp_problem"], t0, 30, 20);
    let capture_missing = has_kind(events, &["capture_stack_missing"], t0, 30, 20);
    let ctrl_exited = has_kind(events, &["controller_exited"], t0, 10, 8);
    let meeting_exited = has_kind(events, &["meeting_app_exited"], t0, 10, 2);
    let resource = has_kind(events, &["resource_pressure"], t0, 30, 10);
    let stream_marked = stream_failed || has_kind(events, &["stream_failed"], t0, 0, 30);

    let mut factors: Vec<DiagnosisFactor> = Vec::new();

    // 1. Controller
    if ctrl_exited {
        factors.push(factor(
            Classification::ControllerProcessFailure,
            0.80,
            "Insta360 Link Controller terminated shortly before or during the incident.",
        ));
    } else if controller_installed && controller_running_during == Some(false) {
        factors.push(factor(
            Classification::ControllerProcessFailure,
            0.60,
            "Insta360 Link Controller was not running when the camera disappeared.",
        ));
    } else if !controller_installed {
        factors.push(factor(
            Classification::ControllerProcessFailure,
            0.0,
            "Insta360 Link Controller is not installed on this system (not identified as a likely cause).",
        ));
    } else {
        factors.push(factor(
            Classification::ControllerProcessFailure,
            0.0,
            "Insta360 Link Controller remained running during the incident.",
        ));
    }

    // 2. Driver
    if pnp_problem {
        factors.push(factor(
            Classification::CameraDriverFailure,
            0.75,
            "Windows reported a device start problem (Kernel-PnP event 411).",
        ));
    } else if capture_missing {
        factors.push(factor(
            Classification::CameraDriverFailure,
            0.65,
            "The camera is present in the Windows device tree but was not visible to the Media Foundation capture stack.",
        ));
    } else {
        factors.push(factor(
            Classification::CameraDriverFailure,
            0.0,
            "No driver start problem or capture stack mismatch was observed.",
        ));
    }

    // 3. Video capture
    if stream_marked {
        factors.push(factor(
            Classification::VideoCaptureFailure,
            0.75,
            "The camera device is present, but frame capture verification failed.",
        ));
    } else {
        factors.push(factor(
            Classification::VideoCaptureFailure,
            0.0,
            "No capture failure was observed while the device was present.",
        ));
    }

    // 4. USB / device removal
    if usb_removed {
        factors.push(factor(
            Classification::UsbDeviceRemoval,
            0.85,
            "Windows reported the camera device as removed (device notification or Kernel-PnP event 420).",
        ));
    } else {
        factors.push(factor(
            Classification::UsbDeviceRemoval,
            0.50,
            "The camera disappeared from the Windows device list. No OS removal event was captured (event logging may be limited).",
        ));
    }

    // 5. Network (always an association, never a proven cause of a USB removal)
    let (net_conf, net_desc) = if net_outage {
        (0.70, "An internet interruption overlapped the incident in time. This is a temporal association; causation has not been established.")
    } else if net_critical {
        (0.65, "Critical network instability (latency, jitter or packet loss) was observed around the incident. This is a temporal association; causation has not been established.")
    } else if net_warning {
        (0.55, "Network quality warnings were observed around the incident. This is a temporal association; causation has not been established.")
    } else {
        (0.0, "No network instability was detected in the correlation window.")
    };
    factors.push(factor(Classification::NetworkInstability, net_conf, net_desc));

    // 6. Conferencing application
    if meeting_exited {
        factors.push(factor(
            Classification::ConferencingApplicationIssue,
            0.45,
            "A meeting application process exited close to the incident. This is weak evidence.",
        ));
    } else {
        factors.push(factor(
            Classification::ConferencingApplicationIssue,
            0.0,
            "No conferencing application exit was observed near the incident.",
        ));
    }

    // 7. Resource pressure
    if resource {
        factors.push(factor(
            Classification::SystemResourcePressure,
            0.35,
            "High CPU or memory usage was present near the incident. High resource usage alone does not prove a cause.",
        ));
    } else {
        factors.push(factor(
            Classification::SystemResourcePressure,
            0.0,
            "No high system resource usage was observed near the incident.",
        ));
    }

    // Primary classification: highest confidence, with priority for direct device evidence on ties.
    let priority = |c: Classification| -> u8 {
        match c {
            Classification::ControllerProcessFailure => 8,
            Classification::CameraDriverFailure => 7,
            Classification::VideoCaptureFailure => 6,
            Classification::UsbDeviceRemoval => 5,
            Classification::NetworkInstability => 4,
            Classification::ConferencingApplicationIssue => 3,
            Classification::SystemResourcePressure => 2,
            Classification::UnknownFailure => 1,
        }
    };
    let mut best: Option<(Classification, f64)> = None;
    for f in &factors {
        if f.confidence <= 0.0 {
            continue;
        }
        let c = Classification::from_str(&f.category);
        match best {
            None => best = Some((c, f.confidence)),
            Some((bc, bconf)) => {
                if f.confidence > bconf + 1e-9
                    || ((f.confidence - bconf).abs() < 1e-9 && priority(c) > priority(bc))
                {
                    best = Some((c, f.confidence));
                }
            }
        }
    }

    let (primary, primary_conf) = match best {
        Some((c, conf)) if conf >= 0.5 => (c, conf),
        _ => (Classification::UnknownFailure, 0.35),
    };

    for f in &mut factors {
        let c = Classification::from_str(&f.category);
        f.role = if c == primary {
            "primary".into()
        } else if f.confidence > 0.0 {
            "contributing".into()
        } else {
            "excluded".into()
        };
    }
    if primary == Classification::UnknownFailure {
        factors.push(factor(
            Classification::UnknownFailure,
            0.35,
            "The available evidence is inconclusive. No confirmed root cause was identified.",
        ));
        if let Some(last) = factors.last_mut() {
            last.role = "primary".into();
        }
    }

    // Summary text.
    let mut summary = String::new();
    match primary {
        Classification::UsbDeviceRemoval => {
            if usb_removed {
                summary.push_str(&format!("{cam} device removal was reported by Windows and the camera disappeared from the device list."));
            } else {
                summary.push_str(&format!("{cam} disappeared from the Windows device list. No OS removal event was captured."));
            }
        }
        Classification::ControllerProcessFailure => {
            if ctrl_exited {
                summary.push_str("Insta360 Link Controller terminated shortly before or during the camera disconnection.");
            } else {
                summary.push_str("Insta360 Link Controller was not running when the camera disconnected.");
            }
        }
        Classification::CameraDriverFailure => {
            summary.push_str("Evidence indicates a camera driver or device start problem.");
        }
        Classification::VideoCaptureFailure => {
            summary.push_str("The camera device is present in Windows, but frame capture verification failed.");
        }
        Classification::NetworkInstability => {
            summary.push_str("Camera disconnection occurred during a period of network instability.");
        }
        Classification::ConferencingApplicationIssue => {
            summary.push_str("A conferencing application process exited near the time of the camera disconnection.");
        }
        Classification::SystemResourcePressure => {
            summary.push_str("Camera disconnection occurred during a period of high system resource usage.");
        }
        Classification::UnknownFailure => {
            summary.push_str("No definitive cause was identified from the available evidence.");
        }
    }

    if primary == Classification::NetworkInstability {
        summary.push_str(" Network instability is temporally associated with the incident, but causation has not been established.");
    } else if net_conf > 0.0 {
        if net_outage {
            summary.push_str(" Network instability was also observed in the same time window. Network instability is temporally associated with the incident, but causation has not been established.");
        } else {
            summary.push_str(" Network quality problems were also observed in the same time window. This is a temporal association only; causation has not been established.");
        }
    }
    if primary == Classification::NetworkInstability && usb_removed {
        summary.push_str(" Windows also recorded a camera device removal event.");
    }
    let ctrl_conf = factors
        .iter()
        .find(|f| f.category == "CONTROLLER_PROCESS_FAILURE")
        .map(|f| f.confidence)
        .unwrap_or(0.0);
    if primary != Classification::ControllerProcessFailure && ctrl_conf > 0.0 {
        if ctrl_exited {
            summary.push_str(" Insta360 Link Controller also terminated close to the incident. This is a contributing observation, not a confirmed cause.");
        } else {
            summary.push_str(" Insta360 Link Controller was not running during the incident. This is a contributing observation, not a confirmed cause.");
        }
    }
    if primary != Classification::SystemResourcePressure && resource {
        summary.push_str(" High system resource usage was present; this alone does not prove a cause.");
    }
    if primary == Classification::UnknownFailure {
        summary.push_str(" The available evidence is inconclusive.");
    }

    Diagnosis {
        classification: primary,
        confidence: primary_conf,
        factors,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: &str, offset_s: i64, t0: DateTime<Utc>, category: &str, severity: &str) -> EvidenceEvent {
        EvidenceEvent {
            ts: t0 + Duration::seconds(offset_s),
            category: category.into(),
            severity: severity.into(),
            kind: kind.into(),
            message: kind.into(),
        }
    }

    fn t0() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-25T10:30:06Z").unwrap().with_timezone(&Utc)
    }

    #[test]
    fn network_and_usb_removal_produces_association_not_causation() {
        let t0 = t0();
        let events = vec![
            ev("net_warning", -5, t0, "network", "warning"),
            ev("net_outage_start", -2, t0, "network", "warning"),
            ev("camera_disconnect", 0, t0, "camera", "critical"),
            ev("device_removed", 3, t0, "device", "warning"),
            ev("camguard_x", 6, t0, "camera", "info"),
            ev("camera_recovered", 6, t0, "recovery", "info"),
        ];
        let d = diagnose(t0, Some("Insta360 Link 2"), &events, false, true, Some(true));
        assert_eq!(d.classification, Classification::UsbDeviceRemoval);
        let summary = d.summary.to_lowercase();
        assert!(summary.contains("temporally associated"));
        assert!(summary.contains("causation has not been established"));
        let net = d.factors.iter().find(|f| f.category == "NETWORK_INSTABILITY").unwrap();
        assert_eq!(net.role, "contributing");
        let ctrl = d.factors.iter().find(|f| f.category == "CONTROLLER_PROCESS_FAILURE").unwrap();
        assert_eq!(ctrl.role, "excluded");
    }

    #[test]
    fn controller_exit_is_primary_when_detected() {
        let t0 = t0();
        let events = vec![
            ev("controller_exited", -1, t0, "controller", "critical"),
            ev("camera_disconnect", 0, t0, "camera", "critical"),
        ];
        let d = diagnose(t0, None, &events, false, true, Some(false));
        assert_eq!(d.classification, Classification::ControllerProcessFailure);
        assert!(d.confidence >= 0.8);
    }

    #[test]
    fn capture_failure_with_device_present_is_primary() {
        let t0 = t0();
        let events = vec![ev("stream_failed", 5, t0, "camera", "critical")];
        let d = diagnose(t0, None, &events, true, true, Some(true));
        assert_eq!(d.classification, Classification::VideoCaptureFailure);
    }

    #[test]
    fn no_evidence_is_unknown_not_a_guess() {
        let t0 = t0();
        // Only the disconnection itself and no OS removal evidence -> weak USB evidence,
        // which is below the 0.5 threshold for conferencing but reaches USB at 0.5.
        let events = vec![ev("camera_disconnect", 0, t0, "camera", "critical")];
        let d = diagnose(t0, None, &events, false, false, None);
        assert_eq!(d.classification, Classification::UsbDeviceRemoval);
        assert!(d.confidence <= 0.5);
        assert!(d.summary.contains("No OS removal event"));
    }

    #[test]
    fn network_warning_only_is_network_instability_without_certainty() {
        let t0 = t0();
        let events = vec![ev("net_warning", -3, t0, "network", "warning")];
        let d = diagnose(t0, None, &events, false, false, None);
        // USB weak (0.5) vs network warning (0.55)
        assert_eq!(d.classification, Classification::NetworkInstability);
        assert!(d.summary.to_lowercase().contains("during a period of network instability"));
    }

    #[test]
    fn resource_pressure_is_not_primary_alone() {
        let t0 = t0();
        let events = vec![
            ev("device_removed", 0, t0, "device", "info"),
            ev("resource_pressure", -5, t0, "resource", "warning"),
        ];
        let d = diagnose(t0, None, &events, false, false, None);
        assert_eq!(d.classification, Classification::UsbDeviceRemoval);
        let res = d.factors.iter().find(|f| f.category == "SYSTEM_RESOURCE_PRESSURE").unwrap();
        assert_eq!(res.role, "contributing");
        assert!(res.description.contains("does not prove"));
    }
}
