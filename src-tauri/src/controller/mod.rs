//! Insta360 Link Controller monitoring and controlled restart.
//! Uses only process lists, installed application records and the configured executable path.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use crate::models::ProcInfo;
use crate::settings::Settings;

#[derive(Debug, Clone)]
pub struct ControllerRuntime {
    pub installed: bool,
    pub installed_path: Option<String>,
    pub running: bool,
    pub processes: Vec<String>,
    pub pids: Vec<u32>,
    pub last_start_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_exit_at: Option<chrono::DateTime<chrono::Utc>>,
    pub restarts_today: u32,
    pub restarts_day: chrono::NaiveDate,
    pub last_restart_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Set while an expected restart is in progress so the termination is not flagged as a crash.
    pub expected_restart: bool,
    pub was_running: bool,
    pub crashed_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl ControllerRuntime {
    pub fn new(installed_path: Option<String>) -> Self {
        ControllerRuntime {
            installed: installed_path.is_some(),
            installed_path,
            running: false,
            processes: Vec::new(),
            pids: Vec::new(),
            last_start_at: None,
            last_exit_at: None,
            restarts_today: 0,
            restarts_day: chrono::Utc::now().date_naive(),
            last_restart_at: None,
            expected_restart: false,
            was_running: false,
            crashed_at: None,
        }
    }
}

/// Discover the controller executable. The configured path wins, then installed-app records
/// and known install folders.
pub fn discover_executable(settings: &Settings) -> Option<String> {
    if let Some(p) = &settings.controller_executable_path {
        if std::path::Path::new(p).exists() {
            return Some(p.clone());
        }
    }
    crate::windows::usage::find_insta360_controller().map(|p| p.to_string_lossy().to_string())
}

/// Match running processes against the configured controller process names or executable path.
pub fn matching_processes<'a>(settings: &Settings, procs: &'a [ProcInfo], installed_path: Option<&str>) -> Vec<&'a ProcInfo> {
    let names: Vec<String> = settings
        .controller_process_names
        .iter()
        .map(|n| crate::meeting::exe_stem(n))
        .collect();
    let installed_stem = installed_path.map(crate::meeting::exe_stem);
    procs
        .iter()
        .filter(|p| {
            let stem = crate::meeting::exe_stem(&p.name);
            if names.iter().any(|n| *n == stem) {
                return true;
            }
            if let (Some(target), Some(exe)) = (&installed_stem, &p.exe) {
                if crate::meeting::exe_stem(exe) == *target {
                    return true;
                }
            }
            false
        })
        .collect()
}

/// Run a console helper without flashing a window.
fn hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
}

/// Image name (for example `Insta360 Link Controller.exe`) of a running process ID.
fn process_image_name(pid: u32) -> Option<String> {
    let mut cmd = Command::new("tasklist");
    cmd.args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"]);
    hidden(&mut cmd);
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.starts_with('"'))?;
    let name = line.split(',').next()?.trim_matches('"').trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn process_alive(pid: u32) -> bool {
    process_image_name(pid).is_some()
}

fn taskkill(pid: u32, force: bool) -> bool {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T"]);
    if force {
        cmd.arg("/F");
    }
    hidden(&mut cmd);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

/// Terminate the running controller processes (graceful first, then forced) and optionally start
/// the executable again. Returns a technical detail string on success.
///
/// Safety: a process ID is only terminated when its image name still matches the configured
/// Controller executable (a process ID can be reused by an unrelated process between discovery
/// and recovery). If a matching process survives the forced termination, CamGuard does not start
/// a second Controller.
pub fn restart_controller(exe: Option<&str>, pids: &[u32], start_again: bool) -> Result<String, String> {
    let expected_stem = exe.map(crate::meeting::exe_stem);
    let mut targets: Vec<u32> = Vec::new();
    for pid in pids {
        let matches = match (&expected_stem, process_image_name(*pid)) {
            (Some(expected), Some(name)) => crate::meeting::exe_stem(&name) == *expected,
            (None, Some(_)) => true,
            (_, None) => false,
        };
        if matches {
            targets.push(*pid);
        }
    }
    for pid in &targets {
        let _ = taskkill(*pid, false);
    }
    if !targets.is_empty() {
        std::thread::sleep(Duration::from_millis(1200));
        for pid in &targets {
            if process_alive(*pid) {
                let _ = taskkill(*pid, true);
            }
        }
        std::thread::sleep(Duration::from_millis(300));
        if let Some(pid) = targets.iter().find(|pid| process_alive(**pid)) {
            return Err(format!(
                "Insta360 Link Controller process {pid} could not be terminated. It was not restarted to avoid a second Controller instance."
            ));
        }
    }
    if !start_again {
        return Ok(if targets.is_empty() {
            "No controller process was running.".into()
        } else {
            "Controller process was stopped.".into()
        });
    }
    start_controller(exe)?;
    Ok(if targets.is_empty() {
        "Controller process was started.".into()
    } else {
        "Controller process was restarted.".into()
    })
}

pub fn start_controller(exe: Option<&str>) -> Result<(), String> {
    let path = exe.ok_or_else(|| {
        "Insta360 Link Controller is not installed, or its executable path is not configured in Settings.".to_string()
    })?;
    let path_buf = PathBuf::from(path);
    if !path_buf.exists() {
        return Err(format!("Controller executable was not found at {path}"));
    }
    let mut cmd = Command::new(&path_buf);
    if let Some(dir) = path_buf.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0008); // DETACHED_PROCESS
    }
    cmd.spawn().map_err(|e| format!("Could not start the controller: {e}"))?;
    Ok(())
}
