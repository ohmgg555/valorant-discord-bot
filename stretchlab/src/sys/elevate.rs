//! Elevation: ask only when a scaling write actually needs it.

use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::{SysError, SysResult};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// True when this process runs with a full administrator token.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut info = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut info as *mut TOKEN_ELEVATION as *mut core::ffi::c_void),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && info.TokenIsElevated != 0
    }
}

/// Start the same executable again through the UAC prompt.
///
/// On success the caller must exit: two instances fighting over display modes is
/// worse than none. `args` is passed through so the new process can resume what
/// the user was doing.
pub fn relaunch_elevated(args: &str) -> SysResult<()> {
    let exe = std::env::current_exe()
        .map_err(|e| SysError::Other(format!("cannot locate own executable: {e}")))?;
    let exe_w = wide(&exe.to_string_lossy());
    let args_w = wide(args);
    let verb = wide("runas");
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(exe_w.as_ptr()),
            PCWSTR(args_w.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW returns a pseudo-HINSTANCE: <= 32 means failure, and 5
    // (SE_ERR_ACCESSDENIED) is the user clicking "No" on the UAC dialog.
    let code = result.0 as isize;
    match code {
        c if c > 32 => Ok(()),
        5 => Err(SysError::Other("the elevation prompt was declined".into())),
        c => Err(SysError::Other(format!("elevation failed (code {c})"))),
    }
}
