//! Compacting the virtual disks of WSL and Docker Desktop through the Virtual Disk API
//! (ADR 0012): no `diskpart`, no `wsl.exe`, no child process.
//!
//! A disk is opened detached with `VIRTUAL_DISK_ACCESS_METAOPS` and compacted without the
//! file system (it holds ext4, which Windows cannot read). That reclaims the blocks the
//! distribution already discarded and those never written. The gain is the change in the
//! file's size, known only after compacting.
//!
//! Each disk is checked on its own right before it is compacted: the WSL virtual machine holds
//! every attached disk open for writing, so a read-only open that shares only reading fails with
//! a sharing violation. Such a disk is left alone and reported as in use, and the others are
//! compacted. Docker's disks are also left alone while Docker Desktop runs, because it may
//! attach them at any moment.

use std::io;
use std::path::{Path, PathBuf};

use flushr_core::rules::NativeCommand;
use flushr_scan::Target;

use crate::native::NativeRun;
use crate::report::{ItemNote, SkipReason};
use crate::{ProcessList, Session};

/// Docker Desktop's own WSL distributions: their disks are Docker's, never WSL disks.
const DOCKER_DISTRIBUTIONS: [&str; 2] = ["docker-desktop", "docker-desktop-data"];

/// Docker Desktop's processes: while one runs, its disks are left alone.
const DOCKER_PROCESSES: [&str; 2] = ["Docker Desktop.exe", "com.docker.backend.exe"];

/// A WSL 2 distribution's `Lxss` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Distribution {
    /// `DistributionName`.
    name: String,
    /// `BasePath`, which may carry the `\\?\` prefix.
    base_path: String,
    /// `VhdFileName`, `ext4.vhdx` when absent.
    vhd_file_name: Option<String>,
}

/// The virtual disks `command` compacts that exist on this machine. `None` for other commands.
pub(crate) fn disks(command: NativeCommand) -> Option<Vec<PathBuf>> {
    if !matches!(command, NativeCommand::DockerDisk | NativeCommand::WslDisks) {
        return None;
    }
    let session = Session::current();
    let user = session.user();
    let local = user
        .map(|user| PathBuf::from(&user.local_app_data))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from));
    let fixed = local.map(|local| docker_disks(&local)).unwrap_or_default();
    let distributions = imp::wsl_distributions(user.map(|user| user.sid.as_str()));
    let (docker, wsl) = split(fixed, &distributions);
    Some(if command == NativeCommand::DockerDisk {
        docker
    } else {
        wsl
    })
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

/// Splits the existing disks into Docker's (`fixed` plus Docker's own distributions) and the
/// other distributions', each disk once.
fn split(fixed: Vec<PathBuf>, distributions: &[Distribution]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut docker = fixed;
    let mut wsl = Vec::new();
    for distribution in distributions {
        let path = wsl_disk(
            &distribution.base_path,
            distribution.vhd_file_name.as_deref(),
        );
        if !is_vhdx(&path) {
            continue;
        }
        let owned_by_docker = DOCKER_DISTRIBUTIONS
            .iter()
            .any(|name| distribution.name.eq_ignore_ascii_case(name));
        let list = if owned_by_docker {
            &mut docker
        } else {
            &mut wsl
        };
        if !list.contains(&path) {
            list.push(path);
        }
    }
    wsl.retain(|path| !docker.contains(path));
    (docker, wsl)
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

/// Whether Docker Desktop runs, for `command`'s disks: only Docker's disks wait for it.
fn docker_runs(command: NativeCommand) -> bool {
    if command != NativeCommand::DockerDisk {
        return false;
    }
    let processes = ProcessList::from_system();
    DOCKER_PROCESSES
        .iter()
        .any(|name| processes.runs(name, false))
}

/// Whether the error means another process holds the disk (a sharing or lock violation).
fn is_held(error: &io::Error) -> bool {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    matches!(
        error.raw_os_error(),
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
    )
}

/// Whether another process holds `path` open for writing, or without sharing reads.
fn in_use(path: &Path) -> bool {
    imp::open_shared_read(path).is_err_and(|error| is_held(&error))
}

fn left_alone(path: &Path) -> ItemNote<SkipReason> {
    ItemNote {
        target: Target::Path {
            path: path.to_path_buf(),
        },
        reason: SkipReason::InUse,
    }
}

/// What compacting `command`'s disks would do, for a dry run: which disks would be left alone.
/// No disk is opened through the Virtual Disk API.
pub(crate) fn preview(command: NativeCommand) -> NativeRun {
    let disks = disks(command).unwrap_or_default();
    let docker_running = docker_runs(command);
    let skipped: Vec<_> = disks
        .iter()
        .filter(|disk| docker_running || in_use(disk))
        .map(|disk| left_alone(disk))
        .collect();
    NativeRun {
        acted: disks.is_empty() || skipped.len() < disks.len(),
        freed: None,
        skipped,
    }
}

/// Compacts every free disk of `command` and returns the bytes the files shrank by, with the
/// disks left alone. Every disk is tried; the first failure is returned after the others ran.
pub(crate) fn compact(command: NativeCommand) -> io::Result<NativeRun> {
    let disks = disks(command)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a virtual disk command"))?;
    compact_disks(&disks, docker_runs(command), compact_file)
}

/// Compacts `disks` with `compact_one`, leaving alone every disk in use (all of them when
/// `all_busy`).
fn compact_disks(
    disks: &[PathBuf],
    all_busy: bool,
    compact_one: impl Fn(&Path) -> io::Result<u64>,
) -> io::Result<NativeRun> {
    let mut freed = 0u64;
    let mut compacted = 0usize;
    let mut skipped = Vec::new();
    let mut first_error = None;
    for disk in disks {
        if all_busy || in_use(disk) {
            skipped.push(left_alone(disk));
            continue;
        }
        match compact_one(disk) {
            Ok(bytes) => {
                compacted += 1;
                freed = freed.saturating_add(bytes);
            }
            // Attached between the check and the open: still in use, nothing was touched.
            Err(error) if is_held(&error) => skipped.push(left_alone(disk)),
            Err(error) => {
                first_error.get_or_insert_with(|| {
                    io::Error::new(error.kind(), format!("{}: {error}", disk.display()))
                });
            }
        }
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    Ok(NativeRun {
        acted: compacted > 0 || skipped.is_empty(),
        freed: Some(freed),
        skipped,
    })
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

    use super::Distribution;

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
    use windows_sys::Win32::Storage::Vhd::{
        COMPACT_VIRTUAL_DISK_FLAG_NONE, CompactVirtualDisk, OPEN_VIRTUAL_DISK_FLAG_NONE,
        OpenVirtualDisk, VIRTUAL_DISK_ACCESS_METAOPS, VIRTUAL_STORAGE_TYPE,
        VIRTUAL_STORAGE_TYPE_DEVICE_VHDX, VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
    };

    /// The WSL 2 distributions of the user with SID `user` (the process account when `None`),
    /// from the entries under `Lxss`.
    pub(super) fn wsl_distributions(user: Option<&str>) -> Vec<Distribution> {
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
                Some(Distribution {
                    name: entry.get_value("DistributionName").unwrap_or_default(),
                    base_path: entry.get_value("BasePath").ok()?,
                    vhd_file_name: entry.get_value("VhdFileName").ok(),
                })
            })
            .collect()
    }

    /// Opens `path` to read, sharing only reading, and closes it at once. It fails with a
    /// sharing violation when another process holds the file open for writing.
    pub(super) fn open_shared_read(path: &Path) -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .map(drop)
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

    use super::Distribution;

    pub(super) fn wsl_distributions(_: Option<&str>) -> Vec<Distribution> {
        Vec::new()
    }

    pub(super) fn open_shared_read(_: &Path) -> io::Result<()> {
        Ok(())
    }

    pub(super) fn compact(_: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::cell::Cell;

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

    fn distribution(name: &str, base: &Path) -> Distribution {
        Distribution {
            name: name.into(),
            base_path: base.display().to_string(),
            vhd_file_name: None,
        }
    }

    #[test]
    fn docker_distributions_are_docker_disks() {
        let dir = tempfile::tempdir().unwrap();
        let folder = |name: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("ext4.vhdx"), b"x").unwrap();
            path
        };
        let (main, data, ubuntu) = (folder("main"), folder("data"), folder("ubuntu"));
        let fixed = vec![data.join("ext4.vhdx")];
        let (docker, wsl) = split(
            fixed,
            &[
                distribution("docker-desktop", &main),
                distribution("Docker-Desktop-Data", &data),
                distribution("Ubuntu", &ubuntu),
                distribution("Gone", &dir.path().join("gone")),
            ],
        );
        assert_eq!(docker, [data.join("ext4.vhdx"), main.join("ext4.vhdx")]);
        assert_eq!(wsl, [ubuntu.join("ext4.vhdx")]);
    }

    #[test]
    fn a_distribution_on_dockers_data_disk_is_not_a_wsl_disk() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("ext4.vhdx"), b"x").unwrap();
        let fixed = vec![dir.path().join("ext4.vhdx")];
        let (docker, wsl) = split(fixed, &[distribution("Renamed", dir.path())]);
        assert_eq!(docker.len(), 1);
        assert_eq!(wsl, Vec::<PathBuf>::new());
    }

    #[test]
    fn other_commands_have_no_disks() {
        assert_eq!(disks(NativeCommand::Clipboard), None);
    }

    #[test]
    fn docker_running_leaves_every_disk_alone() {
        let dir = tempfile::tempdir().unwrap();
        let disks = vec![dir.path().join("a.vhdx"), dir.path().join("b.vhdx")];
        let calls = Cell::new(0);
        let run = compact_disks(&disks, true, |_| {
            calls.set(calls.get() + 1);
            Ok(0)
        })
        .unwrap();
        assert_eq!(calls.get(), 0);
        assert!(!run.acted);
        assert_eq!(run.skipped, [left_alone(&disks[0]), left_alone(&disks[1])]);
    }

    #[test]
    fn a_disk_attached_after_the_check_is_skipped_not_failed() {
        let disks = vec![PathBuf::from("attached.vhdx"), PathBuf::from("free.vhdx")];
        let run = compact_disks(&disks, false, |path| {
            if path == disks[0] {
                Err(io::Error::from_raw_os_error(32))
            } else {
                Ok(10)
            }
        })
        .unwrap();
        assert!(run.acted);
        assert_eq!(run.freed, Some(10));
        assert_eq!(run.skipped, [left_alone(&disks[0])]);
    }

    #[test]
    fn a_failing_disk_fails_with_its_path_after_the_others() {
        let disks = vec![PathBuf::from("broken.vhdx"), PathBuf::from("free.vhdx")];
        let calls = Cell::new(0);
        let error = compact_disks(&disks, false, |path| {
            calls.set(calls.get() + 1);
            if path == disks[0] {
                Err(io::Error::from_raw_os_error(13))
            } else {
                Ok(0)
            }
        })
        .unwrap_err();
        assert_eq!(calls.get(), 2);
        assert!(error.to_string().starts_with("broken.vhdx: "));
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

    /// Holds `path` open for writing, as the WSL virtual machine holds an attached disk.
    #[cfg(windows)]
    fn hold(path: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .unwrap()
    }

    /// Two throwaway disks, one held: the held one is left alone and unchanged, the other is
    /// compacted.
    #[cfg(windows)]
    #[test]
    fn a_held_disk_is_left_alone_and_the_others_compacted() {
        let dir = tempfile::tempdir().unwrap();
        let held = dir.path().join("running.vhdx");
        let free = dir.path().join("stopped.vhdx");
        imp::create_dynamic(&held, 64 * 1024 * 1024).unwrap();
        imp::create_dynamic(&free, 64 * 1024 * 1024).unwrap();
        let before = std::fs::read(&held).unwrap();
        let handle = hold(&held);
        assert!(in_use(&held));
        assert!(!in_use(&free));
        let disks = vec![held.clone(), free.clone()];
        let run = compact_disks(&disks, false, compact_file).unwrap();
        assert!(run.acted);
        assert_eq!(run.skipped, [left_alone(&held)]);
        drop(handle);
        assert_eq!(std::fs::read(&held).unwrap(), before);
        assert!(!in_use(&held));
    }

    #[cfg(windows)]
    #[test]
    fn every_disk_held_means_nothing_done() {
        let dir = tempfile::tempdir().unwrap();
        let held = dir.path().join("running.vhdx");
        imp::create_dynamic(&held, 64 * 1024 * 1024).unwrap();
        let _handle = hold(&held);
        let run = compact_disks(std::slice::from_ref(&held), false, compact_file).unwrap();
        assert!(!run.acted);
        assert_eq!(run.skipped, [left_alone(&held)]);
    }

    /// The Virtual Disk API itself refuses a held disk with a sharing violation, which covers a
    /// disk attached between the check and the compaction.
    #[cfg(windows)]
    #[test]
    fn the_virtual_disk_api_refuses_a_held_disk() {
        let dir = tempfile::tempdir().unwrap();
        let held = dir.path().join("running.vhdx");
        imp::create_dynamic(&held, 64 * 1024 * 1024).unwrap();
        let _handle = hold(&held);
        let error = imp::compact(&held).unwrap_err();
        assert!(is_held(&error), "{error:?}");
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
