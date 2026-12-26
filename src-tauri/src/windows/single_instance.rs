//! Single-instance guard: a per-user named kernel mutex plus a helper that focuses the
//! window of the instance that already runs. Keeping the mutex handle alive for the whole
//! process lifetime guarantees that only one CamGuard process can own the camera, the tray
//! icon and the SQLite database.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

const MUTEX_NAME: &str = "Local\\CamGuardSingleInstance";
const WINDOW_TITLE: &str = "CamGuard";

pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub enum AcquireOutcome {
    /// This process owns the single-instance mutex.
    First(InstanceGuard),
    /// Another CamGuard process is already running.
    AlreadyRunning,
    /// The mutex could not be created; the app starts without the guard.
    Unavailable,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn acquire() -> AcquireOutcome {
    acquire_named(MUTEX_NAME)
}

fn acquire_named(name: &str) -> AcquireOutcome {
    let name = wide(name);
    unsafe {
        match CreateMutexW(None, true, PCWSTR(name.as_ptr())) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(handle);
                    AcquireOutcome::AlreadyRunning
                } else {
                    AcquireOutcome::First(InstanceGuard(handle))
                }
            }
            Err(_) => AcquireOutcome::Unavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_reports_already_running() {
        let name = format!("Local\\CamGuardTestInstance{}", std::process::id());
        let first = acquire_named(&name);
        assert!(matches!(first, AcquireOutcome::First(_)), "first acquire must own the mutex");
        assert!(
            matches!(acquire_named(&name), AcquireOutcome::AlreadyRunning),
            "second acquire must see the running instance"
        );
        drop(first);
        assert!(matches!(acquire_named(&name), AcquireOutcome::First(_)), "mutex is free after release");
    }
}

/// Bring the window of the already-running instance to the front.
pub fn focus_existing() {
    let title = wide(WINDOW_TITLE);
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}
