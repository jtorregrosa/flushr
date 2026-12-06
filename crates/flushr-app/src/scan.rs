//! Runs a [`ScanJob`] on the calling thread and reports progress.
//!
//! Tauri-free: the IPC layer spawns a thread, calls [`run`] and turns the callbacks into
//! events. Tests drive it with a memory registry and no native probe.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use crossbeam_channel::unbounded;
use flushr_clean::{ProcessList, RunningApps};
use flushr_core::rules::{CleanerId, OptionId, RuleSet};
use flushr_scan::{
    CancelToken, Environment, NativeProbe, NtfsVolumes, Registry, ScanEvent, ScanReport, Scanner,
};

use crate::state::ScanJob;

/// What a finished scan produced.
#[derive(Debug)]
pub struct Finished {
    /// The scan results (possibly cancelled).
    pub report: ScanReport,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
    /// Sources whose application is running, with the reason.
    pub running: BTreeMap<CleanerId, String>,
}

/// One step of a running scan, as [`run`] reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanUpdate {
    /// An option started.
    Started {
        /// Cleaner id.
        cleaner: CleanerId,
        /// Option id.
        option: OptionId,
    },
    /// Counts so far of an option still running.
    Counted {
        /// Cleaner id.
        cleaner: CleanerId,
        /// Option id.
        option: OptionId,
        /// Files found so far.
        files: u64,
        /// Reclaimable bytes found so far.
        bytes: u64,
    },
    /// An option finished.
    Finished {
        /// Cleaner id.
        cleaner: CleanerId,
        /// Option id.
        option: OptionId,
        /// Files found.
        files: u64,
        /// Reclaimable bytes.
        bytes: u64,
    },
    /// A volume is being indexed (ADR 0010).
    Indexing {
        /// Drive, such as `C:`.
        volume: String,
    },
    /// The volume being indexed is done.
    Indexed,
    /// Nothing happened for a while (50 ms); a chance to send what is pending.
    Quiet,
}

impl ScanUpdate {
    /// The update for a scanner event; `None` for the final event.
    fn from_event(event: ScanEvent) -> Option<Self> {
        match event {
            ScanEvent::OptionStarted { cleaner, option } => {
                Some(ScanUpdate::Started { cleaner, option })
            }
            ScanEvent::OptionProgress {
                cleaner,
                option,
                files,
                bytes,
            } => Some(ScanUpdate::Counted {
                cleaner,
                option,
                files,
                bytes: bytes.0,
            }),
            ScanEvent::OptionFinished {
                cleaner,
                option,
                files,
                bytes,
            } => Some(ScanUpdate::Finished {
                cleaner,
                option,
                files,
                bytes: bytes.0,
            }),
            ScanEvent::VolumeIndexing { volume } => Some(ScanUpdate::Indexing { volume }),
            ScanEvent::VolumeIndexed { .. } => Some(ScanUpdate::Indexed),
            ScanEvent::Finished { .. } => None,
        }
    }
}

/// Where a scan gets its system facilities from.
#[derive(Debug)]
pub struct Facilities {
    /// Environment variables.
    pub env: Environment,
    /// Registry reader.
    pub registry: Box<dyn Registry>,
    /// Native probe (Recycle Bin, clipboard…); `None` lists no native items.
    pub native: Option<Box<dyn NativeProbe>>,
    /// NTFS volumes to index (ADR 0010); `None` walks every folder.
    pub volumes: Option<Box<dyn NtfsVolumes>>,
    /// Running processes.
    pub processes: ProcessList,
}

impl Facilities {
    /// The real machine.
    #[must_use]
    pub fn system() -> Self {
        Self {
            env: flushr_clean::Session::current().environment(),
            registry: flushr_clean::Session::current().registry(),
            native: Some(Box::new(flushr_clean::os::native::SystemNative)),
            volumes: Some(Box::new(flushr_clean::os::ntfs::SystemVolumes)),
            processes: flushr_clean::Session::current().processes(),
        }
    }
}

/// Which sources have something to act on, stopping at the first item of each (the
/// presence check run before the first scan; it measures nothing).
#[must_use]
pub fn detect(rules: &RuleSet, facilities: Facilities) -> BTreeSet<CleanerId> {
    Scanner::new(rules, facilities.env, facilities.registry).present(&CancelToken::new())
}

/// Scans, calling `progress` for each step and when the scan goes quiet.
pub fn run(
    job: &ScanJob,
    facilities: Facilities,
    mut progress: impl FnMut(ScanUpdate),
) -> Finished {
    let started = Instant::now();
    let running = RunningApps::detect(&job.rules, &facilities.env, &facilities.processes)
        .reasons()
        .clone();
    let mut scanner = Scanner::new(&job.rules, facilities.env, facilities.registry);
    if let Some(native) = facilities.native {
        scanner = scanner.with_native(native);
    }
    if let Some(volumes) = facilities.volumes {
        scanner = scanner.with_volumes(volumes);
    }
    let (sender, receiver) = unbounded();
    let report = std::thread::scope(|scope| {
        let worker = scope.spawn(|| scanner.scan(&job.request, Some(&sender), &job.cancel));
        loop {
            match receiver.recv_timeout(std::time::Duration::from_millis(50)) {
                Ok(event) => match ScanUpdate::from_event(event) {
                    Some(update) => progress(update),
                    None => break,
                },
                Err(_) if worker.is_finished() => break,
                Err(_) => progress(ScanUpdate::Quiet),
            }
        }
        worker.join()
    });
    let report = report.unwrap_or_else(|_| ScanReport {
        cancelled: true,
        ..ScanReport::default()
    });
    Finished {
        report,
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        running,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use flushr_scan::{CancelToken, MemoryRegistry, ScanRequest};

    use super::*;

    #[test]
    fn scans_and_reports_progress_per_option() {
        let dir = tempfile::TempDir::new().unwrap();
        let cache = dir.path().join("App").join("Cache");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("a.tmp"), [0_u8; 100]).unwrap();
        let xml = r#"<cleaner id="demo"><label>Demo</label>
<running type="exe" os="windows" same_user="true">demo.exe</running>
<option id="cache"><label>Cache</label><description>Cache</description>
<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/></option>
</cleaner>"#;
        let (rules, report) = flushr_cleanerml::load([("demo.xml", xml)]);
        assert_eq!(report.issues.len(), 0, "{:?}", report.issues);
        let job = ScanJob {
            rules: Arc::new(rules),
            request: ScanRequest::default(),
            cancel: CancelToken::new(),
            total: 1,
        };
        let root = dir.path().to_string_lossy().into_owned();
        let facilities = Facilities {
            env: Environment::from_pairs([("LOCALAPPDATA", root.as_str())]),
            registry: Box::new(MemoryRegistry::default()),
            native: None,
            volumes: None,
            processes: ProcessList::from_entries([("demo.exe", true)]),
        };
        let mut calls = Vec::new();
        let finished = run(&job, facilities, |update| {
            if update != ScanUpdate::Quiet {
                calls.push(update);
            }
        });
        let cleaner = CleanerId::new("demo");
        let option = OptionId::new("cache");
        assert_eq!(
            calls,
            vec![
                ScanUpdate::Started {
                    cleaner: cleaner.clone(),
                    option: option.clone()
                },
                ScanUpdate::Finished {
                    cleaner,
                    option,
                    files: 1,
                    bytes: 100
                },
            ]
        );
        assert!(!finished.report.cancelled);
        assert_eq!(finished.report.total_bytes().0, 100);
        assert_eq!(
            finished
                .running
                .get(&CleanerId::new("demo"))
                .map(String::as_str),
            Some("demo.exe is running")
        );
    }
}
