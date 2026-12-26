//! Application settings: defaults, validation and clamping.

use serde::{Deserialize, Serialize};

use crate::models::{MeetingAppConfig, NetworkThresholds};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationSettings {
    pub camera_disconnected: bool,
    pub camera_recovered: bool,
    pub network_instability: bool,
    pub controller_failure: bool,
    pub recovery_unsuccessful: bool,
    pub critical_incident: bool,
    pub dedup_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GeneralSettings {
    pub launch_on_startup: bool,
    pub start_minimized: bool,
    pub auto_start_monitoring: bool,
    pub minimize_to_tray: bool,
    pub start_controller_on_startup: bool,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        GeneralSettings {
            launch_on_startup: false,
            start_minimized: true,
            auto_start_monitoring: true,
            minimize_to_tray: true,
            start_controller_on_startup: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CameraSettings {
    pub preferred_camera_instance_id: Option<String>,
    /// Enumeration fallback interval. Device notifications still trigger immediate checks.
    pub poll_interval_ms: u64,
    /// How long a camera must be missing before a disconnection is confirmed (0–10000 ms).
    pub disconnect_debounce_ms: u64,
    pub verification_enabled: bool,
    pub verification_interval_ms: u64,
}

impl Default for CameraSettings {
    fn default() -> Self {
        CameraSettings {
            preferred_camera_instance_id: None,
            poll_interval_ms: 3000,
            disconnect_debounce_ms: 1500,
            verification_enabled: true,
            verification_interval_ms: 5000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkSettings {
    pub interval_ms: u64,
    pub thresholds: NetworkThresholds,
    pub use_cloudflare: bool,
    pub use_google: bool,
    pub custom_https_url: Option<String>,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        NetworkSettings {
            interval_ms: 5000,
            thresholds: NetworkThresholds::default(),
            use_cloudflare: true,
            use_google: true,
            custom_https_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecoverySettings {
    pub auto_recovery_enabled: bool,
    pub controller_restart_allowed: bool,
    pub advanced_usb_recovery_allowed: bool,
    pub max_retries: u32,
    pub cooldown_seconds: u64,
    pub passive_wait_seconds: u64,
    pub recheck_wait_seconds: u64,
    pub controller_recovery_after_seconds: u64,
    pub meeting_safe_mode: bool,
}

impl Default for RecoverySettings {
    fn default() -> Self {
        RecoverySettings {
            auto_recovery_enabled: true,
            controller_restart_allowed: true,
            advanced_usb_recovery_allowed: false,
            max_retries: 3,
            cooldown_seconds: 60,
            passive_wait_seconds: 3,
            recheck_wait_seconds: 5,
            controller_recovery_after_seconds: 15,
            meeting_safe_mode: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LoggingSettings {
    pub retention_days: u32,
    pub sample_retention_hours: u32,
    pub export_directory: String,
}

impl Default for LoggingSettings {
    fn default() -> Self {
        LoggingSettings {
            retention_days: 30,
            sample_retention_hours: 168,
            export_directory: String::new(),
        }
    }
}

impl Default for NotificationSettings {
    fn default() -> Self {
        NotificationSettings {
            camera_disconnected: true,
            camera_recovered: true,
            network_instability: true,
            controller_failure: true,
            recovery_unsuccessful: true,
            critical_incident: true,
            dedup_seconds: 120,
        }
    }
}

pub fn default_meeting_apps() -> Vec<MeetingAppConfig> {
    vec![
        MeetingAppConfig::new("Microsoft Teams", "teams", &["Teams.exe", "ms-teams.exe"]),
        MeetingAppConfig::new("Zoom", "zoom", &["Zoom.exe"]),
        MeetingAppConfig::new(
            "Google Chrome (possible Google Meet)",
            "browser",
            &["chrome.exe"],
        ),
        MeetingAppConfig::new(
            "Microsoft Edge (possible Teams / Meet)",
            "browser",
            &["msedge.exe"],
        ),
        MeetingAppConfig::new("OBS Studio", "studio", &["obs64.exe", "obs32.exe"]),
    ]
}

pub fn default_controller_process_names() -> Vec<String> {
    vec![
        "Insta360 Link Controller.exe".into(),
        "Insta360 Link.exe".into(),
        "LinkController.exe".into(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub general: GeneralSettings,
    pub camera: CameraSettings,
    pub network: NetworkSettings,
    pub recovery: RecoverySettings,
    pub logging: LoggingSettings,
    pub meeting_apps: Vec<MeetingAppConfig>,
    pub controller_process_names: Vec<String>,
    pub controller_executable_path: Option<String>,
    pub notifications: NotificationSettings,
    /// When true, CamGuard uses the built-in simulation layer instead of real devices and probes.
    pub simulation_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            general: GeneralSettings::default(),
            camera: CameraSettings::default(),
            network: NetworkSettings::default(),
            recovery: RecoverySettings::default(),
            logging: LoggingSettings::default(),
            meeting_apps: default_meeting_apps(),
            controller_process_names: default_controller_process_names(),
            controller_executable_path: None,
            notifications: NotificationSettings::default(),
            simulation_mode: false,
        }
    }
}

impl Settings {
    /// Validate and clamp every value. Returns a human readable error only for
    /// values that cannot be repaired automatically.
    pub fn normalize(&mut self, default_export_dir: &str) -> Result<(), String> {
        // Camera
        self.camera.poll_interval_ms = self.camera.poll_interval_ms.clamp(1000, 30_000);
        self.camera.disconnect_debounce_ms = self.camera.disconnect_debounce_ms.min(10_000);
        self.camera.verification_interval_ms = self.camera.verification_interval_ms.clamp(2000, 60_000);

        // Network
        self.network.interval_ms = self.network.interval_ms.clamp(2000, 60_000);
        let t = &mut self.network.thresholds;
        t.latency_warn_ms = t.latency_warn_ms.clamp(10.0, 5000.0);
        t.latency_crit_ms = t.latency_crit_ms.clamp(t.latency_warn_ms + 1.0, 10_000.0);
        t.jitter_warn_ms = t.jitter_warn_ms.clamp(1.0, 2000.0);
        t.jitter_crit_ms = t.jitter_crit_ms.clamp(t.jitter_warn_ms + 1.0, 5000.0);
        t.loss_warn_pct = t.loss_warn_pct.clamp(0.1, 50.0);
        t.loss_crit_pct = t.loss_crit_pct.clamp(t.loss_warn_pct + 0.1, 100.0);
        t.outage_warn_seconds = t.outage_warn_seconds.clamp(1.0, 120.0);
        t.outage_crit_seconds = t.outage_crit_seconds.clamp(t.outage_warn_seconds + 1.0, 600.0);
        if let Some(url) = &self.network.custom_https_url {
            let trimmed = url.trim().to_string();
            if trimmed.is_empty() {
                self.network.custom_https_url = None;
            } else {
                if !trimmed.starts_with("https://") {
                    return Err("Custom HTTPS endpoint must start with https://".into());
                }
                if trimmed.len() > 300 || trimmed.contains(char::is_whitespace) {
                    return Err("Custom HTTPS endpoint is not valid".into());
                }
                self.network.custom_https_url = Some(trimmed);
            }
        }
        if !self.network.use_cloudflare && !self.network.use_google && self.network.custom_https_url.is_none() {
            self.network.use_cloudflare = true;
        }

        // Recovery
        self.recovery.max_retries = self.recovery.max_retries.clamp(1, 5);
        self.recovery.cooldown_seconds = self.recovery.cooldown_seconds.clamp(10, 3600);
        self.recovery.passive_wait_seconds = self.recovery.passive_wait_seconds.clamp(1, 60);
        self.recovery.recheck_wait_seconds = self.recovery.recheck_wait_seconds.clamp(1, 120);
        self.recovery.controller_recovery_after_seconds =
            self.recovery.controller_recovery_after_seconds.clamp(5, 600);

        // Logging
        self.logging.retention_days = self.logging.retention_days.clamp(1, 365);
        self.logging.sample_retention_hours = self.logging.sample_retention_hours.clamp(1, 24 * 90);
        let dir = self.logging.export_directory.trim().to_string();
        self.logging.export_directory = if dir.is_empty() { default_export_dir.to_string() } else { dir };

        // Meeting apps & controller
        self.meeting_apps.retain(|a| !a.name.trim().is_empty() && !a.process_names.is_empty());
        for app in &mut self.meeting_apps {
            app.name = app.name.trim().to_string();
            app.kind = match app.kind.as_str() {
                "teams" | "zoom" | "browser" | "studio" | "other" => app.kind.clone(),
                _ => "other".into(),
            };
            app.process_names = app
                .process_names
                .iter()
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect();
        }
        self.controller_process_names = self
            .controller_process_names
            .iter()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        if self.controller_process_names.is_empty() {
            self.controller_process_names = default_controller_process_names();
        }
        if let Some(p) = &self.controller_executable_path {
            if p.trim().is_empty() {
                self.controller_executable_path = None;
            }
        }

        // Notifications
        self.notifications.dedup_seconds = self.notifications.dedup_seconds.clamp(10, 3600);

        Ok(())
    }
}
