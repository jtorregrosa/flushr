//! Atomic replacement of a file's content.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// Writes `content` to a temporary file next to `path` and renames it over
/// `path`, so readers see either the old or the new file, never a mix.
pub(super) fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    let temp = temp_path(path)?;
    let result = write_new(&temp, content).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        // The temporary file is ours; a failed clean-up leaves only that file behind.
        let _ = fs::remove_file(&temp);
    }
    result
}

fn temp_path(path: &Path) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let mut temp = name.to_os_string();
    temp.push(format!(".flushr-{}.tmp", std::process::id()));
    Ok(path.with_file_name(temp))
}

fn write_new(temp: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(content)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::replace;

    #[test]
    fn replaces_content_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Preferences");
        std::fs::write(&path, b"old content").unwrap();
        replace(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
