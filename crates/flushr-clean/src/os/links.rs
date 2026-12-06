//! Hard links of a file: how many names it has, read from its handle.

use std::io;
use std::path::Path;

/// Which file a path names, and how many hard links that file has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Identity {
    /// Volume serial number and file index: the same for every link of one file.
    pub(crate) id: (u32, u64),
    pub(crate) links: u32,
}

/// The file a path names. Links and junctions are not followed.
pub(crate) fn identity(path: &Path) -> io::Result<Identity> {
    imp::identity(path)
}

/// How many hard links the file has. Links and junctions are not followed.
pub(crate) fn count(path: &Path) -> io::Result<u32> {
    identity(path).map(|identity| identity.links)
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::fs::OpenOptions;
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use super::Identity;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
    };

    pub(super) fn identity(path: &Path) -> io::Result<Identity> {
        // No data access: only the file's metadata is read, and nobody is locked out.
        let file = OpenOptions::new()
            .access_mode(0)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        // SAFETY: BY_HANDLE_FILE_INFORMATION is a plain C struct filled in by the call.
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: the handle is open for the lifetime of `file`; `info` is a valid out pointer.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &raw mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Identity {
            id: (
                info.dwVolumeSerialNumber,
                (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
            ),
            links: info.nNumberOfLinks,
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;
    use std::path::Path;

    use super::Identity;

    pub(super) fn identity(_: &Path) -> io::Result<Identity> {
        Ok(Identity {
            id: (0, 0),
            links: 1,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use tempfile::TempDir;

    use super::{count, identity};

    #[test]
    #[cfg(windows)]
    fn counts_every_name_of_a_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("a");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(count(&file).unwrap(), 1);
        std::fs::hard_link(&file, dir.path().join("b")).unwrap();
        assert_eq!(count(&file).unwrap(), 2);
        let b = dir.path().join("b");
        assert_eq!(identity(&file).unwrap(), identity(&b).unwrap());
        std::fs::write(dir.path().join("c"), b"x").unwrap();
        assert_ne!(
            identity(&file).unwrap().id,
            identity(&dir.path().join("c")).unwrap().id
        );
    }
}
