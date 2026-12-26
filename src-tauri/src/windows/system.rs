//! Windows process/system helpers.

use ::windows::Win32::UI::Shell::IsUserAnAdmin;

/// Returns true when the current process runs with an elevated (administrator) token.
pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}
