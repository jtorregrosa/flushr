//! Process logging: stdout for development and a daily log file in the local data folder,
//! so a flush can be audited afterwards. Nothing is sent anywhere.
//!
//! The level is `info`, or `debug` for flushr's own crates while *Debug log* is on.
//! [`set_debug`] swaps it at once; `RUST_LOG`, when set, decides instead and the setting is
//! ignored.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry, fmt, reload};

/// Folder inside the data folder that holds the log files.
pub const LOG_DIR: &str = "logs";

/// Log files kept: one per day, the newest seven.
pub const KEEP_FILES: usize = 7;

/// Swaps the level; set only when the subscriber is installed and `RUST_LOG` is not set.
static LEVEL: OnceLock<reload::Handle<EnvFilter, Registry>> = OnceLock::new();

/// The log folder inside a data folder.
#[must_use]
pub fn log_dir(data: &Path) -> PathBuf {
    data.join(LOG_DIR)
}

/// A writer that starts `flushr.YYYY-MM-DD.log` in `dir` each day and keeps the newest
/// [`KEEP_FILES`]. Creates the folder.
///
/// # Errors
///
/// Returns a message when the folder or the file cannot be created.
pub fn file_appender(dir: &Path) -> Result<RollingFileAppender, String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("flushr")
        .filename_suffix("log")
        .max_log_files(KEEP_FILES)
        .build(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))
}

fn filter(debug: bool) -> EnvFilter {
    // A target directive matches by prefix: `flushr` covers every flushr crate, while
    // dependencies (Tauri, WebView) stay at `info`.
    EnvFilter::new(if debug { "info,flushr=debug" } else { "info" })
}

/// Installs the process logger: stdout, plus the log file in `<data>\logs` when `data` is
/// known and the folder can be created. Returns the log folder in use. Calling it again
/// does nothing.
pub fn init(data: Option<&Path>) -> Option<PathBuf> {
    let from_env = EnvFilter::try_from_default_env().ok();
    let env_decides = from_env.is_some();
    let (level, handle) = reload::Layer::new(from_env.unwrap_or_else(|| filter(false)));
    let (dir, file, problem) = match data.map(log_dir) {
        Some(dir) => match file_appender(&dir) {
            Ok(appender) => (Some(dir), Some(appender), None),
            Err(error) => (None, None, Some(error)),
        },
        None => (None, None, None),
    };
    let file_layer = file.map(|appender| fmt::layer().with_ansi(false).with_writer(appender));
    let installed = tracing_subscriber::registry()
        .with(level)
        .with(fmt::layer())
        .with(file_layer)
        .try_init()
        .is_ok();
    if installed && !env_decides {
        let _ = LEVEL.set(handle);
    }
    if let Some(error) = problem {
        tracing::warn!("no log file: cannot open the log folder {error}");
    }
    dir
}

/// Logs flushr's `debug` messages from now on, or stops. Does nothing when no logger is
/// installed or `RUST_LOG` decides the level.
pub fn set_debug(on: bool) {
    let Some(handle) = LEVEL.get() else {
        return;
    };
    match handle.reload(filter(on)) {
        Ok(()) => tracing::info!(debug_log = on, "log level changed"),
        Err(error) => tracing::warn!("cannot change the log level: {error}"),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use tracing_subscriber::Layer as _;

    use super::*;

    fn log_files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| {
                name.starts_with("flushr.")
                    && Path::new(name)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn writes_a_dated_file_in_a_new_folder() {
        let data = tempfile::tempdir().unwrap();
        let dir = log_dir(data.path());
        let appender = file_appender(&dir).unwrap();
        let subscriber = tracing_subscriber::registry().with(
            fmt::layer()
                .with_ansi(false)
                .with_writer(appender)
                .with_filter(filter(false)),
        );
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!("flush started");
            tracing::debug!("hidden detail");
        });
        let files = log_files(&dir);
        assert_eq!(files.len(), 1, "{files:?}");
        let text = std::fs::read_to_string(dir.join(&files[0])).unwrap();
        assert!(text.contains("flush started"), "{text}");
        assert!(!text.contains("hidden detail"), "{text}");
    }

    #[test]
    fn keeps_at_most_seven_files() {
        let data = tempfile::tempdir().unwrap();
        let dir = log_dir(data.path());
        std::fs::create_dir_all(&dir).unwrap();
        for day in 1..=10 {
            std::fs::write(dir.join(format!("flushr.2026-01-{day:02}.log")), "old").unwrap();
        }
        std::fs::write(dir.join("notes.txt"), "not a log").unwrap();
        let appender = file_appender(&dir).unwrap();
        drop(appender);
        let files = log_files(&dir);
        assert!(files.len() <= KEEP_FILES, "{files:?}");
        assert!(
            !files.contains(&"flushr.2026-01-01.log".to_owned()),
            "{files:?}"
        );
        assert!(dir.join("notes.txt").exists());
    }

    #[test]
    fn debug_filter_covers_flushr_crates_only() {
        let data = tempfile::tempdir().unwrap();
        let dir = log_dir(data.path());
        let appender = file_appender(&dir).unwrap();
        let subscriber = tracing_subscriber::registry().with(
            fmt::layer()
                .with_ansi(false)
                .with_writer(appender)
                .with_filter(filter(true)),
        );
        tracing::subscriber::with_default(subscriber, || {
            tracing::debug!(target: "flushr_clean::execute", "flushr detail");
            tracing::debug!(target: "wry::webview", "dependency detail");
        });
        let files = log_files(&dir);
        let text = std::fs::read_to_string(dir.join(&files[0])).unwrap();
        assert!(text.contains("flushr detail"), "{text}");
        assert!(!text.contains("dependency detail"), "{text}");
    }

    #[test]
    fn set_debug_without_a_logger_does_nothing() {
        set_debug(true);
        set_debug(false);
    }
}
