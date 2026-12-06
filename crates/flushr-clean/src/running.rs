//! Detects sources whose application is running, so their files are left alone.

use std::collections::BTreeMap;
use std::path::Path;

use flushr_core::rules::{CleanerId, PathTemplate, RuleSet, RunningDetector, Segment};
use flushr_scan::Environment;

/// A snapshot of the running processes.
#[derive(Debug, Clone, Default)]
pub struct ProcessList {
    /// Lower-case executable name and whether the current user owns the process.
    entries: Vec<(String, bool)>,
}

impl ProcessList {
    /// Builds a list from `(executable name, owned by the current user)` pairs.
    #[must_use]
    pub fn from_entries<I, S>(entries: I) -> Self
    where
        I: IntoIterator<Item = (S, bool)>,
        S: AsRef<str>,
    {
        Self {
            entries: entries
                .into_iter()
                .map(|(name, mine)| (name.as_ref().to_lowercase(), mine))
                .collect(),
        }
    }

    /// Reads the processes of this machine, "mine" meaning owned by the process account. An
    /// unreadable process table yields an empty list.
    #[must_use]
    pub fn from_system() -> Self {
        Self::from_system_for(None)
    }

    /// Reads the processes of this machine, "mine" meaning owned by the user with SID `user`,
    /// or by the process account when `None`.
    #[must_use]
    pub fn from_system_for(user: Option<&str>) -> Self {
        use std::str::FromStr as _;
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, Uid, UpdateKind};

        let Ok(mut system) = System::new() else {
            return Self::default();
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_user(UpdateKind::OnlyIfNotSet),
        );
        let me = match user {
            Some(sid) => Uid::from_str(sid).ok(),
            None => sysinfo::get_current_pid()
                .ok()
                .and_then(|pid| system.process(pid))
                .and_then(|process| process.user_id().cloned()),
        };
        Self {
            entries: system
                .processes()
                .values()
                .map(|process| {
                    let mine = me.is_some() && process.user_id() == me.as_ref();
                    (process.name().to_string_lossy().to_lowercase(), mine)
                })
                .collect(),
        }
    }

    #[cfg(test)]
    pub(crate) fn runs_for_test(&self, name: &str, same_user: bool) -> bool {
        self.runs(name, same_user)
    }

    fn runs(&self, name: &str, same_user: bool) -> bool {
        let name = name.to_lowercase();
        self.entries
            .iter()
            .any(|(running, mine)| *running == name && (*mine || !same_user))
    }
}

/// Sources blocked because their application is running, with the reason.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningApps(BTreeMap<CleanerId, String>);

impl RunningApps {
    /// Checks every cleaner's running detectors.
    #[must_use]
    pub fn detect(rules: &RuleSet, env: &Environment, processes: &ProcessList) -> Self {
        let mut found = BTreeMap::new();
        for cleaner in &rules.cleaners {
            let reason = cleaner.running.iter().find_map(|detector| match detector {
                RunningDetector::Exe { name, same_user } => processes
                    .runs(name, *same_user)
                    .then(|| format!("{name} is running")),
                RunningDetector::Path(template) => lock_path_exists(template, env),
            });
            if let Some(reason) = reason {
                found.insert(cleaner.id.clone(), reason);
            }
        }
        Self(found)
    }

    /// A set built directly, for tests and callers that already know.
    #[must_use]
    pub fn from_reasons<I>(reasons: I) -> Self
    where
        I: IntoIterator<Item = (CleanerId, String)>,
    {
        Self(reasons.into_iter().collect())
    }

    /// Why `cleaner` is blocked, if it is.
    #[must_use]
    pub fn reason(&self, cleaner: &CleanerId) -> Option<&str> {
        self.0.get(cleaner).map(String::as_str)
    }

    /// Whether no source is blocked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every blocked source with its reason.
    #[must_use]
    pub fn reasons(&self) -> &BTreeMap<CleanerId, String> {
        &self.0
    }
}

/// Expands a lock path with the environment and reports it when it exists.
/// Unix-style paths and unknown variables never match.
fn lock_path_exists(template: &PathTemplate, env: &Environment) -> Option<String> {
    let raw = template.raw();
    if raw.starts_with('~')
        || raw.starts_with('/')
        || raw.starts_with('$') && !raw.starts_with("$$")
    {
        return None;
    }
    let mut candidates = vec![String::new()];
    for segment in template.segments() {
        let values: Vec<String> = match segment {
            Segment::Literal(text) => vec![text.clone()],
            Segment::Env(name) => env.get(name)?.to_vec(),
            Segment::Var(name) => env.builtin(name)?.to_vec(),
        };
        candidates = candidates
            .iter()
            .flat_map(|prefix| values.iter().map(move |value| format!("{prefix}{value}")))
            .collect();
    }
    candidates.into_iter().find_map(|candidate| {
        let found = if candidate.contains(['*', '?']) {
            glob::glob(&candidate)
                .ok()
                .and_then(|mut paths| paths.find_map(Result::ok))
        } else {
            Path::new(&candidate)
                .exists()
                .then(|| candidate.clone().into())
        };
        found.map(|path: std::path::PathBuf| format!("{} exists", path.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flushr_core::rules::{Cleaner, CleanerId};

    fn cleaner(id: &str, running: Vec<RunningDetector>) -> Cleaner {
        Cleaner {
            id: CleanerId::new(id),
            label: id.to_owned(),
            description: None,
            running,
            vars: Vec::new(),
            options: Vec::new(),
        }
    }

    fn exe(name: &str, same_user: bool) -> RunningDetector {
        RunningDetector::Exe {
            name: name.to_owned(),
            same_user,
        }
    }

    #[test]
    fn executable_names_match_case_insensitively() {
        let rules = RuleSet {
            cleaners: vec![cleaner("google_chrome", vec![exe("chrome.exe", true)])],
        };
        let env = Environment::from_pairs::<_, &str, &str>([]);
        let running = RunningApps::detect(
            &rules,
            &env,
            &ProcessList::from_entries([("Chrome.EXE", true)]),
        );
        assert_eq!(
            running.reason(&CleanerId::new("google_chrome")),
            Some("chrome.exe is running")
        );
    }

    #[test]
    fn same_user_ignores_processes_of_other_users() {
        let rules = RuleSet {
            cleaners: vec![
                cleaner("mine", vec![exe("app.exe", true)]),
                cleaner("anyone", vec![exe("app.exe", false)]),
            ],
        };
        let env = Environment::from_pairs::<_, &str, &str>([]);
        let running = RunningApps::detect(
            &rules,
            &env,
            &ProcessList::from_entries([("app.exe", false)]),
        );
        assert_eq!(running.reason(&CleanerId::new("mine")), None);
        assert!(running.reason(&CleanerId::new("anyone")).is_some());
    }

    #[test]
    fn lock_paths_match_when_they_exist() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        std::fs::create_dir(dir.path().join("profile1"))?;
        std::fs::write(dir.path().join("profile1").join("lock"), "")?;
        let env = Environment::from_pairs([("APPROOT", dir.path().display().to_string())]);
        let rules = RuleSet {
            cleaners: vec![
                cleaner(
                    "locked",
                    vec![RunningDetector::Path(PathTemplate::parse(
                        r"%AppRoot%\*\lock",
                    )?)],
                ),
                cleaner(
                    "free",
                    vec![RunningDetector::Path(PathTemplate::parse(
                        r"%AppRoot%\none\lock",
                    )?)],
                ),
                cleaner(
                    "unix",
                    vec![RunningDetector::Path(PathTemplate::parse("~/.app/lock")?)],
                ),
            ],
        };
        let running = RunningApps::detect(&rules, &env, &ProcessList::default());
        assert!(
            running
                .reason(&CleanerId::new("locked"))
                .is_some_and(|r| r.ends_with("lock exists"))
        );
        assert_eq!(running.reason(&CleanerId::new("free")), None);
        assert_eq!(running.reason(&CleanerId::new("unix")), None);
        Ok(())
    }
}
