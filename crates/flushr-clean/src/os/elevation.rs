//! Elevation helpers (ADR 0008): detect an elevated process and relaunch the
//! app elevated with one fixed flag.

use std::io;
use std::path::Path;

/// The only argument passed to an elevated relaunch.
pub const ELEVATED_RESTART_FLAG: &str = "--elevated-restart";

/// The arguments an elevated relaunch receives, exactly.
#[must_use]
pub fn elevated_restart_args() -> [&'static str; 1] {
    [ELEVATED_RESTART_FLAG]
}

/// Whether the current process runs with an elevated token.
///
/// # Errors
///
/// Returns the OS error when the token cannot be queried.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn is_elevated() -> io::Result<bool> {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing;
    // `token` is a valid out pointer for the duration of the call.
    let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) };
    if opened == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut returned = 0u32;
    let size = u32::try_from(size_of::<TOKEN_ELEVATION>()).unwrap_or(u32::MAX);
    // SAFETY: `token` was opened above with TOKEN_QUERY; the buffer points to
    // a TOKEN_ELEVATION of `size` bytes and `returned` is a valid out pointer.
    let queried = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut elevation).cast::<c_void>(),
            size,
            &raw mut returned,
        )
    };
    let result = if queried == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(elevation.TokenIsElevated != 0)
    };
    // SAFETY: `token` is an open handle owned by this function.
    unsafe { CloseHandle(token) };
    result
}

/// Starts `exe` elevated through the UAC prompt with [`ELEVATED_RESTART_FLAG`]
/// as its only argument. The caller exits afterwards.
///
/// # Errors
///
/// Returns the OS error when the user declines or the launch fails.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn restart_elevated(exe: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }
    let verb = wide("runas".as_ref());
    let file = wide(exe.as_os_str());
    let parameters = wide(ELEVATED_RESTART_FLAG.as_ref());

    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(u32::MAX),
        fMask: SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: every string pointer refers to a NUL-terminated buffer that
    // outlives the call, and `info` is fully initialised with its size.
    let launched = unsafe { ShellExecuteExW(&raw mut info) };
    if launched == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Elevation does not exist off Windows.
///
/// # Errors
///
/// Never.
#[cfg(not(windows))]
pub fn is_elevated() -> io::Result<bool> {
    Ok(false)
}

/// Elevation does not exist off Windows.
///
/// # Errors
///
/// Always [`io::ErrorKind::Unsupported`].
#[cfg(not(windows))]
pub fn restart_elevated(_exe: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_passes_only_the_fixed_flag() {
        assert_eq!(elevated_restart_args(), ["--elevated-restart"]);
    }

    #[test]
    fn elevation_can_be_queried() {
        assert!(is_elevated().is_ok());
    }
}
