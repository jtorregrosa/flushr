//! Compacting the virtual disks of WSL and Docker Desktop through the Virtual Disk API
//! (ADR 0011): no `diskpart`, no `wsl --shutdown`, no child process.
//!
//! A disk is opened detached with `VIRTUAL_DISK_ACCESS_METAOPS` and compacted without the
//! file system (it holds ext4, which Windows cannot read). That reclaims the blocks the
//! distribution already discarded and those never written. A disk WSL still has attached cannot
//! be opened, so a running distribution makes the call fail instead of corrupting the disk; the
//! cleaner's running detectors skip the source before that. The gain is the change in the file's
//! size, known only after compacting.

use std::io;
use std::path::{Path, PathBuf};

use flushr_core::rules::NativeCommand;

use crate::Session;

/// The virtual disks `command` compacts that exist on this machine. `None` for other commands.
pub(crate) fn disks(command: NativeCommand) -> Option<Vec<PathBuf>> {
    let session = Session::current();
    let user = session.user();
    let local = user
        .map(|user| PathBuf::from(&user.local_app_data))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from));
    let found = match command {
        NativeCommand::DockerDisk => local.map(|local| docker_disks(&local)).unwrap_or_default(),
        NativeCommand::WslDisks => {
            let docker = local.map(|local| docker_disks(&local)).unwrap_or_default();
            imp::wsl_distributions(user.map(|user| user.sid.as_str()))
                .into_iter()
                .map(|(base, file)| wsl_disk(&base, file.as_deref()))
                .filter(|path| is_vhdx(path) && !docker.contains(path))
                .collect()
        }
        _ => return None,
    };
    Some(found)
}

/// Docker Desktop's data disk, in its current and its pre-4.30 location.
fn docker_disks(local_app_data: &Path) -> Vec<PathBuf> {
    let wsl = local_app_data.join("Docker").join("wsl");
    [
        wsl.join("disk").join("docker_data.vhdx"),
        wsl.join("data").join("ext4.vhdx"),
    ]
    .into_iter()
    .filter(|path| is_vhdx(path))
    .collect()
}

/// The disk of a WSL 2 distribution from its `Lxss` entry: `BasePath` (which may carry the
/// `\\?\` prefix) and `VhdFileName` (`ext4.vhdx` when absent).
fn wsl_disk(base_path: &str, vhd_file_name: Option<&str>) -> PathBuf {
    let base = base_path.strip_prefix(r"\\?\").unwrap_or(base_path);
    PathBuf::from(base).join(vhd_file_name.unwrap_or("ext4.vhdx"))
}

fn is_vhdx(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("vhdx"))
        && path.is_file()
}

/// `Some(0)` when there is a disk to compact: the gain is measured only when compacting.
pub(crate) fn probe(command: NativeCommand) -> Option<u64> {
    disks(command).filter(|disks| !disks.is_empty()).map(|_| 0)
}

/// Compacts every disk of `command` and returns the bytes the files shrank by. Every disk is
/// tried; the first failure is returned after the others ran.
pub(crate) fn compact(command: NativeCommand) -> io::Result<Option<u64>> {
    let disks = disks(command)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a virtual disk command"))?;
    let mut freed = 0u64;
    let mut first_error = None;
    for disk in disks {
        match compact_file(&disk) {
            Ok(bytes) => freed += bytes,
            Err(error) => {
                first_error.get_or_insert_with(|| {
                    io::Error::new(error.kind(), format!("{}: {error}", disk.display()))
                });
            }
        }
    }
    first_error.map_or(Ok(Some(freed)), Err)
}

/// Compacts one disk file and returns how much smaller it got.
fn compact_file(path: &Path) -> io::Result<u64> {
    let before = std::fs::metadata(path)?.len();
    imp::compact(path)?;
    let after = std::fs::metadata(path)?.len();
    Ok(before.saturating_sub(after))
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::io;
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
    use windows_sys::Win32::Storage::Vhd::{
        COMPACT_VIRTUAL_DISK_FLAG_NONE, CompactVirtualDisk, OPEN_VIRTUAL_DISK_FLAG_NONE,
        OpenVirtualDisk, VIRTUAL_DISK_ACCESS_METAOPS, VIRTUAL_STORAGE_TYPE,
        VIRTUAL_STORAGE_TYPE_DEVICE_VHDX, VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
    };

    /// The WSL distributions of the user with SID `user` (the process account when `None`):
    /// `BasePath` and `VhdFileName` of every WSL 2 entry under `Lxss`.
    pub(super) fn wsl_distributions(user: Option<&str>) -> Vec<(String, Option<String>)> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_USERS, KEY_READ};

        const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
        let lxss = match user {
            Some(sid) => RegKey::predef(HKEY_USERS)
                .open_subkey_with_flags(format!(r"{sid}\{LXSS}"), KEY_READ),
            None => RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(LXSS, KEY_READ),
        };
        let Ok(lxss) = lxss else {
            return Vec::new();
        };
        lxss.enum_keys()
            .filter_map(Result::ok)
            .filter_map(|name| lxss.open_subkey_with_flags(name, KEY_READ).ok())
            .filter(|entry| entry.get_value::<u32, _>("Version").is_ok_and(|v| v == 2))
            .filter_map(|entry| {
                let base: String = entry.get_value("BasePath").ok()?;
                Some((base, entry.get_value("VhdFileName").ok()))
            })
            .collect()
    }

    /// Closes a virtual disk handle when dropped.
    struct Disk(HANDLE);

    impl Drop for Disk {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful OpenVirtualDisk and is closed once.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    fn check(status: u32) -> io::Result<()> {
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(status.cast_signed()))
        }
    }

    /// Opens `path` detached for metadata operations and compacts it, without the file system.
    pub(super) fn compact(path: &Path) -> io::Result<()> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(once(0)).collect();
        let storage = VIRTUAL_STORAGE_TYPE {
            DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
            VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
        };
        let mut handle: HANDLE = null_mut();
        // SAFETY: `storage` and the NUL-terminated `wide` outlive the call; NULL parameters
        // select the defaults; `handle` receives the opened disk.
        check(unsafe {
            OpenVirtualDisk(
                &raw const storage,
                wide.as_ptr(),
                VIRTUAL_DISK_ACCESS_METAOPS,
                OPEN_VIRTUAL_DISK_FLAG_NONE,
                null(),
                &raw mut handle,
            )
        })?;
        let disk = Disk(handle);
        // SAFETY: `disk.0` is an open virtual disk with METAOPS access; NULL parameters and
        // overlapped make it a synchronous compaction with the defaults.
        check(unsafe { CompactVirtualDisk(disk.0, COMPACT_VIRTUAL_DISK_FLAG_NONE, null(), null()) })
    }

    #[cfg(test)]
    pub(super) fn create_dynamic(path: &Path, size: u64) -> io::Result<()> {
        use windows_sys::Win32::Storage::Vhd::{
            CREATE_VIRTUAL_DISK_FLAG_NONE, CREATE_VIRTUAL_DISK_PARAMETERS,
            CREATE_VIRTUAL_DISK_VERSION_2, CreateVirtualDisk, VIRTUAL_DISK_ACCESS_NONE,
        };
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(once(0)).collect();
        let storage = VIRTUAL_STORAGE_TYPE {
            DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
            VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
        };
        let mut parameters = CREATE_VIRTUAL_DISK_PARAMETERS {
            Version: CREATE_VIRTUAL_DISK_VERSION_2,
            ..Default::default()
        };
        parameters.Anonymous.Version2.MaximumSize = size;
        let mut handle: HANDLE = null_mut();
        // SAFETY: every pointer outlives the call; version 2 parameters with only the maximum
        // size set create a dynamic VHDX with default block and sector sizes.
        check(unsafe {
            CreateVirtualDisk(
                &raw const storage,
                wide.as_ptr(),
                VIRTUAL_DISK_ACCESS_NONE,
                null_mut(),
                CREATE_VIRTUAL_DISK_FLAG_NONE,
                0,
                &raw const parameters,
                null(),
                &raw mut handle,
            )
        })?;
        drop(Disk(handle));
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;
    use std::path::Path;

    pub(super) fn wsl_distributions(_: Option<&str>) -> Vec<(String, Option<String>)> {
        Vec::new()
    }

    pub(super) fn compact(_: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn wsl_entries_name_their_disk() {
        assert_eq!(
            wsl_disk(
                r"\\?\C:\Users\me\AppData\Local\Packages\Ubuntu\LocalState",
                None
            ),
            PathBuf::from(r"C:\Users\me\AppData\Local\Packages\Ubuntu\LocalState\ext4.vhdx")
        );
        assert_eq!(
            wsl_disk(r"D:\WSL\Debian", Some("disk.vhdx")),
            PathBuf::from(r"D:\WSL\Debian\disk.vhdx")
        );
    }

    #[test]
    fn only_existing_vhdx_files_are_disks() {
        let dir = tempfile::tempdir().unwrap();
        let disk = dir.path().join("Docker").join("wsl").join("disk");
        std::fs::create_dir_all(&disk).unwrap();
        assert_eq!(docker_disks(dir.path()), Vec::<PathBuf>::new());
        std::fs::write(disk.join("docker_data.vhdx"), b"x").unwrap();
        assert_eq!(docker_disks(dir.path()), [disk.join("docker_data.vhdx")]);
        assert!(!is_vhdx(&dir.path().join("ext4.vhd")));
    }

    #[test]
    fn other_commands_have_no_disks() {
        assert_eq!(disks(NativeCommand::Clipboard), None);
    }

    /// Creates and compacts a throwaway disk in a temp folder, never a real one.
    #[cfg(windows)]
    #[test]
    fn compacts_a_throwaway_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("throwaway.vhdx");
        imp::create_dynamic(&path, 64 * 1024 * 1024).unwrap();
        let freed = compact_file(&path).unwrap();
        assert!(freed <= 64 * 1024 * 1024);
        assert!(path.is_file());
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_is_not_a_disk_fails_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fake.vhdx");
        std::fs::write(&path, b"not a virtual disk").unwrap();
        assert!(compact_file(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"not a virtual disk");
    }
}
