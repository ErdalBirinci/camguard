//! Meeting detector. Process presence is evidence, not proof, of an active meeting.
//! Confidence levels: none, app_detected, potential, confirmed (manual toggle).

use crate::models::{MeetingAppDetection, MeetingSection, ProcInfo};
use crate::settings::Settings;

pub fn exe_stem(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    let file = lower.rsplit(['\\', '/']).next().unwrap_or(&lower);
    file.strip_suffix(".exe").unwrap_or(file).to_string()
}

pub struct MeetingEvaluation {
    pub section: MeetingSection,
    pub started_apps: Vec<String>,
    pub exited_apps: Vec<String>,
    pub newly_active: bool,
    pub newly_inactive: bool,
}

fn find_process<'a>(procs: &'a [ProcInfo], process_names: &[String]) -> Option<&'a ProcInfo> {
    for p in procs {
        let pname = p.name.to_lowercase();
        let pstem = exe_stem(&p.name);
        for configured in process_names {
            let c = configured.to_lowercase();
            let cstem = exe_stem(configured);
            if pname == c || pstem == cstem {
                return Some(p);
            }
        }
    }
    None
}

/// Evaluate meeting state from the process list, camera usage and the manual toggle.
/// `previous_apps` holds the names of apps that were running at the last evaluation.
pub fn evaluate(
    settings: &Settings,
    procs: &[ProcInfo],
    camera_in_use_by: Option<&str>,
    manual: bool,
    previous_apps: &[String],
    active_since: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
) -> MeetingEvaluation {
    let mut apps: Vec<MeetingAppDetection> = Vec::new();
    let mut started_apps = Vec::new();
    let mut exited_apps = Vec::new();
    let in_use_stem = camera_in_use_by.map(exe_stem).unwrap_or_default();

    for cfg in settings.meeting_apps.iter().filter(|a| a.enabled) {
        let found = find_process(procs, &cfg.process_names);
        let running = found.is_some();
        if running && !previous_apps.contains(&cfg.name) {
            started_apps.push(cfg.name.clone());
        }
        if !running && previous_apps.contains(&cfg.name) {
            exited_apps.push(cfg.name.clone());
        }
        let confidence = if running {
            if cfg.kind == "browser" && !in_use_stem.is_empty() && cfg.process_names.iter().any(|p| exe_stem(p) == in_use_stem) {
                "potential"
            } else {
                "app_detected"
            }
        } else {
            "none"
        };
        apps.push(MeetingAppDetection {
            name: cfg.name.clone(),
            kind: cfg.kind.clone(),
            running,
            process: found.map(|p| p.name.clone()),
            confidence: confidence.to_string(),
        });
    }

    let dedicated_running = apps
        .iter()
        .any(|a| a.running && a.kind != "browser");
    let browser_using_camera = apps
        .iter()
        .any(|a| a.running && a.kind == "browser" && !in_use_stem.is_empty() && settings.meeting_apps.iter().any(|c| c.name == a.name && c.process_names.iter().any(|p| exe_stem(p) == in_use_stem)));

    let (confidence, label) = if manual {
        ("confirmed", "User-confirmed meeting in progress")
    } else if dedicated_running {
        ("app_detected", "Meeting application detected")
    } else if browser_using_camera {
        ("potential", "Potential meeting activity (browser is using the camera)")
    } else {
        ("none", "No meeting detected")
    };
    let active = confidence != "none";
    let safe_mode = active && settings.recovery.meeting_safe_mode;

    let new_active_since = if active { active_since.or(Some(now)) } else { None };

    MeetingEvaluation {
        section: MeetingSection {
            active,
            manual,
            confidence: confidence.to_string(),
            confidence_label: label.to_string(),
            apps,
            safe_mode,
            since: new_active_since.map(crate::database::repo::ts_to_str),
        },
        started_apps,
        exited_apps,
        newly_active: active && !(active_since.is_some()),
        newly_inactive: !active && active_since.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn proc(name: &str) -> ProcInfo {
        ProcInfo { name: name.into(), exe: None, pid: 1 }
    }

    #[test]
    fn browser_alone_is_not_a_confirmed_meeting() {
        let settings = Settings::default();
        let procs = vec![proc("chrome.exe")];
        let ev = evaluate(&settings, &procs, None, false, &[], None, Utc::now());
        // A running browser is listed as an application detected, but it does not activate
        // meeting mode: Chrome running does not prove that a meeting is in progress.
        let chrome = ev.section.apps.iter().find(|a| a.name.contains("Chrome")).unwrap();
        assert!(chrome.running);
        assert_eq!(chrome.confidence, "app_detected");
        assert_eq!(ev.section.confidence, "none");
        assert!(!ev.section.active);
        assert!(!ev.section.safe_mode);
    }

    #[test]
    fn dedicated_app_activates_meeting_safe_mode() {
        let settings = Settings::default();
        let procs = vec![proc("Teams.exe")];
        let ev = evaluate(&settings, &procs, None, false, &[], None, Utc::now());
        assert_eq!(ev.section.confidence, "app_detected");
        assert!(ev.section.active);
        assert!(ev.section.safe_mode);
    }

    #[test]
    fn manual_toggle_confirms_meeting() {
        let settings = Settings::default();
        let ev = evaluate(&settings, &[], None, true, &[], None, Utc::now());
        assert_eq!(ev.section.confidence, "confirmed");
        assert!(ev.section.active);
    }

    #[test]
    fn browser_using_camera_is_potential_or_app_detected() {
        let settings = Settings::default();
        let procs = vec![proc("chrome.exe")];
        let ev = evaluate(&settings, &procs, Some("chrome"), false, &[], None, Utc::now());
        let chrome = ev.section.apps.iter().find(|a| a.name.contains("Chrome")).unwrap();
        assert_eq!(chrome.confidence, "potential");
    }
}
