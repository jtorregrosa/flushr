//! The deletion plan: exactly what a flush will touch, built only from a scan.

use std::collections::{BTreeMap, HashSet};

use flushr_core::rules::{CleanerId, OptionId};
use flushr_core::size::ByteSize;
use flushr_scan::{Item, ItemKind, Operation, OptionStatus, ScanReport, Selection, Target};
use serde::Serialize;

use crate::protect::{ProtectedPaths, check_registry_key, normalize};
use crate::report::{Blocked, Refused};

/// One option of the plan and the items it will touch, in scan order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedOption {
    /// The source.
    pub cleaner: CleanerId,
    /// The option.
    pub option: OptionId,
    /// The items, contents before their folders.
    pub items: Vec<Item>,
    /// Bytes the deleted files hold.
    pub bytes: ByteSize,
}

/// A reviewed list of what a flush will do. It never contains anything the
/// scan did not list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletionPlan {
    /// Options to run, in report order.
    pub options: Vec<PlannedOption>,
    /// Sources left out because their application is running.
    pub blocked: Vec<Blocked>,
    /// Protected items left out.
    pub refused: Vec<Refused>,
}

impl DeletionPlan {
    /// Builds the plan from a scan.
    ///
    /// Only selected, supported options are planned; sources in `running` are
    /// blocked; protected items are refused; an item listed by several options
    /// is planned once, under the first.
    #[must_use]
    pub fn build(
        report: &ScanReport,
        selection: &Selection,
        protected: &ProtectedPaths,
        running: &BTreeMap<CleanerId, String>,
    ) -> Self {
        let mut plan = Self::default();
        let mut seen = HashSet::new();
        for scanned in &report.options {
            if !matches!(scanned.status, OptionStatus::Complete)
                || !selection.includes(&scanned.cleaner, &scanned.option)
            {
                continue;
            }
            if let Some(reason) = running.get(&scanned.cleaner) {
                if !plan.blocked.iter().any(|b| b.cleaner == scanned.cleaner) {
                    plan.blocked.push(Blocked {
                        cleaner: scanned.cleaner.clone(),
                        reason: reason.clone(),
                    });
                }
                continue;
            }
            let mut planned = PlannedOption {
                cleaner: scanned.cleaner.clone(),
                option: scanned.option.clone(),
                items: Vec::new(),
                bytes: ByteSize::default(),
            };
            for item in &scanned.items {
                if !seen.insert(identity(item)) {
                    continue;
                }
                if let Some(reason) = refusal(protected, &item.target) {
                    plan.refused.push(Refused {
                        cleaner: scanned.cleaner.clone(),
                        option: scanned.option.clone(),
                        target: item.target.clone(),
                        reason,
                    });
                    continue;
                }
                if item.kind == ItemKind::Native
                    || (item.kind == ItemKind::File && item.operation == Operation::Delete)
                {
                    planned.bytes = ByteSize(planned.bytes.0.saturating_add(item.bytes));
                }
                planned.items.push(item.clone());
            }
            plan.options.push(planned);
        }
        plan
    }

    /// Bytes the plan's deleted files hold.
    #[must_use]
    pub fn bytes(&self) -> ByteSize {
        self.options.iter().map(|option| option.bytes).sum()
    }

    /// Number of planned items.
    #[must_use]
    pub fn items(&self) -> usize {
        self.options.iter().map(|option| option.items.len()).sum()
    }
}

/// Why the target may not be touched.
pub(crate) fn refusal(protected: &ProtectedPaths, target: &Target) -> Option<String> {
    match target {
        Target::Path { path } => protected.check(path),
        Target::Registry { key, .. } => check_registry_key(key),
        Target::Native { .. } => None,
    }
}

fn identity(item: &Item) -> String {
    match &item.target {
        Target::Path { path } => match &item.operation {
            // Several edits or row cleaners of one file are distinct items.
            Operation::Edit(edit) => format!("p:{}|{edit:?}", normalize(path)),
            Operation::Modify { command } => format!("p:{}|{command}", normalize(path)),
            Operation::Delete => format!("p:{}", normalize(path)),
        },
        Target::Registry { key, value } => format!(
            "r:{}|{}",
            key.to_lowercase(),
            value.as_deref().map(str::to_lowercase).unwrap_or_default()
        ),
        Target::Native { command } => format!("n:{command}"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use flushr_core::rules::{CleanerId, OptionId};
    use flushr_core::size::ByteSize;
    use flushr_scan::{
        Item, ItemKind, Operation, OptionRef, OptionScan, OptionStatus, ScanReport, Selection,
        Target,
    };

    use super::DeletionPlan;
    use crate::protect::{Depth, ProtectedPaths};

    fn file(path: &str, bytes: u64) -> Item {
        Item {
            target: Target::Path {
                path: PathBuf::from(path),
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
            files: items.len() as u64,
            bytes: ByteSize(items.iter().map(|item| item.bytes).sum()),
            items,
            artifacts: Vec::new(),
        }
    }

    fn report() -> ScanReport {
        ScanReport {
            options: vec![
                scanned(
                    "app",
                    "cache",
                    vec![file(r"C:\t\a.tmp", 100), file(r"C:\t\b.tmp", 50)],
                ),
                scanned(
                    "app",
                    "logs",
                    vec![file(r"c:\T\A.TMP", 100), file(r"C:\t\c.log", 7)],
                ),
                scanned("other", "cache", vec![file(r"C:\o\x", 1)]),
                OptionScan {
                    status: OptionStatus::Unsupported {
                        commands: vec!["json".to_owned()],
                    },
                    ..scanned("app", "prefs", vec![])
                },
            ],
            ..ScanReport::default()
        }
    }

    fn only(cleaner: &str, option: &str) -> OptionRef {
        OptionRef {
            cleaner: CleanerId::new(cleaner),
            option: Some(OptionId::new(option)),
        }
    }

    #[test]
    fn plans_only_selected_supported_options() {
        let selection = Selection::Only(vec![only("app", "cache"), only("app", "prefs")]);
        let plan = DeletionPlan::build(
            &report(),
            &selection,
            &ProtectedPaths::new(),
            &BTreeMap::new(),
        );
        assert_eq!(plan.options.len(), 1);
        assert_eq!(plan.options[0].option.as_str(), "cache");
        assert_eq!(plan.bytes(), ByteSize(150));
    }

    #[test]
    fn shared_items_are_planned_once_under_the_first_option() {
        let plan = DeletionPlan::build(
            &report(),
            &Selection::All,
            &ProtectedPaths::new(),
            &BTreeMap::new(),
        );
        assert_eq!(plan.options[0].items.len(), 2);
        assert_eq!(plan.options[1].items.len(), 1);
        assert_eq!(plan.options[1].bytes, ByteSize(7));
        assert_eq!(plan.items(), 4);
    }

    #[test]
    fn running_sources_are_blocked_and_protected_items_refused() {
        let running = BTreeMap::from([(CleanerId::new("app"), "app.exe is running".to_owned())]);
        let protected = ProtectedPaths::new().with(r"C:\o", Depth::Any);
        let plan = DeletionPlan::build(&report(), &Selection::All, &protected, &running);
        assert_eq!(plan.blocked.len(), 1);
        assert_eq!(plan.blocked[0].reason, "app.exe is running");
        assert_eq!(plan.options.len(), 1);
        assert_eq!(plan.options[0].items.len(), 0);
        assert_eq!(plan.refused.len(), 1);
    }
}
