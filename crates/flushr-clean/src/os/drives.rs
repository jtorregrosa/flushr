//! The drives projects are searched on by default.

/// Letters of the fixed (local, non-removable) drives, in order.
#[cfg(windows)]
#[allow(unsafe_code)]
#[must_use]
pub fn fixed_drives() -> Vec<char> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    /// `DRIVE_FIXED` from `GetDriveTypeW`.
    const DRIVE_FIXED: u32 = 3;

    // SAFETY: GetLogicalDrives takes no arguments and returns a bit mask.
    let mask = unsafe { GetLogicalDrives() };
    (0u8..26)
        .filter(|bit| mask & (1u32 << bit) != 0)
        .map(|bit| char::from(b'A' + bit))
        .filter(|letter| {
            let root: Vec<u16> = format!("{letter}:\\")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            // SAFETY: `root` is a NUL-terminated wide string that outlives the call.
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
        })
        .collect()
}

/// No drives off Windows.
#[cfg(not(windows))]
#[must_use]
pub fn fixed_drives() -> Vec<char> {
    Vec::new()
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn the_system_drive_is_fixed() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        let letter = system.chars().next().unwrap_or('C').to_ascii_uppercase();
        assert!(super::fixed_drives().contains(&letter));
    }
}
