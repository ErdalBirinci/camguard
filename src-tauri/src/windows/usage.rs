//! Registry helpers: camera usage detection (ConsentStore) and Insta360 Link
//! Controller installation discovery.

use std::path::{Path, PathBuf};

use winreg::enums::*;
use winreg::RegKey;

/// Returns the name of a running application that currently uses the webcam, if any.
///
/// Windows records `LastUsedTimeStart` and `LastUsedTimeStop` per application under
/// `HKCU\...\CapabilityAccessManager\ConsentStore\webcam`. A stop time of 0 means the
/// entry is still active, so CamGuard treats the camera as in use.
pub fn camera_in_use(running_process_names: &[String]) -> Option<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam")
        .ok()?;

    for sub in key.enum_keys().flatten() {
        if sub == "NonPackaged" {
            if let Ok(np) = key.open_subkey(&sub) {
                for app in np.enum_keys().flatten() {
                    if let Ok(app_key) = np.open_subkey(&app) {
                        if is_active(&app_key) {
                            return Some(nonpackaged_label(&app, running_process_names));
                        }
                    }
                }
            }
        } else if let Ok(app_key) = key.open_subkey(&sub) {
            if is_active(&app_key) {
                // Any active entry counts as "in use", even when the key (for example a
                // packaged app's family name) cannot be matched to a running process name.
                // This keeps CamGuard from opening a competing capture session.
                return Some(packaged_label(&sub, running_process_names));
            }
        }
    }
    None
}

fn is_active(key: &RegKey) -> bool {
    let start: u64 = key.get_value("LastUsedTimeStart").unwrap_or(0);
    let stop: u64 = key.get_value("LastUsedTimeStop").unwrap_or(0);
    start != 0 && stop == 0
}

/// Packaged apps are stored under their package family name (Name_PublisherId).
fn packaged_label(raw_key: &str, running: &[String]) -> String {
    let base = raw_key.split('_').next().unwrap_or(raw_key);
    let base_l = base.to_lowercase();
    for name in running {
        let stem = name.trim_end_matches(".exe").to_lowercase();
        if stem == base_l || base_l.starts_with(&stem) || stem.contains(&base_l) {
            return stem;
        }
    }
    base.to_string()
}

fn nonpackaged_label(raw_key: &str, running: &[String]) -> String {
    let exe_path = raw_key.replace('#', "\\");
    let stem = Path::new(&exe_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| raw_key.to_string());
    let stem_l = stem.to_lowercase();
    for name in running {
        if name.trim_end_matches(".exe").to_lowercase() == stem_l {
            return stem;
        }
    }
    stem
}

/// Find the Insta360 Link Controller executable through installed application records
/// and known install folders. No undocumented APIs are used.
pub fn find_insta360_controller() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    for (hive, path) in roots {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey(path) {
            for sub in key.enum_keys().flatten() {
                if let Ok(app) = key.open_subkey(&sub) {
                    let name: String = app.get_value("DisplayName").unwrap_or_default();
                    let lname = name.to_lowercase();
                    if !lname.contains("insta360") {
                        continue;
                    }
                    let icon: String = app.get_value("DisplayIcon").unwrap_or_default();
                    let exe = icon
                        .trim()
                        .trim_matches('"')
                        .split(',')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_matches('"')
                        .to_string();
                    if exe.to_lowercase().ends_with(".exe") && Path::new(&exe).exists() {
                        candidates.push(PathBuf::from(exe));
                    }
                    let loc: String = app.get_value("InstallLocation").unwrap_or_default();
                    if !loc.trim().is_empty() {
                        if let Some(found) = find_controller_exe(Path::new(loc.trim()), 2) {
                            candidates.push(found);
                        }
                    }
                }
            }
        }
    }

    let mut dirs = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(var) {
            let base = PathBuf::from(base);
            dirs.push(base.join("Insta360"));
            if var == "LOCALAPPDATA" {
                dirs.push(base.join("Programs").join("Insta360"));
            }
        }
    }
    for base in dirs {
        if let Some(found) = find_controller_exe(&base, 3) {
            candidates.push(found);
        }
    }
    candidates.into_iter().next()
}

fn find_controller_exe(dir: &Path, depth: u32) -> Option<PathBuf> {
    if depth == 0 || !dir.is_dir() {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
            continue;
        }
        let name = path.file_name()?.to_string_lossy().to_lowercase();
        if !name.ends_with(".exe") {
            continue;
        }
        let looks_like_controller = (name.contains("insta360") && name.contains("link"))
            || name.contains("linkcontroller");
        if looks_like_controller {
            return Some(path);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_controller_exe(&sub, depth - 1) {
            return Some(found);
        }
    }
    None
}
