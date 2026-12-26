//! Shared domain types for CamGuard. All types sent to the frontend use camelCase.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Healthy,
    Monitoring,
    Warning,
    Critical,
    Disconnected,
    Recovering,
    Recovered,
    Unverified,
    Unknown,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Healthy => "healthy",
            Status::Monitoring => "monitoring",
            Status::Warning => "warning",
            Status::Critical => "critical",
            Status::Disconnected => "disconnected",
            Status::Recovering => "recovering",
            Status::Recovered => "recovered",
            Status::Unverified => "unverified",
            Status::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventCategory {
    Camera,
    Device,
    Network,
    Controller,
    Meeting,
    Recovery,
    System,
    Resource,
}

impl EventCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventCategory::Camera => "camera",
            EventCategory::Device => "device",
            EventCategory::Network => "network",
            EventCategory::Controller => "controller",
            EventCategory::Meeting => "meeting",
            EventCategory::Recovery => "recovery",
            EventCategory::System => "system",
            EventCategory::Resource => "resource",
        }
    }
}

/// Diagnostic categories produced by the correlation engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Classification {
    NetworkInstability,
    UsbDeviceRemoval,
    CameraDriverFailure,
    ControllerProcessFailure,
    VideoCaptureFailure,
    ConferencingApplicationIssue,
    SystemResourcePressure,
    UnknownFailure,
}

impl Classification {
    pub fn as_str(&self) -> &'static str {
        match self {
            Classification::NetworkInstability => "NETWORK_INSTABILITY",
            Classification::UsbDeviceRemoval => "USB_DEVICE_REMOVAL",
            Classification::CameraDriverFailure => "CAMERA_DRIVER_FAILURE",
            Classification::ControllerProcessFailure => "CONTROLLER_PROCESS_FAILURE",
            Classification::VideoCaptureFailure => "VIDEO_CAPTURE_FAILURE",
            Classification::ConferencingApplicationIssue => "CONFERENCING_APPLICATION_ISSUE",
            Classification::SystemResourcePressure => "SYSTEM_RESOURCE_PRESSURE",
            Classification::UnknownFailure => "UNKNOWN_FAILURE",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Classification::NetworkInstability => "Network Instability",
            Classification::UsbDeviceRemoval => "USB Device Removal",
            Classification::CameraDriverFailure => "Camera Driver Failure",
            Classification::ControllerProcessFailure => "Controller Process Failure",
            Classification::VideoCaptureFailure => "Video Capture Failure",
            Classification::ConferencingApplicationIssue => "Conferencing Application Issue",
            Classification::SystemResourcePressure => "System Resource Pressure",
            Classification::UnknownFailure => "Unknown Failure",
        }
    }

    pub fn from_str(s: &str) -> Classification {
        match s {
            "NETWORK_INSTABILITY" => Classification::NetworkInstability,
            "USB_DEVICE_REMOVAL" => Classification::UsbDeviceRemoval,
            "CAMERA_DRIVER_FAILURE" => Classification::CameraDriverFailure,
            "CONTROLLER_PROCESS_FAILURE" => Classification::ControllerProcessFailure,
            "VIDEO_CAPTURE_FAILURE" => Classification::VideoCaptureFailure,
            "CONFERENCING_APPLICATION_ISSUE" => Classification::ConferencingApplicationIssue,
            "SYSTEM_RESOURCE_PRESSURE" => Classification::SystemResourcePressure,
            _ => Classification::UnknownFailure,
        }
    }
}

pub fn incident_status_label(status: &str) -> &'static str {
    match status {
        "open" => "Under investigation",
        "recovering" => "Recovering",
        "recovered" => "Recovered",
        "recovered_unverified" => "Recovered · stream unverified",
        "unresolved" => "Recovery unsuccessful",
        "manual_required" => "Manual action required",
        _ => "Unknown",
    }
}

// ---------------------------------------------------------------------------
// Camera
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraDevice {
    pub instance_id: String,
    pub friendly_name: String,
    pub manufacturer: Option<String>,
    pub is_insta360: bool,
    pub present: bool,
    pub is_preferred: bool,
    pub first_seen: String,
    pub last_seen: String,
    /// Whether the camera is visible to the Windows capture stack (Media Foundation).
    /// `None` means the capture stack could not be queried.
    pub visible_to_capture_stack: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    /// verified | unverified | unknown | failed | in_use
    pub state: String,
    pub detail: String,
    pub last_verified_at: Option<String>,
}

impl Default for StreamInfo {
    fn default() -> Self {
        StreamInfo {
            state: "unknown".into(),
            detail: "Stream not verified yet".into(),
            last_verified_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerInfo {
    pub installed: bool,
    pub installed_path: Option<String>,
    pub running: bool,
    pub processes: Vec<String>,
    pub status: Status,
    pub status_label: String,
    pub last_start_at: Option<String>,
    pub last_exit_at: Option<String>,
    pub restarts_today: u32,
    pub last_restart_at: Option<String>,
    pub auto_restart: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraSection {
    pub devices: Vec<CameraDevice>,
    pub preferred: Option<CameraDevice>,
    pub status: Status,
    pub status_label: String,
    pub present: bool,
    pub stream: StreamInfo,
    pub controller: ControllerInfo,
    pub last_disconnect_at: Option<String>,
    pub disconnects_today: u32,
    pub verification_enabled: bool,
    pub camera_in_use_by: Option<String>,
}

// ---------------------------------------------------------------------------
// Meeting
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingAppDetection {
    pub name: String,
    pub kind: String,
    pub running: bool,
    pub process: Option<String>,
    /// none | app_detected | potential | confirmed
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSection {
    pub active: bool,
    pub manual: bool,
    pub confidence: String,
    pub confidence_label: String,
    pub apps: Vec<MeetingAppDetection>,
    pub safe_mode: bool,
    pub since: Option<String>,
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkThresholds {
    pub latency_warn_ms: f64,
    pub latency_crit_ms: f64,
    pub jitter_warn_ms: f64,
    pub jitter_crit_ms: f64,
    pub loss_warn_pct: f64,
    pub loss_crit_pct: f64,
    pub outage_warn_seconds: f64,
    pub outage_crit_seconds: f64,
}

impl Default for NetworkThresholds {
    fn default() -> Self {
        NetworkThresholds {
            latency_warn_ms: 100.0,
            latency_crit_ms: 250.0,
            jitter_warn_ms: 30.0,
            jitter_crit_ms: 60.0,
            loss_warn_pct: 2.0,
            loss_crit_pct: 5.0,
            outage_warn_seconds: 3.0,
            outage_crit_seconds: 10.0,
        }
    }
}

/// Raw result of one network diagnostic cycle. Produced by the network backend
/// (real probes or the simulation layer).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSample {
    pub interface_name: Option<String>,
    pub interface_description: Option<String>,
    pub interface_type: String,
    pub gateway: Option<String>,
    pub gateway_ok: bool,
    pub internet_ok: bool,
    pub dns_ok: bool,
    pub https_ok: bool,
    pub icmp_blocked: bool,
    pub latency_ms: Option<f64>,
    pub latency_min_ms: Option<f64>,
    pub latency_max_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: f64,
    pub dns_ms: Option<f64>,
    pub https_ms: Option<f64>,
    pub tcp_ms: Option<f64>,
    pub probes_sent: u32,
    pub probes_lost: u32,
    pub https_target: Option<String>,
    pub dns_target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSection {
    pub status: Status,
    pub status_label: String,
    pub interface_name: Option<String>,
    pub interface_description: Option<String>,
    pub interface_type: String,
    pub gateway: Option<String>,
    pub gateway_reachable: Option<bool>,
    pub internet_available: Option<bool>,
    pub dns_ok: Option<bool>,
    pub https_ok: Option<bool>,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: Option<f64>,
    pub dns_ms: Option<f64>,
    pub https_ms: Option<f64>,
    pub diagnosis: String,
    pub last_outage_at: Option<String>,
    pub last_outage_duration_ms: Option<i64>,
    pub outages_today: u32,
    pub last_check_at: Option<String>,
    pub thresholds: NetworkThresholds,
    pub interval_ms: u64,
    pub last_speed_test_at: Option<String>,
    pub last_speed_test_mbps: Option<f64>,
}

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesSection {
    pub cpu_pct: Option<f64>,
    pub mem_pct: Option<f64>,
    pub mem_used_mb: Option<f64>,
    pub mem_total_mb: Option<f64>,
    pub pressure: bool,
    pub updated_at: Option<String>,
}

// ---------------------------------------------------------------------------
// Recovery
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryProposal {
    pub incident_id: String,
    pub device_instance_id: String,
    pub device_name: String,
    pub action: String,
    pub reason: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecoverySection {
    /// idle | passive_wait | recheck | controller_recovery | verifying | advanced_pending | cooldown | manual_required
    pub state: String,
    pub state_label: String,
    pub active_incident_id: Option<String>,
    pub last_attempt_at: Option<String>,
    pub last_success_at: Option<String>,
    pub attempts_total: u32,
    pub successes: u32,
    pub success_rate: Option<f64>,
    pub pending_proposal: Option<RecoveryProposal>,
    pub next_retry_at: Option<String>,
    pub auto_recovery_enabled: bool,
    pub controller_restart_allowed: bool,
    pub advanced_recovery_allowed: bool,
    pub is_elevated: bool,
    pub controller_recovery_available: bool,
    pub advanced_recovery_available: bool,
}

// ---------------------------------------------------------------------------
// Incidents & events
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosisFactor {
    pub category: String,
    pub label: String,
    pub confidence: f64,
    /// primary | contributing | excluded
    pub role: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncidentSummary {
    pub id: String,
    pub started_at: String,
    pub closed_at: Option<String>,
    pub classification: String,
    pub classification_label: String,
    pub status: String,
    pub status_label: String,
    pub summary: String,
    pub confidence: f64,
    pub camera_name: Option<String>,
    pub evidence_count: i64,
    pub acknowledged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventItem {
    pub id: String,
    pub ts: String,
    pub category: String,
    pub severity: String,
    pub component: String,
    pub message: String,
    pub metadata: Option<Value>,
    pub incident_id: Option<String>,
    pub recovery_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryAttempt {
    pub id: i64,
    pub incident_id: String,
    pub level: i64,
    pub action: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub outcome: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncidentDetail {
    pub incident: IncidentSummary,
    pub events: Vec<EventItem>,
    pub recovery_attempts: Vec<RecoveryAttempt>,
    pub factors: Vec<DiagnosisFactor>,
    pub report_text: String,
}

// ---------------------------------------------------------------------------
// Charts & lists
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkPoint {
    pub ts: String,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: Option<f64>,
    pub dns_ms: Option<f64>,
    pub https_ms: Option<f64>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraEventBucket {
    pub label: String,
    pub disconnects: i64,
    pub recoveries: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrequencyBucket {
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EventFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub severities: Option<Vec<String>>,
    pub categories: Option<Vec<String>>,
    pub components: Option<Vec<String>>,
    pub search: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct IncidentFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub statuses: Option<Vec<String>>,
    pub classifications: Option<Vec<String>>,
    pub search: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsEventInfo {
    pub event_id: u32,
    pub provider: String,
    pub level: String,
    pub message: String,
    pub device_instance_id: Option<String>,
    pub ts: String,
    /// Camera PnP event kind: "removed" | "started" | "problem" | "other"
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub subtitle: String,
    pub tauri_version: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub db_path: String,
    pub log_path: String,
    pub is_elevated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub ok: bool,
    pub message: String,
}

impl ActionResult {
    pub fn ok(message: impl Into<String>) -> Self {
        ActionResult { ok: true, message: message.into() }
    }
    pub fn err(message: impl Into<String>) -> Self {
        ActionResult { ok: false, message: message.into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedTestResult {
    pub ok: bool,
    pub download_mbps: Option<f64>,
    pub latency_ms: Option<f64>,
    pub bytes: Option<u64>,
    pub duration_ms: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub ok: bool,
    pub path: Option<String>,
    pub count: i64,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Snapshot
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitoringSection {
    pub paused: bool,
    pub simulation: bool,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub generated_at: String,
    pub monitoring: MonitoringSection,
    pub camera: CameraSection,
    pub meeting: MeetingSection,
    pub network: NetworkSection,
    pub resources: ResourcesSection,
    pub recovery: RecoverySection,
    pub active_incident: Option<IncidentSummary>,
    pub recent_events: Vec<EventItem>,
    pub recent_incidents: Vec<IncidentSummary>,
}

/// Process information passed from the monitoring runtime to the engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcInfo {
    pub name: String,
    pub exe: Option<String>,
    pub pid: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingAppConfig {
    pub name: String,
    pub kind: String,
    pub process_names: Vec<String>,
    pub enabled: bool,
}

impl MeetingAppConfig {
    pub fn new(name: &str, kind: &str, process_names: &[&str]) -> Self {
        MeetingAppConfig {
            name: name.to_string(),
            kind: kind.to_string(),
            process_names: process_names.iter().map(|s| s.to_string()).collect(),
            enabled: true,
        }
    }
}
