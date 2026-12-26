//! The CamGuard monitoring engine: state machine for camera, controller, meeting, network,
//! correlation and recovery. The runtime feeds it observations; tests feed it mock
//! observations directly.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::camera::{is_insta360, EnumeratedCamera, StreamResult};
use crate::controller::{self, ControllerRuntime};
use crate::correlation;
use crate::database::repo::{self, IncidentRow};
use crate::database::Db;
use crate::log_info;
use crate::log_warn;
use crate::models::*;
use crate::network;
use crate::recovery::{ActionOutcome, RecoveryState, SystemAction};
use crate::settings::Settings;

/// Number of recent network samples averaged for latency, jitter and packet loss.
const NET_QUALITY_WINDOW: usize = 3;

#[derive(Debug, Clone)]
pub struct PendingNotification {
    pub kind: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct IncidentRuntime {
    pub row: IncidentRow,
    pub events: Vec<EventItem>,
    /// True when the incident was opened because frames failed while the device is present.
    pub capture_incident: bool,
    /// Controller state observed while the incident was open.
    pub controller_running_during: Option<bool>,
}

pub struct RecoveryRuntime {
    pub state: RecoveryState,
    pub incident_id: Option<String>,
    pub attempts_this_cycle: u32,
    pub cycles: u32,
    pub passive_due: Option<DateTime<Utc>>,
    pub recheck_due: Option<DateTime<Utc>>,
    pub controller_due: Option<DateTime<Utc>>,
    pub verify_due: Option<DateTime<Utc>>,
    pub cooldown_until: Option<DateTime<Utc>>,
    pub next_retry_at: Option<DateTime<Utc>>,
    pub action_sent_at: Option<DateTime<Utc>>,
    pub pending_attempt: Option<i64>,
    pub pending_proposal: Option<RecoveryProposal>,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub attempts_total: u32,
    pub successes: u32,
    pub success_rate: Option<f64>,
}

impl Default for RecoveryRuntime {
    fn default() -> Self {
        RecoveryRuntime {
            state: RecoveryState::Idle,
            incident_id: None,
            attempts_this_cycle: 0,
            cycles: 0,
            passive_due: None,
            recheck_due: None,
            controller_due: None,
            verify_due: None,
            cooldown_until: None,
            next_retry_at: None,
            action_sent_at: None,
            pending_attempt: None,
            pending_proposal: None,
            last_attempt_at: None,
            last_success_at: None,
            attempts_total: 0,
            successes: 0,
            success_rate: None,
        }
    }
}

impl RecoveryRuntime {
    pub fn finish_success(&mut self, now: DateTime<Utc>) {
        self.state = RecoveryState::Idle;
        self.incident_id = None;
        self.attempts_this_cycle = 0;
        self.cycles = 0;
        self.passive_due = None;
        self.recheck_due = None;
        self.controller_due = None;
        self.verify_due = None;
        self.cooldown_until = None;
        self.next_retry_at = None;
        self.action_sent_at = None;
        self.pending_attempt = None;
        self.pending_proposal = None;
        self.last_success_at = Some(now);
    }
}

pub struct Notifier {
    pub last_sent: HashMap<String, DateTime<Utc>>,
    pub pending: Vec<PendingNotification>,
}

pub struct Engine {
    pub db: Db,
    pub settings: Settings,
    pub started_at: DateTime<Utc>,
    pub start_instant: Instant,
    pub paused: bool,
    pub default_export_dir: String,
    pub is_elevated: bool,

    // Camera
    pub known_devices: Vec<CameraDevice>,
    pub camera_present: bool,
    pub camera_scan_done: bool,
    pub camera_absent_since: Option<DateTime<Utc>>,
    pub camera_last_present_at: Option<DateTime<Utc>>,
    pub last_disconnect_at: Option<DateTime<Utc>>,
    pub last_disconnect_day: NaiveDate,
    pub disconnects_today: u32,
    pub camera_status: Status,
    pub camera_status_label: String,
    pub stream: StreamInfo,
    pub last_verify_at: Option<Instant>,
    pub verify_failures: u32,
    pub camera_in_use_by: Option<String>,
    pub just_recovered_until: Option<DateTime<Utc>>,
    pub removal_logged_for_absence: bool,
    pub missing_logged: bool,
    pub capture_missing_logged: HashSet<String>,

    // Controller
    pub controller: ControllerRuntime,
    pub last_controller_discovery: Option<DateTime<Utc>>,

    // Meeting
    pub meeting: MeetingSection,
    pub meeting_prev_apps: Vec<String>,

    // Network
    pub net_status: Option<Status>,
    pub net_label: String,
    pub net_diagnosis: String,
    pub net_latest: Option<NetworkSample>,
    pub net_last_check_at: Option<DateTime<Utc>>,
    /// Recent gateway/internet-ok samples used to average latency, jitter and packet loss.
    pub net_recent: VecDeque<NetworkSample>,
    pub outage_started_at: Option<DateTime<Utc>>,
    pub last_outage_at: Option<DateTime<Utc>>,
    pub last_outage_duration_ms: Option<i64>,
    pub outages_today: u32,
    pub outage_day: NaiveDate,
    pub last_speed_test_at: Option<DateTime<Utc>>,
    pub last_speed_test_mbps: Option<f64>,

    // Resources
    pub resources: ResourcesSection,
    pub pressure_logged_at: Option<DateTime<Utc>>,

    // Incidents, correlation, recovery
    pub incident: Option<IncidentRuntime>,
    pub last_closed_incident: Option<IncidentRuntime>,
    pub event_buffer: VecDeque<EventItem>,
    pub recent_events: VecDeque<EventItem>,
    pub recent_incidents: VecDeque<IncidentSummary>,
    pub recovery: RecoveryRuntime,
    pub notifier: Notifier,
    pub actions: Vec<SystemAction>,
    pub os_events: VecDeque<OsEventInfo>,
    pub os_seen: HashSet<String>,
    pub diagnosis_dirty: bool,
    pub last_prune_at: Option<DateTime<Utc>>,
    pub last_stats_refresh: Option<DateTime<Utc>>,
    pub last_status_now: DateTime<Utc>,
}

impl Engine {
    pub async fn new(
        db: Db,
        mut settings: Settings,
        default_export_dir: String,
        is_elevated: bool,
    ) -> Engine {
        let now = Utc::now();
        if let Err(e) = settings.normalize(&default_export_dir) {
            log_warn!("settings", "Settings normalization failed: {e}");
        }
        let mut engine = Engine {
            db,
            settings,
            started_at: now,
            start_instant: Instant::now(),
            paused: false,
            default_export_dir,
            is_elevated,
            known_devices: Vec::new(),
            camera_present: false,
            camera_scan_done: false,
            camera_absent_since: None,
            camera_last_present_at: None,
            last_disconnect_at: None,
            last_disconnect_day: now.date_naive(),
            disconnects_today: 0,
            camera_status: Status::Unknown,
            camera_status_label: "Waiting for first device scan".into(),
            stream: StreamInfo::default(),
            last_verify_at: None,
            verify_failures: 0,
            camera_in_use_by: None,
            just_recovered_until: None,
            removal_logged_for_absence: false,
            missing_logged: false,
            capture_missing_logged: HashSet::new(),
            controller: ControllerRuntime::new(None),
            last_controller_discovery: None,
            meeting: MeetingSection {
                active: false,
                manual: false,
                confidence: "none".into(),
                confidence_label: "No meeting detected".into(),
                apps: Vec::new(),
                safe_mode: false,
                since: None,
            },
            meeting_prev_apps: Vec::new(),
            net_status: None,
            net_label: "Waiting for first network check".into(),
            net_diagnosis: "No network check has completed yet.".into(),
            net_latest: None,
            net_last_check_at: None,
            net_recent: VecDeque::new(),
            outage_started_at: None,
            last_outage_at: None,
            last_outage_duration_ms: None,
            outages_today: 0,
            outage_day: now.date_naive(),
            last_speed_test_at: None,
            last_speed_test_mbps: None,
            resources: ResourcesSection::default(),
            pressure_logged_at: None,
            incident: None,
            last_closed_incident: None,
            event_buffer: VecDeque::new(),
            recent_events: VecDeque::new(),
            recent_incidents: VecDeque::new(),
            recovery: RecoveryRuntime::default(),
            notifier: Notifier {
                last_sent: HashMap::new(),
                pending: Vec::new(),
            },
            actions: Vec::new(),
            os_events: VecDeque::new(),
            os_seen: HashSet::new(),
            diagnosis_dirty: false,
            last_prune_at: None,
            last_stats_refresh: None,
            last_status_now: now,
        };
        engine.load_from_db(now).await;
        engine.refresh_camera_status(now);
        engine
    }

    async fn load_from_db(&mut self, now: DateTime<Utc>) {
        let pool = self.db.pool.clone();
        let _ = repo::mark_all_cameras_absent(&pool).await;
        let stored = repo::list_camera_devices(&pool).await;
        for (mut dev, _present) in stored {
            dev.present = false;
            dev.is_preferred = self
                .settings
                .camera
                .preferred_camera_instance_id
                .as_deref()
                .map(|id| id == dev.instance_id)
                .unwrap_or(false);
            self.known_devices.push(dev);
        }
        let stale = repo::close_stale_incidents(&pool, now).await;
        if stale > 0 {
            crate::logging::write(
                "INFO",
                "recovery",
                &format!("Closed {stale} incident(s) that were still open when the previous session ended"),
            );
        }
        let recent = repo::list_incidents(
            &pool,
            &IncidentFilter {
                limit: Some(12),
                ..Default::default()
            },
        )
        .await;
        self.recent_incidents = recent.into_iter().collect();

        let day_start = now.date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc();
        self.disconnects_today = repo::count_incidents_on_or_after(&pool, day_start).await;
        self.outages_today = repo::count_event_kind_since(&pool, day_start, "net_outage_end", "network").await;

        self.refresh_recovery_stats(now).await;

        let installed = controller::discover_executable(&self.settings);
        self.controller = ControllerRuntime::new(installed);
        self.last_controller_discovery = Some(now);
        // The controller may already be running; the runtime reports processes shortly.
    }

    pub async fn refresh_recovery_stats(&mut self, now: DateTime<Utc>) {
        let stats = repo::recovery_stats(&self.db.pool).await;
        self.recovery.attempts_total = stats.attempts_total;
        self.recovery.successes = stats.successes;
        self.recovery.success_rate = if stats.incidents_total == 0 {
            None
        } else {
            Some((stats.successes as f64 / stats.incidents_total as f64 * 100.0).round() / 100.0)
        };
        if self.recovery.last_attempt_at.is_none() {
            self.recovery.last_attempt_at = stats.last_attempt_at;
        }
        if self.recovery.last_success_at.is_none() {
            self.recovery.last_success_at = stats.last_success_at;
        }
        self.last_stats_refresh = Some(now);
    }

    pub fn mono_ms(&self) -> i64 {
        self.start_instant.elapsed().as_millis() as i64
    }

    pub fn preferred(&self) -> Option<&CameraDevice> {
        let id = self.settings.camera.preferred_camera_instance_id.as_deref()?;
        self.known_devices.iter().find(|d| d.instance_id == id)
    }

    fn set_stream(&mut self, state: &str, detail: impl Into<String>, now: Option<DateTime<Utc>>) {
        self.stream.state = state.to_string();
        self.stream.detail = detail.into();
        if let Some(now) = now {
            self.stream.last_verified_at = Some(repo::ts_to_str(now));
        }
    }

    pub fn refresh_camera_status(&mut self, now: DateTime<Utc>) {
        self.last_status_now = now;
        let target = self.preferred().cloned();
        let name = target
            .as_ref()
            .map(|d| d.friendly_name.clone())
            .unwrap_or_else(|| "Camera".into());
        let (status, label) = if self.paused {
            (Status::Monitoring, "Monitoring is paused".to_string())
        } else if target.is_none() {
            (Status::Unknown, "No camera detected".to_string())
        } else if !self.camera_present {
            if self.incident.is_some() {
                (
                    Status::Recovering,
                    format!("{name} disconnected — {}", self.recovery.state.label().to_lowercase()),
                )
            } else {
                (Status::Disconnected, format!("{name} is not available"))
            }
        } else {
            match self.stream.state.as_str() {
                "verified" => (Status::Healthy, format!("{name} connected · stream verified")),
                "in_use" => (
                    Status::Healthy,
                    format!(
                        "{name} connected · in use by {}",
                        self.camera_in_use_by.clone().unwrap_or_else(|| "another app".into())
                    ),
                ),
                "failed" => (Status::Critical, format!("{name} present · stream verification failed")),
                _ => {
                    let recovered_recently = self
                        .just_recovered_until
                        .map(|t| now <= t)
                        .unwrap_or(false)
                        && self.incident.is_none();
                    if recovered_recently {
                        (Status::Recovered, format!("{name} recovered · stream unverified"))
                    } else {
                        (Status::Unverified, format!("{name} connected · stream not verified"))
                    }
                }
            }
        };
        self.camera_status = status;
        self.camera_status_label = label;
    }

    // -----------------------------------------------------------------------
    // Event logging
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub async fn log_event(
        &mut self,
        now: DateTime<Utc>,
        category: EventCategory,
        severity: Severity,
        component: &str,
        message: impl Into<String>,
        kind: Option<&str>,
        extra: Option<Value>,
        recovery_status: Option<&str>,
    ) -> EventItem {
        let message = message.into();
        let mut metadata: Option<Value> = None;
        if kind.is_some() || extra.is_some() {
            let mut obj = serde_json::Map::new();
            if let Some(k) = kind {
                obj.insert("kind".into(), Value::String(k.into()));
            }
            if let Some(Value::Object(m)) = extra {
                for (k, v) in m {
                    obj.insert(k, v);
                }
            }
            metadata = Some(Value::Object(obj));
        }
        let incident_id = self.incident.as_ref().map(|i| i.row.id.clone());
        let item = EventItem {
            id: Uuid::new_v4().to_string(),
            ts: repo::ts_to_str(now),
            category: category.as_str().to_string(),
            severity: severity.as_str().to_string(),
            component: component.to_string(),
            message,
            metadata,
            incident_id,
            recovery_status: recovery_status.map(|s| s.to_string()),
        };
        if let Err(e) = repo::insert_event(&self.db.pool, &item, Some(self.mono_ms())).await {
            log_warn!("database", "Could not store event: {e}");
        }
        crate::logging::write(
            "EVENT",
            component,
            &format!("[{}] [{}] {}", severity.as_str(), category.as_str(), item.message),
        );
        if let Some(inc) = &mut self.incident {
            inc.events.push(item.clone());
            inc.row.evidence_count = inc.events.len() as i64;
            self.diagnosis_dirty = true;
        }
        self.event_buffer.push_back(item.clone());
        if self.event_buffer.len() > 400 {
            self.event_buffer.pop_front();
        }
        self.recent_events.push_front(item.clone());
        if self.recent_events.len() > 60 {
            self.recent_events.pop_back();
        }
        item
    }

    fn notify(&mut self, now: DateTime<Utc>, kind: &str, title: impl Into<String>, body: impl Into<String>) {
        let n = &self.settings.notifications;
        let enabled = match kind {
            "camera_disconnected" => n.camera_disconnected,
            "camera_recovered" => n.camera_recovered,
            "network_instability" => n.network_instability,
            "controller_failure" => n.controller_failure,
            "recovery_unsuccessful" => n.recovery_unsuccessful,
            "critical_incident" => n.critical_incident,
            _ => true,
        };
        if !enabled {
            return;
        }
        let dedup = n.dedup_seconds as i64;
        if let Some(last) = self.notifier.last_sent.get(kind) {
            if now - *last < Duration::seconds(dedup) {
                return;
            }
        }
        self.notifier.last_sent.insert(kind.to_string(), now);
        self.notifier.pending.push(PendingNotification {
            kind: kind.to_string(),
            title: title.into(),
            body: body.into(),
        });
    }

    // -----------------------------------------------------------------------
    // Camera watchdog
    // -----------------------------------------------------------------------

    /// Feed one device enumeration result into the engine.
    /// `removal_hint` is true when Windows reported a device removal notification since the
    /// last enumeration (event-driven detection reacts immediately).
    pub async fn update_camera(
        &mut self,
        now: DateTime<Utc>,
        devices: Vec<EnumeratedCamera>,
        removal_hint: bool,
    ) {
        self.camera_scan_done = true;
        let present_ids: HashSet<String> = devices.iter().map(|d| d.instance_id.clone()).collect();
        let pool = self.db.pool.clone();

        // Merge enumerated devices into the known list.
        let mut new_devices: Vec<CameraDevice> = Vec::new();
        for d in &devices {
            let existing = self.known_devices.iter().find(|k| k.instance_id == d.instance_id);
            let is_new = existing.is_none();
            let was_present = existing.map(|k| k.present).unwrap_or(false);
            let first_seen = existing.map(|k| k.first_seen.clone()).unwrap_or_else(|| repo::ts_to_str(now));
            let dev = CameraDevice {
                instance_id: d.instance_id.clone(),
                friendly_name: d.friendly_name.clone(),
                manufacturer: d.manufacturer.clone(),
                is_insta360: is_insta360(&d.friendly_name, d.manufacturer.as_deref(), &d.instance_id),
                present: true,
                is_preferred: self.settings.camera.preferred_camera_instance_id.as_deref() == Some(d.instance_id.as_str()),
                first_seen,
                last_seen: repo::ts_to_str(now),
                visible_to_capture_stack: d.visible_to_capture_stack,
            };
            if let Some(k) = self.known_devices.iter_mut().find(|k| k.instance_id == d.instance_id) {
                *k = dev.clone();
            } else {
                self.known_devices.push(dev.clone());
            }
            repo::upsert_camera_device(&pool, &dev, true, now).await.ok();
            if is_new || !was_present {
                new_devices.push(dev);
            }
        }
        // Devices that are no longer enumerated.
        let mut gone: Vec<CameraDevice> = Vec::new();
        for k in self.known_devices.iter_mut() {
            if k.present && !present_ids.contains(&k.instance_id) {
                k.present = false;
                k.last_seen = repo::ts_to_str(now);
                gone.push(k.clone());
            }
        }
        for g in &gone {
            repo::upsert_camera_device(&pool, g, false, now).await.ok();
        }
        for d in &new_devices {
            self.log_event(
                now,
                EventCategory::Device,
                Severity::Info,
                "device",
                format!("Camera device available: {}", d.friendly_name),
                Some("device_arrived"),
                Some(json!({"instanceId": d.instance_id, "friendlyName": d.friendly_name, "isInsta360": d.is_insta360})),
                None,
            )
            .await;
            self.capture_missing_logged.remove(&d.instance_id);
        }
        for g in &gone {
            self.capture_missing_logged.remove(&g.instance_id);
        }

        // Auto-select a preferred camera on first scan if the user has not chosen one.
        if self.settings.camera.preferred_camera_instance_id.is_none() {
            let auto = self
                .known_devices
                .iter()
                .find(|d| d.present && d.is_insta360)
                .or_else(|| self.known_devices.iter().find(|d| d.present))
                .cloned();
            if let Some(cam) = auto {
                self.settings.camera.preferred_camera_instance_id = Some(cam.instance_id.clone());
                if let Ok(json) = serde_json::to_string(&self.settings) {
                    repo::save_setting(&pool, "app_settings", &json, now).await.ok();
                }
                self.log_event(
                    now,
                    EventCategory::System,
                    Severity::Info,
                    "camera",
                    format!("Preferred camera selected automatically: {}", cam.friendly_name),
                    Some("camera_selected"),
                    Some(json!({"instanceId": cam.instance_id})),
                    None,
                )
                .await;
            }
        }

        let target = self.preferred().cloned();
        let target = match target {
            Some(t) => t,
            None => {
                self.camera_present = false;
                self.refresh_camera_status(now);
                return;
            }
        };

        // Evidence: present in the Windows device tree but invisible to the capture stack.
        if target.present && target.visible_to_capture_stack == Some(false) {
            if self.capture_missing_logged.insert(target.instance_id.clone()) {
                self.log_event(
                    now,
                    EventCategory::Device,
                    Severity::Warning,
                    "device",
                    format!(
                        "{} is listed in Windows but is not visible to the Media Foundation capture stack.",
                        target.friendly_name
                    ),
                    Some("capture_stack_missing"),
                    Some(json!({"instanceId": target.instance_id})),
                    None,
                )
                .await;
            }
        }

        let was_present = self.camera_present;

        if target.present {
            self.camera_present = true;
            self.camera_absent_since = None;
            self.removal_logged_for_absence = false;
            self.missing_logged = false;
            self.camera_last_present_at = Some(now);
            if !was_present {
                if self.incident.is_some() {
                    self.handle_camera_return(now).await;
                } else if !new_devices.iter().any(|d| d.instance_id == target.instance_id) {
                    // Camera reappeared after a short absence that never became an incident.
                    self.log_event(
                        now,
                        EventCategory::Device,
                        Severity::Info,
                        "device",
                        format!("Camera device is available again: {}", target.friendly_name),
                        Some("device_arrived"),
                        Some(json!({"instanceId": target.instance_id})),
                        None,
                    )
                    .await;
                }
            }
            if self.incident.is_none()
                && !self.settings.camera.verification_enabled
                && self.camera_in_use_by.is_none()
                && self.stream.state != "in_use"
            {
                self.set_stream("unverified", "Stream verification is disabled in settings", None);
            }
        } else {
            self.camera_present = false;
            if self.camera_absent_since.is_none() {
                self.camera_absent_since = Some(now);
                self.stream = StreamInfo {
                    state: "unknown".into(),
                    detail: "Camera disconnected".into(),
                    last_verified_at: self.stream.last_verified_at.clone(),
                };
                if self.incident.is_none() && !self.missing_logged {
                    self.missing_logged = true;
                    self.log_event(
                        now,
                        EventCategory::Device,
                        Severity::Warning,
                        "device",
                        format!("Camera no longer present in the Windows device list: {}", target.friendly_name),
                        Some("camera_missing"),
                        Some(json!({"instanceId": target.instance_id})),
                        None,
                    )
                    .await;
                }
            }
            if removal_hint && !self.removal_logged_for_absence {
                self.removal_logged_for_absence = true;
                self.log_event(
                    now,
                    EventCategory::Device,
                    Severity::Warning,
                    "device",
                    format!("Windows reported a camera device removal event: {}", target.friendly_name),
                    Some("device_removed"),
                    Some(json!({"instanceId": target.instance_id, "source": "device_notification"})),
                    None,
                )
                .await;
            }
            if self.incident.is_none() && !self.paused {
                let absent_ms = self
                    .camera_absent_since
                    .map(|t| (now - t).num_milliseconds())
                    .unwrap_or(0);
                let confirmed = removal_hint || absent_ms >= self.settings.camera.disconnect_debounce_ms as i64;
                if confirmed {
                    self.open_incident(now, if removal_hint { "device_notification" } else { "enumeration" })
                        .await;
                }
            }
        }
        if self.diagnosis_dirty && self.incident.is_some() {
            self.recompute_diagnosis(now).await;
        }
        self.refresh_camera_status(now);
    }

    /// Report camera usage by other applications (from the Windows ConsentStore).
    pub fn set_camera_usage(&mut self, now: DateTime<Utc>, usage: Option<String>) {
        self.camera_in_use_by = usage.clone();
        if !self.camera_present {
            self.refresh_camera_status(now);
            return;
        }
        match usage {
            Some(app) => {
                if self.stream.state != "in_use" {
                    self.set_stream("in_use", format!("In use by {app}"), None);
                }
            }
            None => {
                if self.stream.state == "in_use" {
                    if self.settings.camera.verification_enabled {
                        self.set_stream("unknown", "Awaiting stream verification", None);
                        self.last_verify_at = None;
                    } else {
                        self.set_stream("unverified", "Stream verification is disabled in settings", None);
                    }
                }
            }
        }
        self.refresh_camera_status(now);
    }

    /// Decide whether the runtime may safely verify the stream right now.
    pub fn wants_stream_verify(&self, _now: DateTime<Utc>) -> Option<CameraDevice> {
        if self.paused || !self.camera_present || !self.settings.camera.verification_enabled {
            return None;
        }
        // Never open a capture session while another app uses the camera or a meeting is active.
        if self.camera_in_use_by.is_some() {
            return None;
        }
        if self.meeting.active && self.settings.recovery.meeting_safe_mode {
            return None;
        }
        let interval = self.settings.camera.verification_interval_ms;
        if let Some(last) = self.last_verify_at {
            if last.elapsed().as_millis() < interval as u128 {
                return None;
            }
        }
        self.preferred().cloned()
    }

    pub async fn set_stream_result(&mut self, now: DateTime<Utc>, result: StreamResult) {
        self.last_verify_at = Some(Instant::now());
        if !self.camera_present {
            return;
        }
        let prev_state = self.stream.state.clone();
        match result {
            StreamResult::Verified(detail) => {
                self.verify_failures = 0;
                self.set_stream("verified", detail, Some(now));
                if prev_state != "verified" {
                    self.log_event(
                        now,
                        EventCategory::Camera,
                        Severity::Info,
                        "camera",
                        "Stream verification succeeded: the camera delivered a frame.",
                        Some("stream_verified"),
                        Some(json!({"previousState": prev_state})),
                        Some("Device detected and stream verified"),
                    )
                    .await;
                }
                // A capture-failure incident is resolved when frames are delivered again.
                if prev_state == "failed"
                    && self.camera_present
                    && self.incident.is_some()
                    && matches!(self.recovery.state, RecoveryState::PassiveWait | RecoveryState::Recheck)
                {
                    self.resolve_capture_incident(now).await;
                }
                // Upgrade a recently closed incident to "recovered" when the stream is verified.
                if let Some(closed) = &self.last_closed_incident {
                    if closed.row.status == "recovered_unverified" && now - closed.row.started_at < Duration::hours(24) {
                        let id = closed.row.id.clone();
                        let _ = sqlx::query("UPDATE incidents SET status = 'recovered' WHERE id = ?")
                            .bind(&id)
                            .execute(&self.db.pool)
                            .await;
                        if let Some(closed_mut) = &mut self.last_closed_incident {
                            closed_mut.row.status = "recovered".into();
                            let summary = closed_mut.row.to_summary();
                            if let Some(item) = self.recent_incidents.iter_mut().find(|i| i.id == id) {
                                *item = summary;
                            }
                        }
                        self.refresh_recovery_stats(now).await;
                    }
                }
            }
            StreamResult::Failed(detail) => {
                self.verify_failures += 1;
                self.set_stream("failed", detail.clone(), Some(now));
                if self.verify_failures >= 2 {
                    // Log the transition once; repeated failed checks of an open incident are
                    // not logged again so the event list stays readable.
                    if self.verify_failures == 2 || self.incident.is_none() {
                    self.log_event(
                        now,
                        EventCategory::Camera,
                        Severity::Critical,
                        "camera",
                        format!("Camera is present but frame capture failed: {detail}"),
                        Some("stream_failed"),
                        Some(json!({"failedChecks": self.verify_failures})),
                        Some("Device detected but stream not working"),
                    )
                    .await;
                    }
                    if self.incident.is_none() && !self.paused {
                        self.open_incident_by_text(now, "stream_failed").await;
                    }
                }
            }
            StreamResult::Unverified(detail) => {
                self.set_stream("unverified", detail, None);
            }
        }
        if self.diagnosis_dirty && self.incident.is_some() {
            self.recompute_diagnosis(now).await;
        }
        self.refresh_camera_status(now);
    }

    pub async fn open_incident_by_text(&mut self, now: DateTime<Utc>, reason: &str) {
        self.open_incident(now, reason).await;
    }

    async fn open_incident(&mut self, now: DateTime<Utc>, reason: &str) {
        if self.incident.is_some() {
            return;
        }
        let target = self.preferred().cloned();
        let camera_name = target.as_ref().map(|d| d.friendly_name.clone());
        let camera_instance = target.as_ref().map(|d| d.instance_id.clone());
        let id = Uuid::new_v4().to_string();
        let row = IncidentRow {
            id: id.clone(),
            started_at: now,
            closed_at: None,
            classification: Classification::UnknownFailure,
            status: "open".into(),
            summary: "Camera disconnection detected. Evidence collection in progress.".into(),
            confidence: 0.0,
            camera_name: camera_name.clone(),
            camera_instance_id: camera_instance.clone(),
            evidence_count: 0,
            factors: Vec::new(),
            acknowledged: false,
        };
        if let Err(e) = repo::insert_incident(&self.db.pool, &row).await {
            log_warn!("database", "Could not store incident: {e}");
        }

        let today = now.date_naive();
        if self.last_disconnect_day != today {
            self.last_disconnect_day = today;
            self.disconnects_today = 0;
        }
        self.disconnects_today += 1;
        self.last_disconnect_at = Some(now);
        let capture_incident = reason == "stream_failed";
        self.incident = Some(IncidentRuntime {
            row,
            events: Vec::new(),
            capture_incident,
            controller_running_during: Some(self.controller.running),
        });

        let display_name = camera_name.clone().unwrap_or_else(|| "Camera".into());
        let message = if capture_incident {
            format!("Video capture failure: {display_name} is present but did not deliver frames.")
        } else {
            format!("Camera disconnected: {display_name}")
        };
        self.log_event(
            now,
            EventCategory::Camera,
            Severity::Critical,
            "camera",
            message,
            Some(if capture_incident { "stream_failed" } else { "camera_disconnect" }),
            Some(json!({"instanceId": camera_instance, "reason": reason, "meetingActive": self.meeting.active})),
            Some("Incident opened"),
        )
        .await;

        // Backfill evidence from the recent event buffer (events before the incident started).
        let lookback = now - Duration::seconds(30);
        let backfill: Vec<EventItem> = self
            .event_buffer
            .iter()
            .filter(|e| {
                e.incident_id.is_none()
                    && repo::parse_ts(&e.ts).map(|t| t >= lookback).unwrap_or(false)
            })
            .cloned()
            .collect();
        for mut ev in backfill {
            ev.incident_id = Some(id.clone());
            repo::set_event_incident(&self.db.pool, &ev.id, &id).await;
            if let Some(inc) = &mut self.incident {
                if !inc.events.iter().any(|e| e.id == ev.id) {
                    inc.events.push(ev);
                }
            }
        }
        if let Some(inc) = &mut self.incident {
            inc.events.sort_by(|a, b| a.ts.cmp(&b.ts));
            inc.row.evidence_count = inc.events.len() as i64;
        }

        // Recovery schedule.
        let r = &self.settings.recovery;
        self.recovery = RecoveryRuntime {
            state: if r.auto_recovery_enabled { RecoveryState::PassiveWait } else { RecoveryState::ManualRequired },
            incident_id: Some(id.clone()),
            attempts_this_cycle: 0,
            cycles: 0,
            passive_due: Some(now + Duration::seconds(r.passive_wait_seconds as i64)),
            recheck_due: Some(now + Duration::seconds((r.passive_wait_seconds + r.recheck_wait_seconds) as i64)),
            controller_due: Some(now + Duration::seconds(
                r.controller_recovery_after_seconds.max(r.passive_wait_seconds + r.recheck_wait_seconds + 1) as i64,
            )),
            verify_due: None,
            cooldown_until: None,
            next_retry_at: Some(now + Duration::seconds(r.passive_wait_seconds as i64)),
            action_sent_at: None,
            pending_attempt: None,
            pending_proposal: None,
            last_attempt_at: self.recovery.last_attempt_at,
            last_success_at: self.recovery.last_success_at,
            attempts_total: self.recovery.attempts_total,
            successes: self.recovery.successes,
            success_rate: self.recovery.success_rate,
        };
        if r.auto_recovery_enabled {
            self.log_event(
                now,
                EventCategory::Recovery,
                Severity::Info,
                "recovery",
                format!(
                    "Recovery started: passive wait {} s, re-check after {} s, Controller recovery after {} s.",
                    r.passive_wait_seconds, r.recheck_wait_seconds, r.controller_recovery_after_seconds
                ),
                Some("recovery_started"),
                Some(json!({"passiveWaitSeconds": r.passive_wait_seconds, "maxRetries": r.max_retries})),
                Some("Monitoring"),
            )
            .await;
        } else {
            self.log_event(
                now,
                EventCategory::Recovery,
                Severity::Info,
                "recovery",
                "Automatic recovery is disabled in settings. Manual action is required.",
                Some("recovery_disabled"),
                None,
                Some("Manual action required"),
            )
            .await;
        }

        self.recompute_diagnosis(now).await;

        let meeting_note = if self.meeting.active {
            " A meeting is in progress; meeting-safe policies apply."
        } else {
            ""
        };
        let body = if reason == "stream_failed" {
            format!(
                "{display_name} is present but did not deliver video frames. CamGuard is collecting evidence.{meeting_note}"
            )
        } else {
            format!(
                "{display_name} is no longer available in Windows. CamGuard is collecting evidence and trying to recover it.{meeting_note}"
            )
        };
        self.notify(now, "camera_disconnected", format!("Camera disconnected: {display_name}"), body);
    }

    /// Close an open capture-failure incident because the camera delivered a frame again.
    async fn resolve_capture_incident(&mut self, now: DateTime<Utc>) {
        let name = self
            .preferred()
            .map(|d| d.friendly_name.clone())
            .unwrap_or_else(|| "Camera".into());
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Info,
            "recovery",
            format!("Camera stream recovered: {name} delivered frames again."),
            Some("camera_recovered"),
            Some(json!({"streamVerified": true})),
            Some("Device recovered and stream verified"),
        )
        .await;
        let mut inc = match self.incident.take() {
            Some(i) => i,
            None => return,
        };
        inc.row.closed_at = Some(now);
        inc.row.status = "recovered".into();
        inc.row.evidence_count = inc.events.len() as i64;
        if let Err(e) = repo::update_incident(&self.db.pool, &inc.row).await {
            log_warn!("database", "Could not update incident: {e}");
        }
        self.upsert_recent_incident(inc.row.to_summary());
        self.last_closed_incident = Some(inc);
        self.recovery.finish_success(now);
        self.refresh_recovery_stats(now).await;
        self.notify(
            now,
            "camera_recovered",
            format!("Camera recovered: {name}"),
            format!("{name} is delivering video again. If your meeting app does not resume video, re-select or toggle the camera in the app."),
        );
    }

    async fn handle_camera_return(&mut self, now: DateTime<Utc>) {
        self.just_recovered_until = Some(now + Duration::seconds(30));
        if self.incident.is_none() {
            return;
        }
        let name = self
            .preferred()
            .map(|d| d.friendly_name.clone())
            .unwrap_or_else(|| "Camera".into());
        let verified = self.stream.state == "verified";
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Info,
            "recovery",
            format!("Camera recovered: {name} is available in Windows again."),
            Some("camera_recovered"),
            Some(json!({"streamVerified": verified})),
            Some(if verified {
                "Device recovered and stream verified"
            } else {
                "Device recovered · stream unverified"
            }),
        )
        .await;
        self.recompute_diagnosis(now).await;
        let mut inc = match self.incident.take() {
            Some(i) => i,
            None => return,
        };
        inc.row.closed_at = Some(now);
        inc.row.status = if verified { "recovered".into() } else { "recovered_unverified".into() };
        inc.row.evidence_count = inc.events.len() as i64;
        if let Err(e) = repo::update_incident(&self.db.pool, &inc.row).await {
            log_warn!("database", "Could not update incident: {e}");
        }
        self.upsert_recent_incident(inc.row.to_summary());
        self.last_closed_incident = Some(inc);
        self.recovery.finish_success(now);
        self.refresh_recovery_stats(now).await;
        let body = if verified {
            format!("{name} is available again. The video stream is verified.")
        } else {
            format!("{name} is available again. If your meeting app does not resume video, re-select or toggle the camera in the app.")
        };
        self.notify(now, "camera_recovered", format!("Camera recovered: {name}"), body);
        log_info!("recovery", "Camera returned; incident closed.");
        self.refresh_camera_status(now);
    }

    fn upsert_recent_incident(&mut self, summary: IncidentSummary) {
        if let Some(pos) = self.recent_incidents.iter().position(|i| i.id == summary.id) {
            self.recent_incidents.remove(pos);
        }
        self.recent_incidents.push_front(summary);
        while self.recent_incidents.len() > 12 {
            self.recent_incidents.pop_back();
        }
    }

    pub async fn recompute_diagnosis(&mut self, _now: DateTime<Utc>) {
        self.diagnosis_dirty = false;
        let (t0, camera_name, events, capture_incident, controller_running_during) = match &self.incident {
            Some(inc) => (
                inc.row.started_at,
                inc.row.camera_name.clone(),
                inc.events.clone(),
                inc.capture_incident,
                inc.controller_running_during,
            ),
            None => return,
        };
        let evidence = correlation::evidence_from_events(&events);
        // Only a capture failure incident counts as "stream failed" evidence, and only the
        // Controller state observed during the incident is used (not its state after recovery).
        let diag = correlation::diagnose(
            t0,
            camera_name.as_deref(),
            &evidence,
            capture_incident,
            self.controller.installed,
            controller_running_during,
        );
        let row = {
            let inc = match &mut self.incident {
                Some(i) => i,
                None => return,
            };
            inc.row.classification = diag.classification;
            inc.row.confidence = diag.confidence;
            inc.row.summary = diag.summary;
            inc.row.factors = diag.factors;
            inc.row.evidence_count = inc.events.len() as i64;
            inc.row.clone()
        };
        if let Err(e) = repo::update_incident(&self.db.pool, &row).await {
            log_warn!("database", "Could not update incident diagnosis: {e}");
        }
        self.upsert_recent_incident(row.to_summary());
    }

    // -----------------------------------------------------------------------
    // Process / controller / meeting monitoring
    // -----------------------------------------------------------------------

    pub async fn update_processes(&mut self, now: DateTime<Utc>, procs: &[ProcInfo]) {
        // Meeting detection
        let prev_active = self.meeting.active;
        let active_since = self.meeting.since.as_deref().and_then(repo::parse_ts);
        let eval = crate::meeting::evaluate(
            &self.settings,
            procs,
            self.camera_in_use_by.as_deref(),
            self.meeting.manual,
            &self.meeting_prev_apps,
            active_since,
            now,
        );
        self.meeting_prev_apps = eval
            .section
            .apps
            .iter()
            .filter(|a| a.running)
            .map(|a| a.name.clone())
            .collect();
        let manual = self.meeting.manual;
        self.meeting = eval.section.clone();
        self.meeting.manual = manual;
        if eval.newly_active && !prev_active {
            self.log_event(
                now,
                EventCategory::Meeting,
                Severity::Info,
                "meeting",
                format!("Meeting activity detected: {}", eval.section.confidence_label),
                Some("meeting_active"),
                Some(json!({"confidence": eval.section.confidence, "safeMode": eval.section.safe_mode})),
                None,
            )
            .await;
        } else if eval.newly_inactive && prev_active {
            self.log_event(
                now,
                EventCategory::Meeting,
                Severity::Info,
                "meeting",
                "Meeting activity ended.",
                Some("meeting_ended"),
                None,
                None,
            )
            .await;
        }
        for app in &eval.started_apps {
            self.log_event(
                now,
                EventCategory::Meeting,
                Severity::Info,
                "meeting",
                format!("Meeting application detected: {app}"),
                Some("meeting_app_detected"),
                Some(json!({"app": app})),
                None,
            )
            .await;
        }
        for app in &eval.exited_apps {
            self.log_event(
                now,
                EventCategory::Meeting,
                Severity::Info,
                "meeting",
                format!("Meeting application exited: {app}"),
                Some("meeting_app_exited"),
                Some(json!({"app": app})),
                None,
            )
            .await;
        }

        // Controller monitoring
        if !self.controller.installed {
            let due = self
                .last_controller_discovery
                .map(|t| now - t >= Duration::seconds(60))
                .unwrap_or(true);
            if due {
                self.last_controller_discovery = Some(now);
                if let Some(found) = controller::discover_executable(&self.settings) {
                    self.controller.installed = true;
                    self.controller.installed_path = Some(found);
                }
            }
        }
        let matched = controller::matching_processes(
            &self.settings,
            procs,
            self.controller.installed_path.as_deref(),
        );
        let running = !matched.is_empty();
        let pids: Vec<u32> = matched.iter().map(|p| p.pid).collect();
        let names: Vec<String> = matched.iter().map(|p| p.name.clone()).collect();
        let was_running = self.controller.was_running;
        if running && !was_running {
            self.controller.last_start_at = Some(now);
            self.controller.crashed_at = None;
            if !self.controller.expected_restart {
                self.log_event(
                    now,
                    EventCategory::Controller,
                    Severity::Info,
                    "controller",
                    "Insta360 Link Controller started.",
                    Some("controller_started"),
                    Some(json!({"process": names.first()})),
                    None,
                )
                .await;
            }
        }
        if !running && was_running {
            self.controller.last_exit_at = Some(now);
            if !self.controller.expected_restart {
                self.controller.crashed_at = Some(now);
                let sev = if self.camera_present { Severity::Warning } else { Severity::Critical };
                self.log_event(
                    now,
                    EventCategory::Controller,
                    sev,
                    "controller",
                    "Insta360 Link Controller process terminated unexpectedly.",
                    Some("controller_exited"),
                    Some(json!({"previousProcesses": self.controller.processes})),
                    None,
                )
                .await;
                self.notify(
                    now,
                    "controller_failure",
                    "Insta360 Link Controller stopped",
                    "The Insta360 Link Controller process is no longer running.",
                );
            }
        }
        self.controller.running = running;
        self.controller.processes = names;
        self.controller.pids = pids;
        self.controller.was_running = running;
        if !running {
            // The diagnosis uses the Controller state observed during the incident, so a later
            // automatic restart does not erase the evidence that the Controller had stopped.
            if let Some(inc) = &mut self.incident {
                inc.controller_running_during = Some(false);
            }
        }

        if self.diagnosis_dirty && self.incident.is_some() {
            self.recompute_diagnosis(now).await;
        }
        self.refresh_camera_status(now);
    }

    pub async fn set_meeting_mode(&mut self, now: DateTime<Utc>, active: bool) {
        if self.meeting.manual == active {
            return;
        }
        self.meeting.manual = active;
        // Re-evaluate immediately using the stored app detections.
        if active {
            self.meeting.active = true;
            self.meeting.confidence = "confirmed".into();
            self.meeting.confidence_label = "User-confirmed meeting in progress".into();
            self.meeting.safe_mode = self.settings.recovery.meeting_safe_mode;
            if self.meeting.since.is_none() {
                self.meeting.since = Some(repo::ts_to_str(now));
            }
            self.log_event(
                now,
                EventCategory::Meeting,
                Severity::Info,
                "meeting",
                "Meeting in Progress enabled by the user.",
                Some("meeting_active"),
                Some(json!({"confidence": "confirmed", "manual": true})),
                None,
            )
            .await;
        } else {
            let dedicated = self.meeting.apps.iter().any(|a| a.running && a.kind != "browser");
            if dedicated {
                self.meeting.active = true;
                self.meeting.confidence = "app_detected".into();
                self.meeting.confidence_label = "Meeting application detected".into();
                self.meeting.safe_mode = self.settings.recovery.meeting_safe_mode;
            } else {
                self.meeting.active = false;
                self.meeting.confidence = "none".into();
                self.meeting.confidence_label = "No meeting detected".into();
                self.meeting.safe_mode = false;
                self.meeting.since = None;
            }
            self.log_event(
                now,
                EventCategory::Meeting,
                Severity::Info,
                "meeting",
                "Manual meeting mode turned off.",
                Some("meeting_ended"),
                None,
                None,
            )
            .await;
        }
        self.refresh_camera_status(now);
    }

    pub async fn update_resources(
        &mut self,
        now: DateTime<Utc>,
        cpu: Option<f64>,
        mem_pct: Option<f64>,
        used_mb: Option<f64>,
        total_mb: Option<f64>,
    ) {
        let pressure = cpu.map(|c| c >= 90.0).unwrap_or(false) || mem_pct.map(|m| m >= 92.0).unwrap_or(false);
        self.resources = ResourcesSection {
            cpu_pct: cpu.map(|c| (c * 10.0).round() / 10.0),
            mem_pct: mem_pct.map(|m| (m * 10.0).round() / 10.0),
            mem_used_mb: used_mb,
            mem_total_mb: total_mb,
            pressure,
            updated_at: Some(repo::ts_to_str(now)),
        };
        if pressure
            && self
                .pressure_logged_at
                .map(|t| now - t >= Duration::seconds(60))
                .unwrap_or(true)
            && !self.paused
        {
            self.pressure_logged_at = Some(now);
            self.log_event(
                now,
                EventCategory::Resource,
                Severity::Warning,
                "system",
                format!(
                    "High system resource usage: CPU {:.0}%, memory {:.0}%",
                    cpu.unwrap_or(0.0),
                    mem_pct.unwrap_or(0.0)
                ),
                Some("resource_pressure"),
                Some(json!({"cpuPct": cpu, "memPct": mem_pct})),
                None,
            )
            .await;
        }
    }

    // -----------------------------------------------------------------------
    // Network
    // -----------------------------------------------------------------------

    /// Average the quality metrics over the recent window. Packet loss, latency and jitter are
    /// plain means because every real cycle sends the same number of probes.
    fn smoothed_sample(latest: &NetworkSample, window: &VecDeque<NetworkSample>) -> NetworkSample {
        if window.is_empty() {
            return latest.clone();
        }
        let mean = |values: Vec<f64>| -> Option<f64> {
            if values.is_empty() {
                None
            } else {
                Some(values.iter().sum::<f64>() / values.len() as f64)
            }
        };
        let mut smoothed = latest.clone();
        if let Some(loss) = mean(window.iter().map(|s| s.loss_pct).collect()) {
            smoothed.loss_pct = loss;
        }
        if let Some(latency) = mean(window.iter().filter_map(|s| s.latency_ms).collect()) {
            smoothed.latency_ms = Some(latency);
        }
        if let Some(jitter) = mean(window.iter().filter_map(|s| s.jitter_ms).collect()) {
            smoothed.jitter_ms = Some(jitter);
        }
        smoothed
    }

    fn net_meta(sample: &NetworkSample) -> Value {
        json!({
            "latencyMs": sample.latency_ms,
            "jitterMs": sample.jitter_ms,
            "lossPct": sample.loss_pct,
            "dnsOk": sample.dns_ok,
            "httpsOk": sample.https_ok,
            "gatewayOk": sample.gateway_ok,
            "internetOk": sample.internet_ok,
            "interface": sample.interface_name,
        })
    }

    pub async fn push_network_sample(&mut self, now: DateTime<Utc>, sample: NetworkSample) {
        if self.paused {
            return;
        }
        let thresholds = self.settings.network.thresholds.clone();

        // Outage tracking.
        if !sample.internet_ok {
            if self.outage_started_at.is_none() {
                self.outage_started_at = Some(now);
            }
        } else if let Some(start) = self.outage_started_at.take() {
            let dur_ms = (now - start).num_milliseconds();
            let dur = dur_ms as f64 / 1000.0;
            if dur >= 1.0 {
                let today = now.date_naive();
                if self.outage_day != today {
                    self.outage_day = today;
                    self.outages_today = 0;
                }
                self.outages_today += 1;
                self.last_outage_at = Some(start);
                self.last_outage_duration_ms = Some(dur_ms);
                let sev = if dur >= thresholds.outage_crit_seconds {
                    Severity::Critical
                } else if dur >= thresholds.outage_warn_seconds {
                    Severity::Warning
                } else {
                    Severity::Info
                };
                self.log_event(
                    now,
                    EventCategory::Network,
                    sev,
                    "network",
                    format!("Internet connectivity restored after an interruption of {:.0} s.", dur),
                    Some("net_outage_end"),
                    Some(json!({"durationSeconds": dur, "startedAt": repo::ts_to_str(start)})),
                    None,
                )
                .await;
            }
        }
        let outage_secs = self
            .outage_started_at
            .map(|s| (now - s).num_milliseconds() as f64 / 1000.0)
            .unwrap_or(0.0);
        // Keep a short window of samples where the gateway and the internet answered and ICMP
        // was not blocked. Loss, latency and jitter are averaged over the window, so one lost
        // ping in one cycle cannot raise a Critical alarm. A quality-based Critical reading is
        // reported only after the window is full.
        if sample.gateway_ok && sample.internet_ok && !sample.icmp_blocked && sample.latency_ms.is_some() {
            self.net_recent.push_back(sample.clone());
            while self.net_recent.len() > NET_QUALITY_WINDOW {
                self.net_recent.pop_front();
            }
        } else if !sample.gateway_ok || !sample.internet_ok {
            self.net_recent.clear();
        }
        let effective = Self::smoothed_sample(&sample, &self.net_recent);
        let raw = network::classify(&effective, &thresholds, outage_secs);
        let quality_crit = raw.status == Status::Critical && sample.gateway_ok && sample.internet_ok;
        let unconfirmed = quality_crit && self.net_recent.len() < NET_QUALITY_WINDOW;
        let assessment = if unconfirmed {
            let reason = raw
                .diagnosis
                .strip_prefix("Critical network quality problem: ")
                .unwrap_or(&raw.diagnosis);
            network::NetAssessment {
                status: Status::Warning,
                label: "Network degraded".into(),
                diagnosis: format!("Network quality degraded: {reason} Waiting for the next measurement to confirm."),
            }
        } else {
            raw
        };
        let prev_status = self.net_status;
        let prev_internet = self.net_latest.as_ref().map(|s| s.internet_ok);
        let mut logged = false;

        if !sample.internet_ok && prev_internet != Some(false) {
            let sev = if assessment.status == Status::Critical {
                Severity::Critical
            } else {
                Severity::Warning
            };
            self.log_event(
                now,
                EventCategory::Network,
                sev,
                "network",
                assessment.diagnosis.clone(),
                Some("net_outage_start"),
                Some(Self::net_meta(&sample)),
                None,
            )
            .await;
            logged = true;
            self.notify(
                now,
                "network_instability",
                "Internet connection interrupted",
                assessment.diagnosis.clone(),
            );
        } else if assessment.status != Status::Healthy
            && (prev_status != Some(assessment.status)
                || (assessment.status == Status::Critical && prev_status == Some(Status::Warning)))
        {
            let kind = if !sample.gateway_ok {
                "net_gateway_down"
            } else if assessment.status == Status::Critical {
                "net_critical"
            } else {
                "net_warning"
            };
            let sev = if assessment.status == Status::Critical {
                Severity::Critical
            } else {
                Severity::Warning
            };
            self.log_event(
                now,
                EventCategory::Network,
                sev,
                "network",
                assessment.diagnosis.clone(),
                Some(kind),
                Some(Self::net_meta(&sample)),
                None,
            )
            .await;
            logged = true;
            // Quality warnings (gateway and internet still answer) are logged and shown in the
            // UI without a toast. A toast is sent only for a confirmed Critical quality problem.
            let quality_only = sample.gateway_ok && sample.internet_ok;
            let notify_ok = !unconfirmed && (!quality_only || assessment.status == Status::Critical);
            if notify_ok && (prev_status != Some(Status::Critical) || sev == Severity::Critical) {
                self.notify(
                    now,
                    "network_instability",
                    if sev == Severity::Critical {
                        "Critical network instability"
                    } else {
                        "Network instability detected"
                    },
                    assessment.diagnosis.clone(),
                );
            }
        } else if assessment.status == Status::Healthy
            && matches!(prev_status, Some(Status::Warning) | Some(Status::Critical))
            && sample.internet_ok
        {
            self.log_event(
                now,
                EventCategory::Network,
                Severity::Info,
                "network",
                "Network quality is stable again.",
                Some("net_recovered"),
                Some(Self::net_meta(&sample)),
                None,
            )
            .await;
            logged = true;
        }

        self.net_status = Some(assessment.status);
        self.net_label = assessment.label;
        self.net_diagnosis = assessment.diagnosis;
        self.net_latest = Some(sample.clone());
        self.net_last_check_at = Some(now);
        repo::insert_network_sample(&self.db.pool, now, &sample, assessment.status.as_str()).await;
        if logged && self.incident.is_some() {
            self.diagnosis_dirty = true;
        }
    }

    pub fn set_speed_test_result(&mut self, now: DateTime<Utc>, mbps: Option<f64>) {
        self.last_speed_test_at = Some(now);
        self.last_speed_test_mbps = mbps;
    }

    // -----------------------------------------------------------------------
    // Windows Event Log evidence
    // -----------------------------------------------------------------------

    pub async fn note_os_events(&mut self, now: DateTime<Utc>, events: Vec<OsEventInfo>) {
        if self.paused {
            return;
        }
        for ev in events {
            let key = format!("{}:{}:{}", ev.event_id, ev.ts, ev.device_instance_id.clone().unwrap_or_default());
            if !self.os_seen.insert(key) {
                continue;
            }
            self.os_events.push_front(ev.clone());
            while self.os_events.len() > 60 {
                self.os_events.pop_back();
            }
            let dev = match &ev.device_instance_id {
                Some(d) => d.to_lowercase(),
                None => continue,
            };
            let target = match self.preferred() {
                Some(t) => t.clone(),
                None => continue,
            };
            let target_id = target.instance_id.to_lowercase();
            // Match the device instance, or the VID/PID prefix for USB cameras.
            let vid_pid = target_id.split('\\').take(2).collect::<Vec<_>>().join("\\");
            let matches = dev == target_id
                || (!vid_pid.is_empty() && dev.starts_with(&vid_pid) && target.is_insta360)
                || dev == target_id.replace('\\', "#");
            if !matches {
                continue;
            }
            match ev.kind.as_str() {
                "removed" => {
                    self.log_event(
                        now,
                        EventCategory::Device,
                        Severity::Warning,
                        "device",
                        format!("Windows Event Log: camera device deletion recorded (Kernel-PnP event {}).", ev.event_id),
                        Some("pnp_removed"),
                        Some(json!({"eventId": ev.event_id, "deviceInstanceId": ev.device_instance_id, "eventTime": ev.ts})),
                        None,
                    )
                    .await;
                }
                "problem" => {
                    self.log_event(
                        now,
                        EventCategory::Device,
                        Severity::Warning,
                        "device",
                        format!("Windows Event Log: camera device had a problem starting (Kernel-PnP event {}).", ev.event_id),
                        Some("pnp_problem"),
                        Some(json!({"eventId": ev.event_id, "deviceInstanceId": ev.device_instance_id, "eventTime": ev.ts})),
                        None,
                    )
                    .await;
                }
                "started" => {
                    // Only log device-start events while an incident is open to keep noise low.
                    if self.incident.is_some() {
                        self.log_event(
                            now,
                            EventCategory::Device,
                            Severity::Info,
                            "device",
                            format!("Windows Event Log: camera device started (Kernel-PnP event {}).", ev.event_id),
                            Some("pnp_started"),
                            Some(json!({"eventId": ev.event_id, "deviceInstanceId": ev.device_instance_id, "eventTime": ev.ts})),
                            None,
                        )
                        .await;
                    }
                }
                _ => {}
            }
        }
    }

    pub fn os_events(&self) -> Vec<OsEventInfo> {
        self.os_events.iter().cloned().collect()
    }

    // -----------------------------------------------------------------------
    // Recovery state machine
    // -----------------------------------------------------------------------

    async fn record_attempt(
        &mut self,
        now: DateTime<Utc>,
        level: i64,
        action: &str,
        outcome: &str,
        detail: &str,
    ) -> i64 {
        let incident_id = match &self.incident {
            Some(i) => i.row.id.clone(),
            None => return 0,
        };
        let id = repo::insert_recovery_attempt(&self.db.pool, &incident_id, level, action, now, outcome, detail).await;
        if outcome != "skipped" {
            self.recovery.last_attempt_at = Some(now);
        }
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Info,
            "recovery",
            format!("Recovery step: {action} → {outcome}. {detail}"),
            Some("recovery_attempt"),
            Some(json!({"level": level, "action": action, "outcome": outcome})),
            Some("Attempted"),
        )
        .await;
        id
    }

    async fn exhaust_recovery(&mut self, now: DateTime<Utc>) {
        let base = self.settings.recovery.cooldown_seconds as i64;
        let mult = 1i64 << self.recovery.cycles.min(3) as u32;
        let cooldown = base.saturating_mul(mult);
        let until = now + Duration::seconds(cooldown);
        self.recovery.state = RecoveryState::Cooldown;
        self.recovery.cooldown_until = Some(until);
        self.recovery.next_retry_at = Some(until);
        self.recovery.verify_due = None;
        self.recovery.pending_proposal = None;
        self.recovery.pending_attempt = None;
        if let Some(inc) = &mut self.incident {
            inc.row.status = "unresolved".into();
        }
        let attempts = self.recovery.attempts_this_cycle;
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Critical,
            "recovery",
            format!(
                "Automatic recovery was unsuccessful after {} attempt(s). Cooling down for {} s before any further automatic action.",
                attempts, cooldown
            ),
            Some("recovery_failed"),
            Some(json!({"attempts": attempts, "cooldownSeconds": cooldown})),
            Some("Recovery unsuccessful"),
        )
        .await;
        self.recompute_diagnosis(now).await;
        let name = self
            .preferred()
            .map(|d| d.friendly_name.clone())
            .unwrap_or_else(|| "Camera".into());
        let next_cycle = self.recovery.cycles < 1;
        self.notify(
            now,
            "recovery_unsuccessful",
            "Camera recovery unsuccessful",
            format!(
                "{name} could not be recovered automatically. {}",
                if next_cycle {
                    "CamGuard will try again after the cooldown."
                } else {
                    "Manual action is required. Check the cable, USB port or device in Device Manager."
                }
            ),
        );
        self.recovery.cycles += 1;
    }

    async fn enter_manual(&mut self, now: DateTime<Utc>, reason: &str) {
        self.recovery.state = RecoveryState::ManualRequired;
        self.recovery.next_retry_at = None;
        self.recovery.cooldown_until = None;
        self.recovery.verify_due = None;
        if let Some(inc) = &mut self.incident {
            inc.row.status = "manual_required".into();
        }
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Warning,
            "recovery",
            format!("Manual action required: {reason}"),
            Some("recovery_manual"),
            None,
            Some("Manual action required"),
        )
        .await;
        self.recompute_diagnosis(now).await;
    }

    async fn begin_controller_recovery(&mut self, now: DateTime<Utc>, incident_id: &str) {
        let max = self.settings.recovery.max_retries;
        if self.recovery.attempts_this_cycle >= max {
            self.exhaust_recovery(now).await;
            return;
        }
        let exe = self
            .controller
            .installed_path
            .clone()
            .or_else(|| controller::discover_executable(&self.settings));
        if exe.is_none() {
            self.record_attempt(
                now,
                2,
                "controller_recovery",
                "skipped",
                "Insta360 Link Controller is not installed, or its executable path is not configured.",
            )
            .await;
            self.recovery.attempts_this_cycle += 1;
            self.offer_or_exhaust(now, incident_id).await;
            return;
        }
        let exe = exe.unwrap_or_default();
        if !self.settings.recovery.controller_restart_allowed {
            self.record_attempt(
                now,
                2,
                "controller_recovery",
                "skipped",
                "Controller restart permission is disabled in Settings.",
            )
            .await;
            self.offer_or_exhaust(now, incident_id).await;
            return;
        }
        let running = self.controller.running;
        // Never restart a Controller that may be serving an active capture session: skip the
        // restart when another application is using the camera (meeting-safe or camera-in-use).
        if running && self.camera_in_use_by.is_some() {
            let detail = if self.meeting.safe_mode {
                "Meeting-safe policy: the camera appears to be used by an active session. The Controller was not restarted."
            } else {
                "Camera-in-use policy: another application is using the camera. The Controller was not restarted to avoid interrupting an active session."
            };
            self.record_attempt(now, 2, "controller_recovery", "skipped", detail).await;
            self.offer_or_exhaust(now, incident_id).await;
            return;
        }
        let action_name = if running { "controller_restart" } else { "controller_start" };
        let detail = if running {
            format!("Restarting Insta360 Link Controller: {exe}")
        } else {
            format!("Insta360 Link Controller is not running. Starting it: {exe}")
        };
        let attempt_id = repo::insert_recovery_attempt(&self.db.pool, incident_id, 2, action_name, now, "in_progress", &detail).await;
        self.recovery.attempts_this_cycle += 1;
        self.recovery.last_attempt_at = Some(now);
        self.recovery.pending_attempt = Some(attempt_id);
        self.recovery.action_sent_at = Some(now);
        self.recovery.state = RecoveryState::ControllerPending;
        self.recovery.next_retry_at = Some(now + Duration::seconds(25));
        self.controller.expected_restart = true;
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Info,
            "recovery",
            format!("Controller recovery started: {}", if running { "controlled restart" } else { "start" }),
            Some("recovery_attempt"),
            Some(json!({"level": 2, "action": action_name})),
            Some("In progress"),
        )
        .await;
        if running {
            self.actions.push(SystemAction::RestartController {
                incident_id: Some(incident_id.to_string()),
                attempt_id: Some(attempt_id),
                exe,
                pids: self.controller.pids.clone(),
            });
        } else {
            self.actions.push(SystemAction::StartController {
                incident_id: Some(incident_id.to_string()),
                attempt_id: Some(attempt_id),
                exe,
            });
        }
    }

    async fn offer_or_exhaust(&mut self, now: DateTime<Utc>, incident_id: &str) {
        if self.settings.recovery.advanced_usb_recovery_allowed {
            if let Some(dev) = self.preferred().cloned() {
                if self.is_elevated {
                    let proposal = RecoveryProposal {
                        incident_id: incident_id.to_string(),
                        device_instance_id: dev.instance_id.clone(),
                        device_name: dev.friendly_name.clone(),
                        action: "Disable and re-enable this camera device in Windows".into(),
                        reason: "The camera did not return after passive and Controller recovery. This action briefly disables and re-enables only the selected camera device. It can interrupt the device for a few seconds. No other USB device is affected.".into(),
                        created_at: repo::ts_to_str(now),
                    };
                    self.recovery.pending_proposal = Some(proposal);
                    self.recovery.state = RecoveryState::AdvancedPending;
                    self.recovery.next_retry_at = None;
                    self.recovery.pending_attempt = None;
                    if let Some(inc) = &mut self.incident {
                        inc.row.status = "manual_required".into();
                    }
                    self.log_event(
                        now,
                        EventCategory::Recovery,
                        Severity::Warning,
                        "recovery",
                        format!(
                            "Advanced device recovery proposed for {} ({}). Waiting for user confirmation.",
                            dev.friendly_name, dev.instance_id
                        ),
                        Some("recovery_proposed"),
                        Some(json!({"device": dev.friendly_name, "instanceId": dev.instance_id, "action": "device_disable_enable"})),
                        Some("Waiting for confirmation"),
                    )
                    .await;
                    self.recompute_diagnosis(now).await;
                    self.notify(
                        now,
                        "critical_incident",
                        "Action required: advanced camera recovery",
                        format!(
                            "{} did not return after automatic recovery. Open CamGuard to review the proposed device reset.",
                            dev.friendly_name
                        ),
                    );
                    return;
                } else {
                    self.record_attempt(
                        now,
                        3,
                        "device_disable_enable",
                        "skipped",
                        "Administrator privileges are required for advanced device recovery. Start CamGuard as administrator to use it.",
                    )
                    .await;
                }
            }
        }
        self.exhaust_recovery(now).await;
    }

    pub async fn apply_action_outcome(&mut self, now: DateTime<Utc>, outcome: ActionOutcome) {
        if let Some(id) = outcome.attempt_id {
            repo::finish_recovery_attempt(
                &self.db.pool,
                id,
                now,
                if outcome.ok { "success" } else { "failed" },
                &outcome.detail,
            )
            .await;
        }
        self.controller.expected_restart = false;
        self.recovery.action_sent_at = None;
        if outcome.ok && matches!(outcome.action.as_str(), "controller_restart" | "controller_start") {
            let today = now.date_naive();
            if self.controller.restarts_day != today {
                self.controller.restarts_day = today;
                self.controller.restarts_today = 0;
            }
            self.controller.restarts_today += 1;
            self.controller.last_restart_at = Some(now);
        }
        let (label, kind) = match (outcome.action.as_str(), outcome.ok) {
            ("controller_restart", true) => ("Controller restart", "controller_restart_ok"),
            ("controller_restart", false) => ("Controller restart", "controller_restart_failed"),
            ("controller_start", true) => ("Controller start", "controller_start_ok"),
            ("controller_start", false) => ("Controller start", "controller_start_failed"),
            ("device_disable_enable", true) => ("Device reset", "device_reset_ok"),
            ("device_disable_enable", false) => ("Device reset", "device_reset_failed"),
            (_, true) => ("Recovery action", "recovery_action_ok"),
            (_, false) => ("Recovery action", "recovery_action_failed"),
        };
        self.log_event(
            now,
            EventCategory::Recovery,
            if outcome.ok { Severity::Info } else { Severity::Warning },
            "recovery",
            format!(
                "{label} {}: {}",
                if outcome.ok { "succeeded" } else { "failed" },
                outcome.detail
            ),
            Some(kind),
            Some(json!({"ok": outcome.ok, "action": outcome.action})),
            Some(if outcome.ok { "Action completed" } else { "Action failed" }),
        )
        .await;

        let is_current = outcome.incident_id.is_some()
            && outcome.incident_id == self.recovery.incident_id
            && matches!(
                self.recovery.state,
                RecoveryState::ControllerPending | RecoveryState::AdvancedExecuting
            );
        if is_current {
            self.recovery.pending_attempt = None;
            if outcome.ok {
                self.recovery.state = RecoveryState::VerifyingReturn;
                let wait = if outcome.action == "device_disable_enable" { 6 } else { 4 };
                self.recovery.verify_due = Some(now + Duration::seconds(wait));
                self.recovery.next_retry_at = self.recovery.verify_due;
            } else {
                self.after_action_failed(now).await;
            }
        }
        self.refresh_camera_status(now);
    }

    async fn after_action_failed(&mut self, now: DateTime<Utc>) {
        let incident_id = match &self.incident {
            Some(i) => i.row.id.clone(),
            None => return,
        };
        if self.recovery.attempts_this_cycle >= self.settings.recovery.max_retries {
            self.exhaust_recovery(now).await;
        } else {
            self.offer_or_exhaust(now, &incident_id).await;
        }
    }

    pub async fn tick(&mut self, now: DateTime<Utc>) {
        if self.paused {
            return;
        }
        if self
            .last_prune_at
            .map(|t| now - t >= Duration::minutes(30))
            .unwrap_or(true)
        {
            self.last_prune_at = Some(now);
            let (events, samples) = repo::prune(
                &self.db.pool,
                self.settings.logging.retention_days as i64,
                self.settings.logging.sample_retention_hours as i64,
                now,
            )
            .await;
            if events + samples > 0 {
                log_info!("retention", "Pruned {events} events and {samples} network samples");
            }
        }
        if self
            .last_stats_refresh
            .map(|t| now - t >= Duration::seconds(30))
            .unwrap_or(true)
        {
            self.refresh_recovery_stats(now).await;
        }
        if let Some(t) = self.just_recovered_until {
            if now > t {
                self.just_recovered_until = None;
            }
        }
        self.last_status_now = now;

        if self.incident.is_none() {
            self.refresh_camera_status(now);
            return;
        }
        if self.diagnosis_dirty {
            self.recompute_diagnosis(now).await;
        }
        let incident_id = self.incident.as_ref().map(|i| i.row.id.clone()).unwrap_or_default();

        // Process every state transition that is due at this instant (catch-up loop).
        for _ in 0..8 {
            let before = self.recovery.state;
            match self.recovery.state {
            RecoveryState::PassiveWait => {
                if let Some(due) = self.recovery.passive_due {
                    if now >= due {
                        if self.recovery.attempts_this_cycle >= self.settings.recovery.max_retries {
                            self.exhaust_recovery(now).await;
                        } else {
                            self.record_attempt(
                                now,
                                1,
                                "passive_reenumerate",
                                "not_found",
                                "Camera did not return during the passive wait window.",
                            )
                            .await;
                            self.recovery.attempts_this_cycle += 1;
                            self.recovery.state = RecoveryState::Recheck;
                            self.recovery.next_retry_at = self.recovery.recheck_due;
                        }
                    }
                }
            }
            RecoveryState::Recheck => {
                if let Some(due) = self.recovery.recheck_due {
                    if now >= due {
                        if !self.settings.recovery.auto_recovery_enabled {
                            self.enter_manual(now, "Automatic recovery is disabled.").await;
                        } else if self.recovery.attempts_this_cycle >= self.settings.recovery.max_retries {
                            self.exhaust_recovery(now).await;
                        } else {
                            self.record_attempt(
                                now,
                                1,
                                "device_reenumerate",
                                "not_found",
                                "Camera is still not available after the second device check.",
                            )
                            .await;
                            self.recovery.attempts_this_cycle += 1;
                            self.recovery.state = RecoveryState::ControllerRecovery;
                            self.recovery.next_retry_at = self.recovery.controller_due;
                        }
                    }
                }
            }
            RecoveryState::ControllerRecovery => {
                if let Some(due) = self.recovery.controller_due {
                    if now >= due {
                        self.begin_controller_recovery(now, &incident_id).await;
                    }
                }
            }
            RecoveryState::ControllerPending | RecoveryState::AdvancedExecuting => {
                if let Some(sent) = self.recovery.action_sent_at {
                    if now - sent > Duration::seconds(25) {
                        log_warn!("recovery", "Recovery action timed out waiting for its result");
                        self.recovery.action_sent_at = None;
                        self.controller.expected_restart = false;
                        let attempt = self.recovery.pending_attempt.take();
                        let action = if self.recovery.state == RecoveryState::AdvancedExecuting {
                            "device_disable_enable"
                        } else {
                            "controller_restart"
                        };
                        let outcome = ActionOutcome {
                            incident_id: self.recovery.incident_id.clone(),
                            attempt_id: attempt,
                            action: action.to_string(),
                            ok: false,
                            detail: "The action did not report a result within 25 seconds.".into(),
                        };
                        self.apply_action_outcome(now, outcome).await;
                    }
                }
            }
            RecoveryState::VerifyingReturn => {
                if let Some(due) = self.recovery.verify_due {
                    if now >= due {
                        if self.recovery.attempts_this_cycle >= self.settings.recovery.max_retries {
                            self.exhaust_recovery(now).await;
                        } else {
                            self.offer_or_exhaust(now, &incident_id).await;
                        }
                    }
                }
            }
            RecoveryState::AdvancedPending => {}
            RecoveryState::Cooldown => {
                if let Some(until) = self.recovery.cooldown_until {
                    if now >= until {
                        if self.settings.recovery.auto_recovery_enabled && self.recovery.cycles < 2 {
                            self.recovery.cycles += 1;
                            self.recovery.attempts_this_cycle = 0;
                            let r = self.settings.recovery.clone();
                            self.recovery.passive_due = Some(now + Duration::seconds(r.passive_wait_seconds as i64));
                            self.recovery.recheck_due =
                                Some(now + Duration::seconds((r.passive_wait_seconds + r.recheck_wait_seconds) as i64));
                            self.recovery.controller_due = Some(now + Duration::seconds(
                                r.controller_recovery_after_seconds.max(r.passive_wait_seconds + r.recheck_wait_seconds + 1) as i64,
                            ));
                            self.recovery.cooldown_until = None;
                            self.recovery.next_retry_at = self.recovery.passive_due;
                            self.recovery.state = RecoveryState::PassiveWait;
                            if let Some(inc) = &mut self.incident {
                                inc.row.status = "open".into();
                            }
                            let cycle = self.recovery.cycles;
                            self.log_event(
                                now,
                                EventCategory::Recovery,
                                Severity::Info,
                                "recovery",
                                format!("Recovery cycle {cycle} started after the cooldown."),
                                Some("recovery_cycle_started"),
                                None,
                                Some("Monitoring"),
                            )
                            .await;
                        } else {
                            self.enter_manual(
                                now,
                                "Automatic recovery stopped after repeated unsuccessful attempts. Check the cable, USB port or device in Device Manager.",
                            )
                            .await;
                        }
                    }
                }
            }
            RecoveryState::ManualRequired | RecoveryState::Idle => {}
            }
            if self.recovery.state == before {
                break;
            }
        }
        self.refresh_camera_status(now);
    }

    pub async fn approve_recovery(&mut self, now: DateTime<Utc>, incident_id: &str, approve: bool) -> ActionResult {
        let proposal = match &self.recovery.pending_proposal {
            Some(p) if p.incident_id == incident_id => p.clone(),
            _ => return ActionResult::err("There is no pending recovery proposal for this incident."),
        };
        if !approve {
            self.recovery.pending_proposal = None;
            self.log_event(
                now,
                EventCategory::Recovery,
                Severity::Info,
                "recovery",
                "Advanced device recovery was declined by the user.",
                Some("recovery_declined"),
                None,
                Some("Declined"),
            )
            .await;
            self.enter_manual(now, "Advanced device recovery was declined.").await;
            self.refresh_camera_status(now);
            return ActionResult::ok("Advanced recovery cancelled.");
        }
        if !self.is_elevated {
            return ActionResult::err(
                "Administrator privileges are required. Exit CamGuard, start it as administrator, and try again.",
            );
        }
        let attempt_id = repo::insert_recovery_attempt(
            &self.db.pool,
            incident_id,
            3,
            "device_disable_enable",
            now,
            "in_progress",
            &format!("Disabling and re-enabling {} ({})", proposal.device_name, proposal.device_instance_id),
        )
        .await;
        self.recovery.attempts_this_cycle += 1;
        self.recovery.last_attempt_at = Some(now);
        self.recovery.pending_attempt = Some(attempt_id);
        self.recovery.action_sent_at = Some(now);
        self.recovery.pending_proposal = None;
        self.recovery.state = RecoveryState::AdvancedExecuting;
        self.recovery.next_retry_at = Some(now + Duration::seconds(25));
        if let Some(inc) = &mut self.incident {
            if inc.row.id == incident_id && inc.row.status == "manual_required" {
                inc.row.status = "recovering".into();
            }
        }
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Info,
            "recovery",
            format!("Advanced device recovery approved: disable and re-enable {}.", proposal.device_name),
            Some("recovery_approved"),
            Some(json!({"instanceId": proposal.device_instance_id})),
            Some("In progress"),
        )
        .await;
        self.actions.push(SystemAction::ToggleDevice {
            incident_id: Some(incident_id.to_string()),
            attempt_id: Some(attempt_id),
            instance_id: proposal.device_instance_id,
            device_name: proposal.device_name,
        });
        self.refresh_camera_status(now);
        ActionResult::ok("Device reset started. This can take several seconds.")
    }

    pub async fn manual_restart_controller(&mut self, now: DateTime<Utc>) -> ActionResult {
        let exe = self
            .controller
            .installed_path
            .clone()
            .or_else(|| controller::discover_executable(&self.settings));
        let exe = match exe {
            Some(e) => e,
            None => {
                return ActionResult::err(
                    "Insta360 Link Controller was not found. Set its executable path in Settings.",
                )
            }
        };
        if self.controller.running && self.camera_in_use_by.is_some() {
            return ActionResult::err(format!(
                "The camera is currently in use by {}. Restarting the Controller now could interrupt an active session.",
                self.camera_in_use_by.clone().unwrap_or_default()
            ));
        }
        let running = self.controller.running;
        let incident_id = self.incident.as_ref().map(|i| i.row.id.clone());
        let attempt_id = if let Some(iid) = &incident_id {
            Some(
                repo::insert_recovery_attempt(
                    &self.db.pool,
                    iid,
                    2,
                    if running { "controller_restart_manual" } else { "controller_start_manual" },
                    now,
                    "in_progress",
                    "Manual Controller restart requested by the user.",
                )
                .await,
            )
        } else {
            None
        };
        if incident_id.is_some() {
            self.recovery.last_attempt_at = Some(now);
        }
        self.controller.expected_restart = true;
        if running {
            self.actions.push(SystemAction::RestartController {
                incident_id: incident_id.clone(),
                attempt_id,
                exe,
                pids: self.controller.pids.clone(),
            });
        } else {
            self.actions.push(SystemAction::StartController {
                incident_id: incident_id.clone(),
                attempt_id,
                exe,
            });
        }
        let pending = incident_id.is_some() && incident_id == self.recovery.incident_id;
        if pending {
            self.recovery.pending_attempt = attempt_id;
            self.recovery.action_sent_at = Some(now);
            self.recovery.state = RecoveryState::ControllerPending;
            self.recovery.pending_proposal = None;
            self.recovery.next_retry_at = Some(now + Duration::seconds(25));
        }
        self.log_event(
            now,
            EventCategory::Recovery,
            Severity::Info,
            "recovery",
            if running {
                "Manual Controller restart requested."
            } else {
                "Manual Controller start requested."
            },
            Some("recovery_manual_request"),
            Some(json!({"running": running})),
            Some("Requested"),
        )
        .await;
        ActionResult::ok(if running {
            "Restart requested. The Controller will be restarted."
        } else {
            "Start requested."
        })
    }

    pub async fn set_paused(&mut self, now: DateTime<Utc>, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        // The averaging window must not carry over across a pause: after resume, quality
        // readings start from a fresh window.
        self.net_recent.clear();
        self.log_event(
            now,
            EventCategory::System,
            Severity::Info,
            "monitoring",
            if paused { "Monitoring paused by the user." } else { "Monitoring resumed." },
            Some(if paused { "monitoring_paused" } else { "monitoring_resumed" }),
            None,
            None,
        )
        .await;
        self.refresh_camera_status(now);
    }

    pub async fn select_preferred_camera(&mut self, now: DateTime<Utc>, instance_id: &str) -> ActionResult {
        let Some(dev) = self.known_devices.iter().find(|d| d.instance_id == instance_id).cloned() else {
            return ActionResult::err("Unknown camera device.");
        };
        self.settings.camera.preferred_camera_instance_id = Some(dev.instance_id.clone());
        for d in self.known_devices.iter_mut() {
            d.is_preferred = d.instance_id == dev.instance_id;
        }
        if let Ok(json) = serde_json::to_string(&self.settings) {
            repo::save_setting(&self.db.pool, "app_settings", &json, now).await.ok();
        }
        self.log_event(
            now,
            EventCategory::Camera,
            Severity::Info,
            "camera",
            format!("Preferred camera changed to {}", dev.friendly_name),
            Some("camera_selected"),
            Some(json!({"instanceId": dev.instance_id})),
            None,
        )
        .await;
        self.camera_present = dev.present;
        self.stream = StreamInfo::default();
        self.last_verify_at = None;
        self.verify_failures = 0;
        self.refresh_camera_status(now);
        ActionResult::ok(format!("Preferred camera set to {}.", dev.friendly_name))
    }

    /// Apply new settings and persist them. Returns an error message for invalid values.
    pub async fn update_settings(&mut self, now: DateTime<Utc>, mut settings: Settings) -> Result<Settings, String> {
        settings.normalize(&self.default_export_dir)?;
        self.settings = settings;
        if let Ok(json) = serde_json::to_string(&self.settings) {
            repo::save_setting(&self.db.pool, "app_settings", &json, now).await.ok();
        }
        // Refresh controller discovery when the configuration changed.
        self.last_controller_discovery = None;
        if let Some(path) = controller::discover_executable(&self.settings) {
            self.controller.installed = true;
            if self.controller.installed_path.is_none() {
                self.controller.installed_path = Some(path);
            }
        }
        // A pending advanced proposal is void when advanced recovery is switched off.
        if !self.settings.recovery.advanced_usb_recovery_allowed
            && self.recovery.state == RecoveryState::AdvancedPending
        {
            self.recovery.pending_proposal = None;
            if self.incident.is_some() {
                self.enter_manual(now, "Advanced device recovery was disabled in Settings.").await;
            } else {
                self.recovery.finish_success(now);
            }
        }
        // Re-evaluate meeting safe mode with the new setting.
        self.meeting.safe_mode = self.settings.recovery.meeting_safe_mode && self.meeting.active;
        self.refresh_camera_status(now);
        Ok(self.settings.clone())
    }

    pub fn take_actions(&mut self) -> Vec<SystemAction> {
        std::mem::take(&mut self.actions)
    }

    pub fn take_notifications(&mut self) -> Vec<PendingNotification> {
        std::mem::take(&mut self.notifier.pending)
    }

    // -----------------------------------------------------------------------
    // Snapshot for the UI
    // -----------------------------------------------------------------------

    pub fn snapshot(&self, now: DateTime<Utc>) -> Snapshot {
        let preferred_id = self.settings.camera.preferred_camera_instance_id.clone();
        let devices: Vec<CameraDevice> = self
            .known_devices
            .iter()
            .map(|d| {
                let mut d = d.clone();
                d.is_preferred = preferred_id.as_deref() == Some(d.instance_id.as_str());
                d
            })
            .collect();
        let preferred = devices.iter().find(|d| d.is_preferred).cloned();

        let (controller_status, controller_label) = if !self.controller.installed {
            (Status::Unknown, "Not installed".to_string())
        } else if self.controller.running {
            (Status::Healthy, "Running".to_string())
        } else if self
            .controller
            .crashed_at
            .map(|t| now - t < Duration::minutes(10))
            .unwrap_or(false)
        {
            (Status::Warning, "Stopped unexpectedly".to_string())
        } else if self.controller.last_exit_at.is_some() {
            (Status::Monitoring, "Not running".to_string())
        } else {
            (Status::Unknown, "Not detected yet".to_string())
        };
        let controller = ControllerInfo {
            installed: self.controller.installed,
            installed_path: self.controller.installed_path.clone(),
            running: self.controller.running,
            processes: self.controller.processes.clone(),
            status: controller_status,
            status_label: controller_label,
            last_start_at: self.controller.last_start_at.map(repo::ts_to_str),
            last_exit_at: self.controller.last_exit_at.map(repo::ts_to_str),
            restarts_today: self.controller.restarts_today,
            last_restart_at: self.controller.last_restart_at.map(repo::ts_to_str),
            auto_restart: self.settings.recovery.controller_restart_allowed,
        };

        let camera = CameraSection {
            devices: devices.clone(),
            preferred: preferred.clone(),
            status: self.camera_status,
            status_label: self.camera_status_label.clone(),
            present: self.camera_present,
            stream: self.stream.clone(),
            controller: controller.clone(),
            last_disconnect_at: self.last_disconnect_at.map(repo::ts_to_str),
            disconnects_today: self.disconnects_today,
            verification_enabled: self.settings.camera.verification_enabled,
            camera_in_use_by: self.camera_in_use_by.clone(),
        };

        let net_latest = self.net_latest.clone();
        let net_status = self.net_status.unwrap_or(Status::Unknown);
        let network = NetworkSection {
            status: net_status,
            status_label: if self.net_status.is_some() {
                self.net_label.clone()
            } else {
                "Waiting for first check".into()
            },
            interface_name: net_latest.as_ref().and_then(|s| s.interface_name.clone()),
            interface_description: net_latest.as_ref().and_then(|s| s.interface_description.clone()),
            interface_type: net_latest
                .as_ref()
                .map(|s| s.interface_type.clone())
                .unwrap_or_else(|| "none".into()),
            gateway: net_latest.as_ref().and_then(|s| s.gateway.clone()),
            gateway_reachable: net_latest.as_ref().map(|s| s.gateway_ok),
            internet_available: net_latest.as_ref().map(|s| s.internet_ok),
            dns_ok: net_latest.as_ref().map(|s| s.dns_ok),
            https_ok: net_latest.as_ref().map(|s| s.https_ok),
            latency_ms: net_latest.as_ref().and_then(|s| s.latency_ms.map(|v| (v * 10.0).round() / 10.0)),
            jitter_ms: net_latest.as_ref().and_then(|s| s.jitter_ms.map(|v| (v * 10.0).round() / 10.0)),
            loss_pct: net_latest.as_ref().map(|s| (s.loss_pct * 10.0).round() / 10.0),
            dns_ms: net_latest.as_ref().and_then(|s| s.dns_ms.map(|v| v.round())),
            https_ms: net_latest.as_ref().and_then(|s| s.https_ms.map(|v| v.round())),
            diagnosis: self.net_diagnosis.clone(),
            last_outage_at: self.last_outage_at.map(repo::ts_to_str),
            last_outage_duration_ms: self.last_outage_duration_ms,
            outages_today: self.outages_today,
            last_check_at: self.net_last_check_at.map(repo::ts_to_str),
            thresholds: self.settings.network.thresholds.clone(),
            interval_ms: self.settings.network.interval_ms,
            last_speed_test_at: self.last_speed_test_at.map(repo::ts_to_str),
            last_speed_test_mbps: self.last_speed_test_mbps,
        };

        let recovery = RecoverySection {
            state: self.recovery.state.as_str().to_string(),
            state_label: self.recovery.state.label().to_string(),
            active_incident_id: self.incident.as_ref().map(|i| i.row.id.clone()),
            last_attempt_at: self.recovery.last_attempt_at.map(repo::ts_to_str),
            last_success_at: self.recovery.last_success_at.map(repo::ts_to_str),
            attempts_total: self.recovery.attempts_total,
            successes: self.recovery.successes,
            success_rate: self.recovery.success_rate,
            pending_proposal: self.recovery.pending_proposal.clone(),
            next_retry_at: self.recovery.next_retry_at.map(repo::ts_to_str),
            auto_recovery_enabled: self.settings.recovery.auto_recovery_enabled,
            controller_restart_allowed: self.settings.recovery.controller_restart_allowed,
            advanced_recovery_allowed: self.settings.recovery.advanced_usb_recovery_allowed,
            is_elevated: self.is_elevated,
            controller_recovery_available: self.controller.installed,
            advanced_recovery_available: self.is_elevated,
        };

        let meeting = self.meeting.clone();

        Snapshot {
            generated_at: repo::ts_to_str(now),
            monitoring: MonitoringSection {
                paused: self.paused,
                simulation: self.settings.simulation_mode,
                started_at: repo::ts_to_str(self.started_at),
            },
            camera,
            meeting,
            network,
            resources: self.resources.clone(),
            recovery,
            active_incident: self.incident.as_ref().map(|i| i.row.to_summary()),
            recent_events: self.recent_events.iter().cloned().collect(),
            recent_incidents: self.recent_incidents.iter().cloned().collect(),
        }
    }
}

