//! Runs a [`FlushJob`] on the calling thread and keeps the record the flush views draw.
//!
//! Tauri-free like [`crate::scan`]: the IPC layer spawns a thread, calls [`run`] and turns
//! the steps into events. Tests drive it with temporary folders and a memory registry.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::unbounded;
use flushr_clean::{
    DeletionPlan, FailReason, FlushEvent, FlushReport, Flusher, Mode, NativeOps, ProcessList,
    ProtectedPaths, RegistryEditor, RunningApps, SkipReason,
};
use flushr_core::cookies::KeepList;
use flushr_core::rules::{CleanerId, OptionId, RuleSet};
use flushr_scan::{
    CancelToken, Environment, OptionRef, OptionStatus, ScanReport, Selection, Target,
};

/// A flush to run on a background thread, handed out by `State::begin_flush`.
#[derive(Debug)]
pub struct FlushJob {
    /// Rules, for the running-application check.
    pub rules: Arc<RuleSet>,
    /// The scan the plan is built from, shared with the state (never copied).
    pub report: Arc<ScanReport>,
    /// The options to flush.
    pub selection: Selection,
    /// Whether anything changes.
    pub mode: Mode,
    /// Cancels the flush at the next item.
    pub cancel: CancelToken,
    /// Cookies to keep; an `Err` leaves every cookie item untouched.
    pub keep: Result<KeepList, String>,
    /// Receipt line text of each option.
    pub labels: BTreeMap<(CleanerId, OptionId), String>,
}

/// Where a flush gets its system facilities from.
pub struct Facilities {
    /// Environment variables.
    pub env: Environment,
    /// Locations flushr never touches.
    pub protected: ProtectedPaths,
    /// Reads the running processes; called again right before acting.
    pub processes: Box<dyn Fn() -> ProcessList>,
    /// Registry writer.
    pub registry: Box<dyn RegistryEditor>,
    /// Native items (Recycle Bin, DNS cache, clipboard); `None` skips them.
    pub native: Option<Box<dyn NativeOps>>,
}

impl std::fmt::Debug for Facilities {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Facilities").finish_non_exhaustive()
    }
}

impl Facilities {
    /// The real machine.
    #[must_use]
    pub fn system() -> Self {
        let session = flushr_clean::Session::current();
        let env = session.environment();
        Self {
            protected: ProtectedPaths::for_windows(&env, &session.user_folders()),
            env,
            processes: Box::new(|| flushr_clean::Session::current().processes()),
            registry: session.registry_editor(),
            native: Some(Box::new(flushr_clean::os::native::SystemNative)),
        }
    }
}

/// One step of a running flush.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The plan is built: the receipt lines in order.
    Planned {
        /// Lines, pending or already skipped.
        lines: Vec<Line>,
    },
    /// An option started.
    Started {
        /// The source.
        cleaner: CleanerId,
        /// The option.
        option: OptionId,
    },
    /// An option finished.
    Finished {
        /// The source.
        cleaner: CleanerId,
        /// The option.
        option: OptionId,
        /// Bytes freed.
        freed: u64,
        /// Items removed.
        deleted: u64,
    },
}

/// What a finished flush produced.
#[derive(Debug)]
pub struct Finished {
    /// What the engine did.
    pub report: FlushReport,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
}

/// Runs the flush, calling `on_step(elapsed_ms, step)` as it goes.
///
/// The plan is built from the scan, then the running applications are checked again
/// right before acting.
pub fn run(job: FlushJob, facilities: &Facilities, mut on_step: impl FnMut(u64, Step)) -> Finished {
    let started = Instant::now();
    let elapsed = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let planning = RunningApps::detect(&job.rules, &facilities.env, &(facilities.processes)());
    let plan = DeletionPlan::build(
        &job.report,
        &job.selection,
        &facilities.protected,
        planning.reasons(),
    );
    log_plan(job.mode, &plan);
    on_step(
        elapsed(),
        Step::Planned {
            lines: plan_lines(&job, &plan),
        },
    );

    let fresh = RunningApps::detect(&job.rules, &facilities.env, &(facilities.processes)());
    let mut flusher =
        Flusher::new(&facilities.protected, facilities.registry.as_ref()).with_keep_list(job.keep);
    if let Some(native) = facilities.native.as_deref() {
        flusher = flusher.with_native(native);
    }
    let (sender, receiver) = unbounded();
    let mut handle = |event: FlushEvent| match event {
        FlushEvent::OptionStarted { cleaner, option } => {
            on_step(elapsed(), Step::Started { cleaner, option });
        }
        FlushEvent::OptionFinished {
            cleaner,
            option,
            freed,
            deleted,
        } => on_step(
            elapsed(),
            Step::Finished {
                cleaner,
                option,
                freed: freed.0,
                deleted,
            },
        ),
        FlushEvent::Finished { .. } => {}
    };
    let mode = job.mode;
    let report = std::thread::scope(|scope| {
        let worker = scope
            .spawn(|| flusher.execute(&plan, fresh.reasons(), mode, Some(&sender), &job.cancel));
        loop {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(FlushEvent::Finished { .. }) => break,
                Ok(event) => handle(event),
                Err(_) if worker.is_finished() => break,
                Err(_) => {}
            }
        }
        worker.join()
    });
    for event in receiver.try_iter() {
        handle(event);
    }
    let report = report.unwrap_or_else(|_| FlushReport {
        cancelled: true,
        ..FlushReport::default()
    });
    let elapsed_ms = elapsed();
    log_report(&report, elapsed_ms);
    Finished { report, elapsed_ms }
}

/// Logs the start of a flush and each planned option, at `info`.
fn log_plan(mode: Mode, plan: &DeletionPlan) {
    let bytes: u64 = plan.options.iter().map(|option| option.bytes.0).sum();
    let items: usize = plan.options.iter().map(|option| option.items.len()).sum();
    tracing::info!(
        mode = mode_name(mode),
        options = plan.options.len(),
        planned_bytes = bytes,
        planned_items = items,
        "flush started"
    );
    for option in &plan.options {
        tracing::info!(
            cleaner = option.cleaner.as_str(),
            option = option.option.as_str(),
            bytes = option.bytes.0,
            items = option.items.len(),
            "planned"
        );
    }
}

/// Logs what a flush did: sources left out and option results at `info`, each skipped,
/// failed or refused item with its path at `debug`, then the totals. Paths never reach
/// `info`; file contents never reach the log.
fn log_report(report: &FlushReport, elapsed_ms: u64) {
    for blocked in &report.blocked {
        tracing::info!(
            cleaner = blocked.cleaner.as_str(),
            reason = blocked.reason.as_str(),
            "source left out"
        );
    }
    for result in &report.options {
        tracing::info!(
            cleaner = result.cleaner.as_str(),
            option = result.option.as_str(),
            freed = result.freed.0,
            deleted = result.deleted,
            skipped = %reason_counts(result.skipped.iter().map(|note| skip_why(&note.reason))),
            failed = %reason_counts(result.failed.iter().map(|note| fail_why(&note.reason))),
            "option done"
        );
        for note in &result.skipped {
            tracing::debug!(
                cleaner = result.cleaner.as_str(),
                option = result.option.as_str(),
                item = %target_text(&note.target),
                reason = %skip_why(&note.reason),
                "skipped"
            );
        }
        for note in &result.failed {
            tracing::debug!(
                cleaner = result.cleaner.as_str(),
                option = result.option.as_str(),
                item = %target_text(&note.target),
                reason = %fail_why(&note.reason),
                "failed"
            );
        }
    }
    for refused in &report.refused {
        tracing::debug!(
            cleaner = refused.cleaner.as_str(),
            option = refused.option.as_str(),
            item = %target_text(&refused.target),
            reason = refused.reason.as_str(),
            "refused"
        );
    }
    let skipped: usize = report.options.iter().map(|r| r.skipped.len()).sum();
    let failed: usize = report.options.iter().map(|r| r.failed.len()).sum();
    tracing::info!(
        dry_run = report.dry_run,
        cancelled = report.cancelled,
        freed = report.freed().0,
        deleted = report.deleted(),
        skipped,
        failed,
        refused = report.refused.len(),
        elapsed_ms,
        "flush finished"
    );
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Execute => "flush",
        Mode::DryRun => "dry run",
    }
}

/// Reasons counted and joined, most frequent first: `2 in use, 1 gone`; `none` when empty.
fn reason_counts(reasons: impl Iterator<Item = String>) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for reason in reasons {
        *counts.entry(reason).or_default() += 1;
    }
    if counts.is_empty() {
        return "none".to_owned();
    }
    let mut sorted: Vec<(String, usize)> = counts.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    sorted
        .iter()
        .map(|(reason, count)| format!("{count} {reason}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn skip_why(reason: &SkipReason) -> String {
    match reason {
        SkipReason::Gone => "gone".to_owned(),
        SkipReason::Changed => "changed since the scan".to_owned(),
        SkipReason::InUse => "in use".to_owned(),
        SkipReason::NotEmpty => "folder not empty".to_owned(),
        SkipReason::NotSqlite => "not a SQLite database".to_owned(),
        SkipReason::NotCookieDatabase => "not a cookie database".to_owned(),
        SkipReason::Unrecognized => "unrecognized format".to_owned(),
        SkipReason::LinkedPath => "linked path".to_owned(),
        SkipReason::Unavailable { command } => format!("`{command}` unavailable"),
    }
}

fn fail_why(reason: &FailReason) -> String {
    match reason {
        FailReason::AccessDenied => "access denied".to_owned(),
        FailReason::KeepListUnreadable { message } => {
            format!("cookies to keep list unreadable: {message}")
        }
        FailReason::Io { message } => message.clone(),
    }
}

/// An item as written in `debug` lines: its path, registry key and value, or command.
fn target_text(target: &Target) -> String {
    match target {
        Target::Path { path } => path.display().to_string(),
        Target::Registry { key, value: None } => key.clone(),
        Target::Registry {
            key,
            value: Some(value),
        } => format!("{key} [{value}]"),
        Target::Native { command } => command.clone(),
    }
}

/// The receipt lines of a plan: one per option that has items, in scan order. Options of a
/// source whose application is running are already skipped.
fn plan_lines(job: &FlushJob, plan: &DeletionPlan) -> Vec<Line> {
    let mut lines = Vec::new();
    for scanned in &job.report.options {
        if !matches!(scanned.status, OptionStatus::Complete)
            || !job.selection.includes(&scanned.cleaner, &scanned.option)
        {
            continue;
        }
        let key = (scanned.cleaner.clone(), scanned.option.clone());
        let label = job.labels.get(&key).cloned().unwrap_or_else(|| {
            format!("{} · {}", scanned.cleaner.as_str(), scanned.option.as_str())
        });
        if let Some(blocked) = plan.blocked.iter().find(|b| b.cleaner == scanned.cleaner) {
            if !scanned.items.is_empty() {
                lines.push(Line {
                    cleaner: scanned.cleaner.clone(),
                    option: scanned.option.clone(),
                    label,
                    planned: scanned.bytes.0,
                    items: scanned.items.len() as u64,
                    state: LineState::Skipped(blocked.reason.clone()),
                    freed: 0,
                    deleted: 0,
                });
            }
            continue;
        }
        let Some(planned) = plan
            .options
            .iter()
            .find(|p| p.cleaner == scanned.cleaner && p.option == scanned.option)
        else {
            continue;
        };
        if planned.items.is_empty() {
            continue;
        }
        lines.push(Line {
            cleaner: scanned.cleaner.clone(),
            option: scanned.option.clone(),
            label,
            planned: planned.bytes.0,
            items: planned.items.len() as u64,
            state: LineState::Pending,
            freed: 0,
            deleted: 0,
        });
    }
    lines
}

/// Where one receipt line stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineState {
    /// Waiting its turn.
    Pending,
    /// Being flushed.
    Running,
    /// Flushed.
    Done,
    /// Left alone, with the reason.
    Skipped(String),
    /// Something could not be removed, with the reason.
    Failed(String),
}

/// One receipt line: an option of a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The source.
    pub cleaner: CleanerId,
    /// The option.
    pub option: OptionId,
    /// Text on the receipt.
    pub label: String,
    /// Bytes the plan holds for it.
    pub planned: u64,
    /// Items the plan holds for it.
    pub items: u64,
    /// Where it stands.
    pub state: LineState,
    /// Bytes freed.
    pub freed: u64,
    /// Items removed.
    pub deleted: u64,
}

/// What the flush views draw: the lines and totals of the current or last flush.
#[derive(Debug, Clone)]
pub struct FlushRecord {
    /// Nothing was changed.
    pub dry_run: bool,
    /// The flush is over.
    pub finished: bool,
    /// The flush was cancelled.
    pub cancelled: bool,
    /// Receipt lines, in plan order.
    pub lines: Vec<Line>,
    /// Bytes the plan holds.
    pub planned_bytes: u64,
    /// Items the plan holds.
    pub planned_items: u64,
    /// Duration so far, or in total once finished, in milliseconds.
    pub elapsed_ms: u64,
    /// When it finished, Unix seconds.
    pub finished_at: Option<u64>,
    /// Bytes still found by the rescan that follows a flush.
    pub left: Option<u64>,
    /// Protected items that were not touched.
    pub refused: usize,
    /// The option being flushed.
    pub current: Option<String>,
    /// Options a retry would run again.
    pub retry: Vec<OptionRef>,
    /// Cancels the flush.
    pub cancel: CancelToken,
}

impl FlushRecord {
    /// A flush that is about to start.
    #[must_use]
    pub fn new(dry_run: bool, cancel: CancelToken) -> Self {
        Self {
            dry_run,
            finished: false,
            cancelled: false,
            lines: Vec::new(),
            planned_bytes: 0,
            planned_items: 0,
            elapsed_ms: 0,
            finished_at: None,
            left: None,
            refused: 0,
            current: None,
            retry: Vec::new(),
            cancel,
        }
    }

    /// Applies one step of the running flush.
    pub fn apply(&mut self, elapsed_ms: u64, step: Step) {
        self.elapsed_ms = elapsed_ms;
        match step {
            Step::Planned { lines } => {
                self.planned_bytes = lines
                    .iter()
                    .filter(|line| line.state == LineState::Pending)
                    .map(|line| line.planned)
                    .sum();
                self.planned_items = lines
                    .iter()
                    .filter(|line| line.state == LineState::Pending)
                    .map(|line| line.items)
                    .sum();
                self.lines = lines;
            }
            Step::Started { cleaner, option } => {
                if let Some(line) = self.line_mut(&cleaner, &option) {
                    line.state = LineState::Running;
                    let label = line.label.clone();
                    self.current = Some(label);
                }
            }
            Step::Finished {
                cleaner,
                option,
                freed,
                deleted,
            } => {
                if let Some(line) = self.line_mut(&cleaner, &option) {
                    line.state = LineState::Done;
                    line.freed = freed;
                    line.deleted = deleted;
                }
            }
        }
    }

    /// Closes the record with what the engine reported. Lines that never ran are dropped
    /// when the flush was cancelled; lines of sources that turned out to be running are
    /// marked skipped.
    pub fn finish(&mut self, report: &FlushReport, elapsed_ms: u64, finished_at: u64) {
        for result in &report.options {
            let Some(line) = self.line_mut(&result.cleaner, &result.option) else {
                continue;
            };
            line.freed = result.freed.0;
            line.deleted = result.deleted;
            line.state = if let Some(first) = result.failed.first() {
                LineState::Failed(fail_text(&first.reason, result.failed.len()))
            } else if result.deleted == 0
                && result
                    .skipped
                    .iter()
                    .any(|note| note.reason == SkipReason::InUse)
            {
                LineState::Skipped("files in use".to_owned())
            } else {
                LineState::Done
            };
        }
        for blocked in &report.blocked {
            for line in &mut self.lines {
                if line.cleaner == blocked.cleaner && line.state == LineState::Pending {
                    line.state = LineState::Skipped(blocked.reason.clone());
                }
            }
        }
        self.lines
            .retain(|line| !matches!(line.state, LineState::Pending | LineState::Running));
        self.finished = true;
        self.cancelled = report.cancelled;
        self.elapsed_ms = elapsed_ms;
        self.finished_at = Some(finished_at);
        self.refused = report.refused.len();
        self.current = None;
        self.retry = if report.cancelled || report.dry_run {
            Vec::new()
        } else {
            self.lines
                .iter()
                .filter(|line| matches!(line.state, LineState::Skipped(_) | LineState::Failed(_)))
                .map(|line| OptionRef {
                    cleaner: line.cleaner.clone(),
                    option: Some(line.option.clone()),
                })
                .collect()
        };
    }

    /// Bytes freed so far.
    #[must_use]
    pub fn freed(&self) -> u64 {
        self.lines.iter().map(|line| line.freed).sum()
    }

    /// Items removed so far.
    #[must_use]
    pub fn deleted(&self) -> u64 {
        self.lines.iter().map(|line| line.deleted).sum()
    }

    /// Lines left alone or with failures.
    #[must_use]
    pub fn problems(&self) -> Vec<&Line> {
        self.lines
            .iter()
            .filter(|line| matches!(line.state, LineState::Skipped(_) | LineState::Failed(_)))
            .collect()
    }

    /// Percent of the plan that is done, 0 to 100.
    #[must_use]
    pub fn percent(&self) -> u32 {
        let live: Vec<&Line> = self
            .lines
            .iter()
            .filter(|line| !matches!(line.state, LineState::Skipped(_)))
            .collect();
        let done = live
            .iter()
            .filter(|line| matches!(line.state, LineState::Done | LineState::Failed(_)));
        let percent = if self.planned_bytes > 0 {
            let done_bytes: u64 = done.map(|line| line.planned).sum();
            u128::from(done_bytes) * 100 / u128::from(self.planned_bytes)
        } else if live.is_empty() {
            0
        } else {
            (done.count() as u128) * 100 / (live.len() as u128)
        };
        u32::try_from(percent.min(100)).unwrap_or(100)
    }

    /// The text of the retry action, if a retry makes sense.
    #[must_use]
    pub fn retry_label(&self) -> Option<String> {
        match self.retry.as_slice() {
            [] => None,
            [one] => self
                .lines
                .iter()
                .find(|line| {
                    line.cleaner == one.cleaner && Some(&line.option) == one.option.as_ref()
                })
                .map(|line| format!("Retry {}", line.label)),
            many => Some(format!("Retry {} options", many.len())),
        }
    }

    fn line_mut(&mut self, cleaner: &CleanerId, option: &OptionId) -> Option<&mut Line> {
        self.lines
            .iter_mut()
            .find(|line| &line.cleaner == cleaner && &line.option == option)
    }
}

fn fail_text(reason: &FailReason, count: usize) -> String {
    let why = fail_why(reason);
    if count > 1 {
        format!("{count} items could not be removed: {why}")
    } else {
        why
    }
}

/// Receipt line text: the source alone, or `Source · option` with the option lowercased
/// unless it starts like an acronym.
#[must_use]
pub fn line_label(source: &str, option: &str, single: bool) -> String {
    if single {
        return source.to_owned();
    }
    let mut chars = option.chars();
    let text = match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if second.is_lowercase() => {
            format!("{}{}{}", first.to_lowercase(), second, chars.as_str())
        }
        _ => option.to_owned(),
    };
    format!("{source} · {text}")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::path::Path;

    use flushr_clean::MemoryRegistryEditor;
    use flushr_core::size::ByteSize;
    use flushr_scan::{Item, ItemKind, Operation, OptionScan, Target};

    use super::*;

    fn file(path: &Path, bytes: u64) -> Item {
        Item {
            target: Target::Path {
                path: path.to_path_buf(),
            },
            kind: ItemKind::File,
            bytes,
            operation: Operation::Delete,
        }
    }

    fn scanned(cleaner: &str, option: &str, items: Vec<Item>) -> OptionScan {
        OptionScan {
            cleaner: CleanerId::new(cleaner),
            option: OptionId::new(option),
            status: OptionStatus::Complete,
            artifacts: Vec::new(),
            files: items.len() as u64,
            bytes: ByteSize(items.iter().map(|item| item.bytes).sum()),
            items,
        }
    }

    fn job(report: ScanReport, mode: Mode, rules: RuleSet) -> FlushJob {
        FlushJob {
            rules: Arc::new(rules),
            report: Arc::new(report),
            selection: Selection::All,
            mode,
            cancel: CancelToken::new(),
            keep: Ok(KeepList::new()),
            labels: BTreeMap::new(),
        }
    }

    fn facilities(processes: ProcessList) -> Facilities {
        Facilities {
            env: Environment::from_pairs::<_, &str, &str>([]),
            protected: ProtectedPaths::new(),
            processes: Box::new(move || processes.clone()),
            registry: Box::new(MemoryRegistryEditor::default()),
            native: None,
        }
    }

    fn running_rules() -> RuleSet {
        let xml = r#"<cleaner id="blocked"><label>Blocked</label>
<running type="exe" os="windows">blocked.exe</running>
<option id="cache"><label>Cache</label><description>Cache</description>
<action command="delete" search="file" path="C:\none"/></option></cleaner>"#;
        flushr_cleanerml::load([("blocked.xml", xml)]).0
    }

    #[test]
    fn deletes_planned_files_and_reports_each_option() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.tmp");
        let b = dir.path().join("b.tmp");
        std::fs::write(&a, [0_u8; 100]).unwrap();
        std::fs::write(&b, [0_u8; 50]).unwrap();
        let report = ScanReport {
            options: vec![
                scanned("one", "cache", vec![file(&a, 100)]),
                scanned("two", "logs", vec![file(&b, 50)]),
            ],
            ..ScanReport::default()
        };
        let mut steps = Vec::new();
        let finished = run(
            job(report, Mode::Execute, RuleSet::default()),
            &facilities(ProcessList::default()),
            |_, step| steps.push(step),
        );
        assert!(!a.exists() && !b.exists());
        assert_eq!(finished.report.freed().0, 150);
        assert!(matches!(&steps[0], Step::Planned { lines } if lines.len() == 2));
        let done = steps
            .iter()
            .filter(|step| matches!(step, Step::Finished { .. }))
            .count();
        assert_eq!(done, 2);

        let mut record = FlushRecord::new(false, CancelToken::new());
        for step in steps {
            record.apply(5, step);
        }
        record.finish(&finished.report, finished.elapsed_ms, 10);
        assert_eq!((record.freed(), record.deleted()), (150, 2));
        assert_eq!(record.percent(), 100);
        assert_eq!(record.problems().len(), 0);
        assert_eq!(record.retry_label(), None);
    }

    /// Runs `body` with a logger at `level` and returns what it wrote.
    fn captured(level: &str, body: impl FnOnce()) -> String {
        #[derive(Clone)]
        struct Buffer(Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for Buffer {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let buffer = Buffer(Arc::default());
        let writer = buffer.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_env_filter(level)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, body);
        let bytes = buffer.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    fn flush_with_a_gone_file(dir: &Path) {
        let kept = dir.join("kept.tmp");
        let gone = dir.join("secret-name.tmp");
        std::fs::write(&kept, [0_u8; 100]).unwrap();
        let report = ScanReport {
            options: vec![scanned(
                "one",
                "cache",
                vec![file(&kept, 100), file(&gone, 10)],
            )],
            ..ScanReport::default()
        };
        run(
            job(report, Mode::Execute, RuleSet::default()),
            &facilities(ProcessList::default()),
            |_, _| {},
        );
    }

    #[test]
    fn info_log_records_the_flush_without_paths() {
        let dir = tempfile::tempdir().unwrap();
        let log = captured("info", || flush_with_a_gone_file(dir.path()));
        assert!(log.contains("flush started"), "{log}");
        assert!(log.contains("mode=\"flush\""), "{log}");
        assert!(log.contains("planned_bytes=110"), "{log}");
        assert!(log.contains("option done"), "{log}");
        assert!(log.contains("freed=100"), "{log}");
        assert!(log.contains("skipped=1 gone"), "{log}");
        assert!(log.contains("flush finished"), "{log}");
        assert!(!log.contains("secret-name"), "{log}");
    }

    #[test]
    fn debug_log_names_skipped_items() {
        let dir = tempfile::tempdir().unwrap();
        let log = captured("debug", || flush_with_a_gone_file(dir.path()));
        assert!(log.contains("secret-name.tmp"), "{log}");
        assert!(log.contains("reason=gone"), "{log}");
    }

    #[test]
    fn reasons_are_counted_most_frequent_first() {
        let reasons = ["gone", "in use", "in use"].map(str::to_owned);
        assert_eq!(reason_counts(reasons.into_iter()), "2 in use, 1 gone");
        assert_eq!(reason_counts(std::iter::empty()), "none");
    }

    #[test]
    fn dry_run_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.tmp");
        std::fs::write(&a, [0_u8; 10]).unwrap();
        let report = ScanReport {
            options: vec![scanned("one", "cache", vec![file(&a, 10)])],
            ..ScanReport::default()
        };
        let finished = run(
            job(report, Mode::DryRun, RuleSet::default()),
            &facilities(ProcessList::default()),
            |_, _| {},
        );
        assert!(a.exists());
        assert!(finished.report.dry_run);
        assert_eq!(finished.report.freed().0, 10);
    }

    #[test]
    fn running_sources_are_skipped_and_offered_for_retry() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.tmp");
        let b = dir.path().join("b.tmp");
        std::fs::write(&a, [0_u8; 10]).unwrap();
        std::fs::write(&b, [0_u8; 20]).unwrap();
        let report = ScanReport {
            options: vec![
                scanned("blocked", "cache", vec![file(&a, 10)]),
                scanned("free", "cache", vec![file(&b, 20)]),
            ],
            ..ScanReport::default()
        };
        let mut record = FlushRecord::new(false, CancelToken::new());
        let finished = run(
            job(report, Mode::Execute, running_rules()),
            &facilities(ProcessList::from_entries([("blocked.exe", true)])),
            |elapsed, step| record.apply(elapsed, step),
        );
        record.finish(&finished.report, finished.elapsed_ms, 10);
        assert!(a.exists());
        assert!(!b.exists());
        assert_eq!(record.problems().len(), 1);
        assert_eq!(
            record.problems()[0].state,
            LineState::Skipped("blocked.exe is running".to_owned())
        );
        assert_eq!(record.planned_bytes, 20);
        assert_eq!(record.retry.len(), 1);
        assert_eq!(
            record.retry_label().as_deref(),
            Some("Retry blocked · cache")
        );
    }

    #[test]
    fn a_cancelled_flush_drops_lines_that_never_ran() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.tmp");
        std::fs::write(&a, [0_u8; 10]).unwrap();
        let report = ScanReport {
            options: vec![scanned("one", "cache", vec![file(&a, 10)])],
            ..ScanReport::default()
        };
        let job = job(report, Mode::Execute, RuleSet::default());
        job.cancel.cancel();
        let mut record = FlushRecord::new(false, job.cancel.clone());
        let finished = run(job, &facilities(ProcessList::default()), |elapsed, step| {
            record.apply(elapsed, step);
        });
        record.finish(&finished.report, finished.elapsed_ms, 10);
        assert!(a.exists());
        assert!(record.cancelled);
        assert_eq!(record.lines.len(), 0);
        assert_eq!(record.retry.len(), 0);
    }

    #[test]
    fn labels_lowercase_plain_words_only() {
        assert_eq!(line_label("Chrome", "Cache", false), "Chrome · cache");
        assert_eq!(
            line_label("Windows", "DNS cache", false),
            "Windows · DNS cache"
        );
        assert_eq!(line_label("Recycle Bin", "Empty", true), "Recycle Bin");
    }
}
