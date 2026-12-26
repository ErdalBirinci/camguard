//! Simulation layer used when Simulation Mode is enabled in Settings and by tests.
//! It contains no fake production data: real mode never reads this state.

use std::sync::Mutex;

use chrono::Utc;

use crate::camera::mock::{MOCK_FRIENDLY_NAME, MOCK_INSTANCE_ID};
use crate::camera::EnumeratedCamera;
use crate::models::{NetworkSample, ProcInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimNetworkMode {
    Normal,
    Instability,
    Outage,
    GatewayDown,
}

#[derive(Debug, Clone)]
pub struct SimInner {
    pub camera_present: bool,
    pub stream_ok: bool,
    pub controller_running: bool,
    pub network_mode: SimNetworkMode,
}

pub struct SimState {
    inner: Mutex<SimInner>,
}

impl Default for SimState {
    fn default() -> Self {
        SimState {
            inner: Mutex::new(SimInner {
                camera_present: true,
                stream_ok: true,
                controller_running: true,
                network_mode: SimNetworkMode::Normal,
            }),
        }
    }
}

impl SimState {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SimInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn enumerate(&self) -> Vec<EnumeratedCamera> {
        let s = self.lock();
        if !s.camera_present {
            return Vec::new();
        }
        vec![simulated_camera()]
    }

    pub fn verify_stream(&self) -> crate::camera::StreamResult {
        let s = self.lock();
        if !s.camera_present {
            crate::camera::StreamResult::Failed("Simulated device is not present".into())
        } else if s.stream_ok {
            crate::camera::StreamResult::Verified("A frame was delivered by the simulated capture stack".into())
        } else {
            crate::camera::StreamResult::Failed("Simulated frame capture failure".into())
        }
    }

    pub fn processes(&self, settings: &crate::settings::Settings) -> Vec<ProcInfo> {
        let s = self.lock();
        let mut procs = Vec::new();
        if s.controller_running {
            let name = settings
                .controller_process_names
                .first()
                .cloned()
                .unwrap_or_else(|| "Insta360 Link Controller.exe".into());
            procs.push(ProcInfo {
                name,
                exe: settings.controller_executable_path.clone(),
                pid: 4242,
            });
        }
        procs
    }

    pub fn network_sample(&self, settings: &crate::settings::NetworkSettings) -> NetworkSample {
        let mode = self.lock().network_mode;
        let now = Utc::now();
        let frac = now.timestamp_subsec_millis();
        let mut sample = NetworkSample {
            interface_name: Some("Wi-Fi (simulated)".into()),
            interface_description: Some("Simulated 5G broadband adapter".into()),
            interface_type: "wifi".into(),
            gateway: Some("192.168.10.1".into()),
            gateway_ok: true,
            internet_ok: true,
            dns_ok: true,
            https_ok: true,
            icmp_blocked: false,
            latency_ms: Some(22.0 + (frac % 8) as f64),
            latency_min_ms: Some(20.0),
            latency_max_ms: Some(30.0),
            jitter_ms: Some(2.0 + (frac % 5) as f64),
            loss_pct: 0.0,
            dns_ms: Some(14.0),
            https_ms: Some(120.0),
            tcp_ms: Some(30.0),
            probes_sent: 4,
            probes_lost: 0,
            https_target: Some(crate::network::CLOUDFLARE_ENDPOINT.into()),
            dns_target: crate::network::DNS_TARGET.into(),
        };
        match mode {
            SimNetworkMode::Normal => {}
            SimNetworkMode::Instability => {
                sample.latency_ms = Some(165.0 + (frac % 40) as f64);
                sample.latency_min_ms = Some(120.0);
                sample.latency_max_ms = Some(260.0);
                sample.jitter_ms = Some(48.0);
                sample.loss_pct = 4.0;
                sample.dns_ms = Some(90.0);
                sample.https_ms = Some(640.0);
                sample.tcp_ms = Some(180.0);
                sample.probes_lost = 1;
            }
            SimNetworkMode::Outage | SimNetworkMode::GatewayDown => {
                sample.gateway_ok = mode != SimNetworkMode::GatewayDown;
                sample.internet_ok = false;
                sample.dns_ok = false;
                sample.https_ok = false;
                sample.latency_ms = None;
                sample.latency_min_ms = None;
                sample.latency_max_ms = None;
                sample.jitter_ms = None;
                sample.loss_pct = 100.0;
                sample.dns_ms = None;
                sample.https_ms = None;
                sample.tcp_ms = None;
                sample.probes_lost = 4;
            }
        }
        if !settings.use_cloudflare {
            if let Some(url) = &settings.custom_https_url {
                sample.https_target = Some(url.clone());
            }
        }
        sample
    }

    pub fn apply(&self, action: &str) -> Result<String, String> {
        let mut s = self.lock();
        match action {
            "remove_camera" => {
                s.camera_present = false;
                Ok("Simulated camera removal.".into())
            }
            "restore_camera" => {
                s.camera_present = true;
                Ok("Simulated camera return.".into())
            }
            "fail_stream" => {
                s.stream_ok = false;
                Ok("Simulated stream capture failure.".into())
            }
            "fix_stream" => {
                s.stream_ok = true;
                Ok("Simulated stream capture restored.".into())
            }
            "crash_controller" => {
                s.controller_running = false;
                Ok("Simulated Controller crash.".into())
            }
            "start_controller" => {
                s.controller_running = true;
                Ok("Simulated Controller start.".into())
            }
            "network_instability" => {
                s.network_mode = SimNetworkMode::Instability;
                Ok("Simulated network instability.".into())
            }
            "network_outage" => {
                s.network_mode = SimNetworkMode::Outage;
                Ok("Simulated internet outage.".into())
            }
            "gateway_down" => {
                s.network_mode = SimNetworkMode::GatewayDown;
                Ok("Simulated gateway failure.".into())
            }
            "network_recover" => {
                s.network_mode = SimNetworkMode::Normal;
                Ok("Simulated network recovery.".into())
            }
            "reset" => {
                *s = SimInner {
                    camera_present: true,
                    stream_ok: true,
                    controller_running: true,
                    network_mode: SimNetworkMode::Normal,
                };
                Ok("Simulation reset.".into())
            }
            other => Err(format!("Unknown simulation action: {other}")),
        }
    }
}

/// Used by unit tests and Simulation Mode to build an enumerated camera.
pub fn simulated_camera() -> EnumeratedCamera {
    EnumeratedCamera {
        instance_id: MOCK_INSTANCE_ID.to_string(),
        friendly_name: MOCK_FRIENDLY_NAME.to_string(),
        manufacturer: Some("Insta360".into()),
        visible_to_capture_stack: Some(true),
    }
}
