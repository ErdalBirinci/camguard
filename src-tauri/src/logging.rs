//! Minimal local file logger. Technical details go to the log file, never to the UI.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// The log file is rotated to `camguard.log.1` when it reaches this size, so the log
/// stays bounded during long monitoring sessions.
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

fn rotate_if_needed(path: &Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() >= MAX_LOG_BYTES {
            let backup = path.with_extension("log.1");
            let _ = std::fs::remove_file(&backup);
            let _ = std::fs::rename(path, &backup);
        }
    }
}

pub fn init(path: PathBuf) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = LOG_PATH.set(path);
}

pub fn path() -> Option<&'static PathBuf> {
    LOG_PATH.get()
}

pub fn write(level: &str, component: &str, message: &str) {
    let line = format!(
        "{} [{}] [{}] {}\n",
        chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ"),
        level,
        component,
        message.replace('\n', " ")
    );
    if let Some(path) = LOG_PATH.get() {
        rotate_if_needed(path);
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(line.as_bytes());
        }
    }
    #[cfg(debug_assertions)]
    eprint!("{}", line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_log_when_size_limit_is_reached() {
        let dir = std::env::temp_dir().join(format!("camguard-log-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("camguard.log");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MAX_LOG_BYTES).unwrap();
        drop(file);

        rotate_if_needed(&path);

        assert!(!path.exists());
        let backup = dir.join("camguard.log.1");
        assert_eq!(std::fs::metadata(&backup).unwrap().len(), MAX_LOG_BYTES);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_small_log_untouched() {
        let dir = std::env::temp_dir().join(format!("camguard-log-test-small-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("camguard.log");
        std::fs::write(&path, "line\n").unwrap();

        rotate_if_needed(&path);

        assert!(path.exists());
        assert!(!dir.join("camguard.log.1").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[macro_export]
macro_rules! log_info {
    ($component:expr, $($arg:tt)*) => {
        $crate::logging::write("INFO", $component, &format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_warn {
    ($component:expr, $($arg:tt)*) => {
        $crate::logging::write("WARN", $component, &format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_error {
    ($component:expr, $($arg:tt)*) => {
        $crate::logging::write("ERROR", $component, &format!($($arg)*))
    };
}
