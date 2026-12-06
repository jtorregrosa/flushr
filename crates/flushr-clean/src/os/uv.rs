//! uv's cache, pruned by uv itself: `uv cache prune` removes what nothing can reach any more
//! and leaves what environments use (ADR 0012, through [`super::program`]).
//!
//! uv hard-links cache files into virtual environments, so the size of the cache folder
//! overstates what pruning frees. The gain is measured instead: the bytes of files that have
//! no other link, before and after the prune.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::program::{self, Program, Runner};
use crate::Session;
use crate::native::NativeRun;

/// Long enough for a large cache on a slow disk.
const TIMEOUT: Duration = Duration::from_mins(10);

/// The signed-in user's profile and local app data folders.
fn user_folders() -> Option<(PathBuf, PathBuf)> {
    if let Some(user) = Session::current().user() {
        return Some((
            PathBuf::from(&user.home),
            PathBuf::from(&user.local_app_data),
        ));
    }
    Some((
        PathBuf::from(std::env::var_os("USERPROFILE")?),
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?),
    ))
}

/// Where uv's installers put it: the standalone installer and `pipx` (`.local\bin`), then
/// `cargo install` (`.cargo\bin`). `PATH` is never searched.
fn exe(home: &Path) -> Option<PathBuf> {
    [
        home.join(".local").join("bin").join("uv.exe"),
        home.join(".cargo").join("bin").join("uv.exe"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// uv's default cache folder. `UV_CACHE_DIR` is not read, like the other developer rules.
fn cache(local_app_data: &Path) -> PathBuf {
    local_app_data.join("uv").join("cache")
}

/// The prune, ready to run, when uv and its cache are both there.
fn prune_program(home: &Path, local_app_data: &Path) -> Option<(Program, PathBuf)> {
    let cache = cache(local_app_data);
    if !cache.is_dir() {
        return None;
    }
    let program = Program {
        name: "uv",
        exe: exe(home)?,
        args: vec!["cache".into(), "prune".into()],
        timeout: TIMEOUT,
    };
    Some((program, cache))
}

/// One 0-byte item when uv and its cache exist: the gain is only known after pruning.
pub(crate) fn probe() -> Option<u64> {
    let (home, local) = user_folders()?;
    prune_program(&home, &local).map(|_| 0)
}

/// Runs `uv cache prune` and reports the bytes it freed.
pub(crate) fn prune() -> io::Result<NativeRun> {
    let (home, local) =
        user_folders().ok_or_else(|| io::Error::other("the user profile is unknown"))?;
    let (program, cache) = prune_program(&home, &local)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "uv is not installed"))?;
    prune_with(&program::System, &program, &cache)
}

fn prune_with(runner: &dyn Runner, program: &Program, cache: &Path) -> io::Result<NativeRun> {
    let before = exclusive_bytes(cache);
    program::run(runner, program)?;
    let after = exclusive_bytes(cache);
    Ok(NativeRun::done(Some(before.saturating_sub(after))))
}

/// Bytes of the files under `dir` that have no other hard link: what deleting them frees.
/// Links and junctions are not followed; unreadable entries count as 0.
fn exclusive_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                pending.push(entry.path());
            } else if let Ok(metadata) = entry.metadata()
                && metadata.len() > 0
                && imp::link_count(&entry.path()).is_ok_and(|links| links == 1)
            {
                total = total.saturating_add(metadata.len());
            }
        }
    }
    total
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::fs::OpenOptions;
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
    };

    /// How many hard links the file has.
    pub(super) fn link_count(path: &Path) -> io::Result<u32> {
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
        Ok(info.nNumberOfLinks)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;
    use std::path::Path;

    pub(super) fn link_count(_: &Path) -> io::Result<u32> {
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::Mutex;

    use tempfile::TempDir;

    use super::*;

    /// Deletes one cache file, as a prune would, and exits with `code`.
    struct FakeUv {
        removes: PathBuf,
        code: u32,
        calls: Mutex<Vec<Program>>,
    }

    impl Runner for FakeUv {
        fn run(&self, program: &Program) -> io::Result<u32> {
            self.calls.lock().unwrap().push(program.clone());
            std::fs::remove_file(&self.removes)?;
            Ok(self.code)
        }
    }

    fn setup() -> (TempDir, PathBuf, PathBuf) {
        let dir = TempDir::new().unwrap();
        let home = dir.path().join("home");
        let local = dir.path().join("local");
        let bin = home.join(".local").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("uv.exe"), b"").unwrap();
        std::fs::create_dir_all(cache(&local).join("archive-v0")).unwrap();
        (dir, home, local)
    }

    #[test]
    fn found_only_where_installers_put_it() {
        let (_dir, home, local) = setup();
        let (program, cache_dir) = prune_program(&home, &local).unwrap();
        assert_eq!(program.exe, home.join(r".local\bin\uv.exe"));
        assert_eq!(program.args, ["cache", "prune"]);
        assert_eq!(cache_dir, local.join(r"uv\cache"));
        // No cache, nothing to prune.
        assert!(prune_program(&home, &home).is_none());
        // No uv, nothing to run.
        assert!(prune_program(&local, &local).is_none());
    }

    #[test]
    fn the_gain_counts_only_files_with_no_other_link() {
        let (dir, home, local) = setup();
        let archive = cache(&local).join("archive-v0");
        let unused = archive.join("unused.whl");
        std::fs::write(&unused, vec![0u8; 1000]).unwrap();
        // A file an environment also links: removing it from the cache frees nothing.
        let linked = archive.join("linked.py");
        std::fs::write(&linked, vec![0u8; 300]).unwrap();
        let venv = dir.path().join("venv");
        std::fs::create_dir_all(&venv).unwrap();
        std::fs::hard_link(&linked, venv.join("linked.py")).unwrap();
        assert_eq!(exclusive_bytes(&cache(&local)), 1000);

        let (program, cache_dir) = prune_program(&home, &local).unwrap();
        let uv = FakeUv {
            removes: unused,
            code: 0,
            calls: Mutex::default(),
        };
        let run = prune_with(&uv, &program, &cache_dir).unwrap();
        assert_eq!(run.freed, Some(1000));
        assert_eq!(uv.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_failed_prune_fails_the_item() {
        let (_dir, home, local) = setup();
        let file = cache(&local).join("archive-v0").join("x");
        std::fs::write(&file, b"x").unwrap();
        let (program, cache_dir) = prune_program(&home, &local).unwrap();
        let uv = FakeUv {
            removes: file,
            code: 2,
            calls: Mutex::default(),
        };
        assert_eq!(
            prune_with(&uv, &program, &cache_dir)
                .unwrap_err()
                .to_string(),
            "uv exited with code 2"
        );
    }

    /// Runs the real uv, when installed, against a throwaway cache: no window, exit code 0.
    #[test]
    fn the_real_uv_prunes_a_throwaway_cache() {
        let Some(exe) = std::env::var_os("USERPROFILE").and_then(|home| exe(Path::new(&home)))
        else {
            return;
        };
        let dir = TempDir::new().unwrap();
        let program = Program {
            name: "uv",
            exe,
            args: vec![
                "cache".into(),
                "prune".into(),
                "--cache-dir".into(),
                dir.path().as_os_str().to_owned(),
            ],
            timeout: Duration::from_mins(1),
        };
        program::run(&program::System, &program).unwrap();
    }
}
