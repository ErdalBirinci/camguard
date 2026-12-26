//! Camera watchdog backend. The real backend uses SetupAPI + Media Foundation.
//! Simulation Mode and tests build camera observations directly (see `monitoring::sim`).

pub mod mock;

use crate::models::CameraDevice;

#[derive(Debug, Clone)]
pub struct EnumeratedCamera {
    pub instance_id: String,
    pub friendly_name: String,
    pub manufacturer: Option<String>,
    /// Visible to the Media Foundation capture stack. None when it could not be checked.
    pub visible_to_capture_stack: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamResult {
    Verified(String),
    Failed(String),
    Unverified(String),
}

pub trait CameraBackend: Send + Sync {
    fn enumerate(&self) -> Result<Vec<EnumeratedCamera>, String>;
    fn verify_stream(&self, device: &CameraDevice) -> StreamResult;
}

pub fn is_insta360(friendly_name: &str, manufacturer: Option<&str>, instance_id: &str) -> bool {
    let n = friendly_name.to_lowercase();
    let m = manufacturer.unwrap_or("").to_lowercase();
    let id = instance_id.to_lowercase();
    n.contains("insta360")
        || m.contains("insta360")
        || id.contains("insta360")
        || (n.contains("link") && n.contains("2") && (n.contains("insta") || n.contains("arashi")))
}

/// Loose name comparison between SetupAPI friendly names and Media Foundation names.
pub fn names_match(a: &str, b: &str) -> bool {
    let a = a.trim().to_lowercase();
    let b = b.trim().to_lowercase();
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || a.contains(&b) || b.contains(&a)
}

pub struct WindowsCameraBackend;

impl CameraBackend for WindowsCameraBackend {
    fn enumerate(&self) -> Result<Vec<EnumeratedCamera>, String> {
        let raw = crate::windows::devices::enumerate_cameras()?;
        // Best-effort query of the Media Foundation capture stack. If it fails we report
        // "unknown" rather than guessing.
        let mf_names = crate::windows::mf::enumerate_names().ok();
        let result = raw
            .into_iter()
            .map(|r| {
                let visible = match &mf_names {
                    Some(names) => Some(names.iter().any(|n| names_match(n, &r.friendly_name))),
                    None => None,
                };
                EnumeratedCamera {
                    instance_id: r.instance_id,
                    friendly_name: r.friendly_name,
                    manufacturer: r.manufacturer,
                    visible_to_capture_stack: visible,
                }
            })
            .collect();
        Ok(result)
    }

    fn verify_stream(&self, device: &CameraDevice) -> StreamResult {
        match crate::windows::mf::verify_capture(Some(&device.friendly_name)) {
            Ok(msg) => StreamResult::Verified(msg),
            Err(e) => {
                let l = e.to_lowercase();
                if l.contains("access") || l.contains("in use") || l.contains("0x80070005") || l.contains("0xc00d3704") {
                    StreamResult::Unverified(format!("Camera is in use by another application ({e})"))
                } else {
                    StreamResult::Failed(e)
                }
            }
        }
    }
}
