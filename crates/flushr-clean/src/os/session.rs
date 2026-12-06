//! Who is signed in to this process's Windows session, and who the process runs as.
//!
//! Release builds always run elevated (ADR 0010). When an administrator other than the
//! signed-in user approves the prompt, the process runs as that administrator; flushr then
//! resolves rules against the signed-in user instead (OpenSpec change
//! `interactive-user-profile`).

use std::io;

/// An account, as its string SID and its name without the domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// `S-1-5-21-…`.
    pub sid: String,
    /// Account name.
    pub name: String,
}

/// The signed-in user of this session when it is not the account the process runs as.
///
/// `Ok(None)` when they are the same account, or the session has no signed-in user.
///
/// # Errors
///
/// Returns the OS error when the session, the account or the process token cannot be queried.
pub fn other_signed_in_user() -> io::Result<Option<Account>> {
    let Some(signed_in) = signed_in_user()? else {
        return Ok(None);
    };
    let process = process_user_sid()?;
    Ok((!signed_in.sid.eq_ignore_ascii_case(&process)).then_some(signed_in))
}

/// The user signed in to this process's session, if any.
///
/// # Errors
///
/// Returns the OS error when the session or the account cannot be queried.
#[cfg(windows)]
pub fn signed_in_user() -> io::Result<Option<Account>> {
    use windows_sys::Win32::System::RemoteDesktop::{WTSDomainName, WTSUserName};

    let name = session_string(WTSUserName)?;
    if name.is_empty() {
        return Ok(None);
    }
    let domain = session_string(WTSDomainName)?;
    let qualified = if domain.is_empty() {
        name.clone()
    } else {
        format!("{domain}\\{name}")
    };
    let sid = account_sid(&qualified)?;
    Ok(Some(Account { sid, name }))
}

/// The string SID of the account the process runs as.
///
/// # Errors
///
/// Returns the OS error when the process token cannot be queried.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn process_user_sid() -> io::Result<String> {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing;
    // `token` is a valid out pointer for the duration of the call.
    let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) };
    if opened == 0 {
        return Err(io::Error::last_os_error());
    }
    // TOKEN_USER plus the SID it points to; 256 bytes is far above the largest SID (68 bytes).
    // u64 elements keep the buffer aligned for the pointer inside TOKEN_USER.
    let mut buffer = [0u64; 32];
    let size = u32::try_from(size_of_val(&buffer)).unwrap_or(u32::MAX);
    let mut returned = 0u32;
    // SAFETY: `token` was opened above with TOKEN_QUERY; `buffer` is writable for `size` bytes
    // and `returned` is a valid out pointer.
    let queried = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast::<c_void>(),
            size,
            &raw mut returned,
        )
    };
    let result = if queried == 0 {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: on success the buffer starts with a TOKEN_USER, and the buffer is aligned
        // for it; its SID pointer refers into the same buffer, which is still alive.
        let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
        sid_string(user.User.Sid)
    };
    // SAFETY: `token` is an open handle owned by this function.
    unsafe { CloseHandle(token) };
    result
}

/// One string of the current session's information.
#[cfg(windows)]
#[allow(unsafe_code)]
fn session_string(
    class: windows_sys::Win32::System::RemoteDesktop::WTS_INFO_CLASS,
) -> io::Result<String> {
    use windows_sys::Win32::System::RemoteDesktop::{
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSFreeMemory, WTSQuerySessionInformationW,
    };

    let mut buffer: *mut u16 = std::ptr::null_mut();
    let mut bytes = 0u32;
    // SAFETY: the server handle and session id are the documented "current" constants; both
    // out pointers are valid for the duration of the call.
    let ok = unsafe {
        WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            class,
            &raw mut buffer,
            &raw mut bytes,
        )
    };
    if ok == 0 || buffer.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success `buffer` points to a NUL-terminated wide string allocated by WTS.
    let text = unsafe { wide_to_string(buffer) };
    // SAFETY: `buffer` was allocated by WTSQuerySessionInformationW and is freed once.
    unsafe { WTSFreeMemory(buffer.cast()) };
    Ok(text)
}

/// The string SID of `DOMAIN\name`.
#[cfg(windows)]
#[allow(unsafe_code)]
fn account_sid(account: &str) -> io::Result<String> {
    use windows_sys::Win32::Security::{LookupAccountNameW, SID_NAME_USE};

    let name: Vec<u16> = account.encode_utf16().chain(std::iter::once(0)).collect();
    // 68 bytes is the largest SID; u64 elements keep it aligned.
    let mut sid = [0u64; 16];
    let mut sid_size = u32::try_from(size_of_val(&sid)).unwrap_or(u32::MAX);
    let mut domain = [0u16; 256];
    let mut domain_len = u32::try_from(domain.len()).unwrap_or(u32::MAX);
    let mut kind: SID_NAME_USE = 0;
    // SAFETY: `name` is NUL-terminated; `sid` and `domain` are writable for the sizes passed,
    // and every out pointer is valid for the duration of the call.
    let ok = unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            name.as_ptr(),
            sid.as_mut_ptr().cast(),
            &raw mut sid_size,
            domain.as_mut_ptr(),
            &raw mut domain_len,
            &raw mut kind,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    sid_string(sid.as_mut_ptr().cast())
}

/// `S-1-…` for a binary SID.
#[cfg(windows)]
#[allow(unsafe_code)]
fn sid_string(sid: windows_sys::Win32::Security::PSID) -> io::Result<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;

    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `sid` points to a valid SID owned by the caller; `text` is a valid out pointer.
    let ok = unsafe { ConvertSidToStringSidW(sid, &raw mut text) };
    if ok == 0 || text.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success `text` is a NUL-terminated wide string allocated with LocalAlloc.
    let string = unsafe { wide_to_string(text) };
    // SAFETY: `text` was allocated by ConvertSidToStringSidW and is freed once.
    unsafe { LocalFree(text.cast()) };
    Ok(string)
}

/// Copies a NUL-terminated wide string.
///
/// # Safety
///
/// `text` must point to a readable, NUL-terminated UTF-16 string.
#[cfg(windows)]
#[allow(unsafe_code)]
unsafe fn wide_to_string(text: *const u16) -> String {
    let mut len = 0usize;
    // SAFETY: the caller guarantees a NUL terminator, so every read up to it is in bounds.
    while unsafe { *text.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` elements before the terminator are readable, as checked above.
    let slice = unsafe { std::slice::from_raw_parts(text, len) };
    String::from_utf16_lossy(slice)
}

/// No sessions off Windows.
///
/// # Errors
///
/// Never.
#[cfg(not(windows))]
pub fn signed_in_user() -> io::Result<Option<Account>> {
    Ok(None)
}

/// No process tokens off Windows.
///
/// # Errors
///
/// Always [`io::ErrorKind::Unsupported`].
#[cfg(not(windows))]
pub fn process_user_sid() -> io::Result<String> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

#[cfg(all(test, windows))]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn process_user_is_a_sid() {
        assert!(process_user_sid().unwrap().starts_with("S-1-"));
    }

    #[test]
    fn signed_in_user_matches_the_test_runner() {
        // Tests run unelevated as the signed-in user (or with no session, as a service).
        if let Some(user) = signed_in_user().unwrap() {
            assert!(user.sid.starts_with("S-1-"));
            assert_ne!(user.name, "");
            assert_eq!(other_signed_in_user().unwrap(), None);
        }
    }
}
