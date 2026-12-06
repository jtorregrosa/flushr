//! The source catalog: what the Clean view lists.
//!
//! Each loaded cleaner becomes one [`Source`]. The curated [`CatalogData`] adds what
//! CleanerML does not say: the category the source is grouped under, a [`Risk`] tag for
//! options with a real side effect, and which options need administrator rights or Expert
//! mode. From that the catalog derives each option's safe default.
//!
//! [`SourceSelection`] keeps what the user switched on per source and implements the derived
//! row toggle; [`Catalog::visible`] applies *Show only installed apps* and Expert mode.

mod data;
mod selection;

use std::collections::BTreeMap;

use serde::Serialize;

pub use data::{
    CatalogData, CatalogDataError, Category, CleanerEntry, OptionEntry, Risk, RiskLevel, RiskTag,
};
pub use selection::SourceSelection;

use crate::rules::{CleanerId, OptionId, RuleSet};

/// One option of a source as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags serialized as-is for the UI, not a state machine"
)]
pub struct SourceOption {
    /// Option id within the source.
    pub id: OptionId,
    /// Display name.
    pub label: String,
    /// Upstream CleanerML warning, shown as help text.
    pub warning: Option<String>,
    /// Risk tag, when cleaning has a real side effect.
    pub risk: Option<Risk>,
    /// Needs administrator rights.
    pub admin: bool,
    /// Only offered in Expert mode.
    pub expert: bool,
    /// flushr can run every action of the option.
    pub supported: bool,
    /// Selected the first time the source is switched on.
    pub default_on: bool,
}

/// An application or system area in the Clean view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// Cleaner id.
    pub id: CleanerId,
    /// Display name.
    pub label: String,
    /// Group in the Clean view.
    pub category: Category,
    /// The whole source is only shown in Expert mode.
    pub expert: bool,
    /// Comes from community winapp2.ini rules rather than the shipped rules.
    pub community: bool,
    /// Options in rule order.
    pub options: Vec<SourceOption>,
}

impl Source {
    /// Finds an option by id.
    #[must_use]
    pub fn option(&self, id: &str) -> Option<&SourceOption> {
        self.options.iter().find(|o| o.id.as_str() == id)
    }
}

/// Every source, in display order: by category, then by label (case-insensitive).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Catalog {
    /// Sources in display order.
    pub sources: Vec<Source>,
}

/// A mismatch between the loaded rules and the curated catalog data.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogIssue {
    /// A cleaner has no catalog entry; it is listed under *other*.
    #[error("cleaner `{cleaner}` has no catalog entry")]
    MissingCategory {
        /// Cleaner id.
        cleaner: String,
    },
    /// An option with an upstream warning has no reviewed catalog entry.
    #[error("option `{cleaner}/{option}` has a warning but no catalog entry")]
    MissingRisk {
        /// Cleaner id.
        cleaner: String,
        /// Option id.
        option: String,
    },
    /// The catalog names a cleaner that is not loaded.
    #[error("catalog entry `{cleaner}` matches no cleaner")]
    UnknownCleaner {
        /// Cleaner id.
        cleaner: String,
    },
    /// The catalog names an option its cleaner does not have.
    #[error("catalog entry `{cleaner}/{option}` matches no option")]
    UnknownOption {
        /// Cleaner id.
        cleaner: String,
        /// Option id.
        option: String,
    },
}

impl Catalog {
    /// Builds the catalog from the loaded rules and the curated data.
    ///
    /// Never fails: gaps and stale entries are returned as issues, and a cleaner without an
    /// entry is still listed under [`Category::Other`] with no risk tags.
    #[must_use]
    pub fn build(rules: &RuleSet, data: &CatalogData) -> (Self, Vec<CatalogIssue>) {
        let mut issues = Vec::new();
        let mut sources = Vec::with_capacity(rules.cleaners.len());

        for cleaner in &rules.cleaners {
            let entry = data.cleaners.get(cleaner.id.as_str());
            if entry.is_none() {
                issues.push(CatalogIssue::MissingCategory {
                    cleaner: cleaner.id.to_string(),
                });
            }
            let cleaner_admin = entry.is_some_and(|e| e.admin);
            let expert = entry.is_some_and(|e| e.expert);

            let options = cleaner
                .options
                .iter()
                .map(|option| {
                    let option_entry = entry.and_then(|e| e.options.get(option.id.as_str()));
                    if entry.is_some() && option.warning.is_some() && option_entry.is_none() {
                        issues.push(CatalogIssue::MissingRisk {
                            cleaner: cleaner.id.to_string(),
                            option: option.id.to_string(),
                        });
                    }
                    let risk = option_entry.and_then(|o| o.risk);
                    let admin = cleaner_admin || option_entry.is_some_and(|o| o.admin);
                    let supported = option.unsupported_commands().is_empty();
                    SourceOption {
                        id: option.id.clone(),
                        label: option.label.clone(),
                        warning: option.warning.clone(),
                        risk,
                        admin,
                        expert,
                        supported,
                        default_on: option_entry
                            .and_then(|o| o.default)
                            .unwrap_or(risk.is_none())
                            && supported
                            && !admin
                            && !expert,
                    }
                })
                .collect();

            if let Some(entry) = entry {
                for id in entry.options.keys() {
                    if cleaner.option(id).is_none() {
                        issues.push(CatalogIssue::UnknownOption {
                            cleaner: cleaner.id.to_string(),
                            option: id.clone(),
                        });
                    }
                }
            }

            sources.push(Source {
                id: cleaner.id.clone(),
                label: cleaner.label.clone(),
                category: entry.map_or(Category::Other, |e| e.category),
                expert,
                community: false,
                options,
            });
        }

        for id in data.cleaners.keys() {
            if rules.cleaner(id).is_none() && id != crate::rules::CUSTOM {
                issues.push(CatalogIssue::UnknownCleaner {
                    cleaner: id.clone(),
                });
            }
        }

        let mut catalog = Self { sources };
        catalog.sort();
        (catalog, issues)
    }

    /// Adds community cleaners (from winapp2.ini) as sources.
    ///
    /// Community sources are not reviewed, so they never raise catalog issues and none of
    /// their options is on by default. An option with a warning is tagged
    /// `IRREVERSIBLE` (caution); a cleaner missing from `categories` is listed under
    /// [`Category::Other`]. Cleaners whose id is already listed are ignored.
    pub fn add_community(&mut self, rules: &RuleSet, categories: &BTreeMap<CleanerId, Category>) {
        for cleaner in &rules.cleaners {
            if self.source(cleaner.id.as_str()).is_some() {
                continue;
            }
            let options = cleaner
                .options
                .iter()
                .map(|option| SourceOption {
                    id: option.id.clone(),
                    label: option.label.clone(),
                    warning: option.warning.clone(),
                    risk: option.warning.as_ref().map(|_| Risk {
                        tag: RiskTag::Irreversible,
                        level: RiskLevel::Caution,
                    }),
                    admin: false,
                    expert: false,
                    supported: option.unsupported_commands().is_empty(),
                    default_on: false,
                })
                .collect();
            self.sources.push(Source {
                id: cleaner.id.clone(),
                label: cleaner.label.clone(),
                category: categories
                    .get(&cleaner.id)
                    .copied()
                    .unwrap_or(Category::Other),
                expert: false,
                community: true,
                options,
            });
        }
        self.sort();
    }

    fn sort(&mut self) {
        self.sources
            .sort_by_cached_key(|s| (s.category, s.label.to_lowercase(), s.id.clone()));
    }

    /// Finds a source by cleaner id.
    #[must_use]
    pub fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.id.as_str() == id)
    }

    /// The sources to list, in display order.
    ///
    /// `present` tells whether a scan found anything for a cleaner (see
    /// `ScanReport::present_cleaners` in `flushr-scan`). With `only_installed`, absent sources
    /// are hidden, except *System*, which is always listed. Expert-only sources are hidden
    /// unless `expert` is set.
    pub fn visible(
        &self,
        present: impl Fn(&CleanerId) -> bool,
        only_installed: bool,
        expert: bool,
    ) -> Vec<&Source> {
        self.sources
            .iter()
            .filter(|s| expert || !s.expert)
            .filter(|s| !only_installed || s.id.as_str() == SYSTEM || present(&s.id))
            .collect()
    }
}

/// The flushr-authored cleaner for Windows itself, listed even when nothing was found.
const SYSTEM: &str = "system";

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::rules::{Action, ActionKind, Cleaner, CleanerOption, Filter, Search};

    fn action(kind: ActionKind) -> Action {
        let search = kind.needs_search().then_some(Search::File);
        Action {
            kind,
            search,
            path: None,
            filter: Filter::default(),
            project: None,
        }
    }

    pub(crate) fn option(id: &str, warning: Option<&str>, kind: ActionKind) -> CleanerOption {
        CleanerOption {
            id: OptionId::new(id),
            label: id.to_uppercase(),
            description: String::new(),
            warning: warning.map(str::to_owned),
            detect: Vec::new(),
            actions: vec![action(kind)],
        }
    }

    pub(crate) fn cleaner(id: &str, label: &str, options: Vec<CleanerOption>) -> Cleaner {
        Cleaner {
            id: CleanerId::new(id),
            label: label.to_owned(),
            description: None,
            running: Vec::new(),
            vars: Vec::new(),
            options,
        }
    }

    pub(crate) fn rules(mut cleaners: Vec<Cleaner>) -> RuleSet {
        cleaners.sort_by(|a, b| a.id.cmp(&b.id));
        RuleSet { cleaners }
    }

    pub(crate) fn chrome() -> Cleaner {
        cleaner(
            "google_chrome",
            "Google Chrome",
            vec![
                option(
                    "cache",
                    None,
                    ActionKind::Unsupported {
                        command: "json".into(),
                    },
                ),
                option("cookies", None, ActionKind::Delete),
                option("crash_reports", None, ActionKind::Delete),
                option("history", None, ActionKind::Delete),
                option(
                    "passwords",
                    Some("Saved passwords are lost."),
                    ActionKind::Delete,
                ),
            ],
        )
    }

    const DATA: &str = r#"
        [google_chrome]
        category = "browsers"
        options.cookies = { risk = "SIGNS OUT", level = "caution" }
        options.passwords = { risk = "IRREVERSIBLE", level = "danger" }

        [system]
        category = "system"
        options.logs = { admin = true }

        [deepscan]
        category = "dev"
        expert = true

        [opera]
        category = "browsers"
    "#;

    pub(crate) fn sample() -> (Catalog, Vec<CatalogIssue>) {
        let rules = rules(vec![
            chrome(),
            cleaner(
                "system",
                "System",
                vec![
                    option("tmp", None, ActionKind::Delete),
                    option("logs", None, ActionKind::Delete),
                ],
            ),
            cleaner(
                "deepscan",
                "Deep scan",
                vec![option("tmp", None, ActionKind::Delete)],
            ),
            cleaner(
                "opera",
                "Opera",
                vec![option("cache", None, ActionKind::Delete)],
            ),
        ]);
        Catalog::build(&rules, &CatalogData::parse(DATA).unwrap())
    }

    #[test]
    fn orders_sources_by_category_then_label() {
        let (catalog, issues) = sample();
        assert_eq!(issues, []);
        let ids: Vec<&str> = catalog.sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["system", "google_chrome", "opera", "deepscan"]);
        assert_eq!(
            catalog.source("google_chrome").unwrap().category,
            Category::Browsers
        );
    }

    #[test]
    fn derives_risks_and_safe_defaults() {
        let (catalog, _) = sample();
        let chrome = catalog.source("google_chrome").unwrap();
        let passwords = chrome.option("passwords").unwrap();
        assert_eq!(
            passwords.risk,
            Some(Risk {
                tag: RiskTag::Irreversible,
                level: RiskLevel::Danger
            })
        );
        assert_eq!(
            passwords.warning.as_deref(),
            Some("Saved passwords are lost.")
        );
        let on: Vec<&str> = chrome
            .options
            .iter()
            .filter(|o| o.default_on)
            .map(|o| o.id.as_str())
            .collect();
        assert_eq!(on, ["crash_reports", "history"]);
        assert!(!chrome.option("cache").unwrap().supported);

        let system = catalog.source("system").unwrap();
        assert!(system.option("logs").unwrap().admin);
        assert!(!system.option("logs").unwrap().default_on);
        assert!(system.option("tmp").unwrap().default_on);

        let deep = catalog.source("deepscan").unwrap();
        assert!(deep.expert && deep.options[0].expert && !deep.options[0].default_on);
    }

    #[test]
    fn reports_gaps_and_stale_entries() {
        let rules = rules(vec![
            cleaner("demo", "Demo", vec![option("a", None, ActionKind::Delete)]),
            cleaner(
                "opera",
                "Opera",
                vec![option("cache", Some("careful"), ActionKind::Delete)],
            ),
        ]);
        let data = CatalogData::parse(
            "[opera]\ncategory = \"browsers\"\noptions.gone = {}\n[ghost]\ncategory = \"apps\"\n[custom]\ncategory = \"system\"",
        )
        .unwrap();
        let (catalog, issues) = Catalog::build(&rules, &data);
        assert_eq!(catalog.source("demo").unwrap().category, Category::Other);
        assert_eq!(
            issues,
            [
                CatalogIssue::MissingCategory {
                    cleaner: "demo".into()
                },
                CatalogIssue::MissingRisk {
                    cleaner: "opera".into(),
                    option: "cache".into()
                },
                CatalogIssue::UnknownOption {
                    cleaner: "opera".into(),
                    option: "gone".into()
                },
                CatalogIssue::UnknownCleaner {
                    cleaner: "ghost".into()
                },
            ]
        );
        assert_eq!(issues[0].to_string(), "cleaner `demo` has no catalog entry");
    }

    #[test]
    fn hides_absent_and_expert_sources() {
        let (catalog, _) = sample();
        let present = BTreeSet::from([CleanerId::new("google_chrome")]);
        let ids = |v: Vec<&Source>| v.iter().map(|s| s.id.to_string()).collect::<Vec<_>>();

        assert_eq!(
            ids(catalog.visible(|id| present.contains(id), true, false)),
            ["system", "google_chrome"]
        );
        assert_eq!(
            ids(catalog.visible(|id| present.contains(id), false, false)),
            ["system", "google_chrome", "opera"]
        );
        assert_eq!(ids(catalog.visible(|_| true, true, true)).len(), 4);
    }

    #[test]
    fn community_sources_are_merged_but_never_on() {
        let (mut catalog, _) = sample();
        let community = rules(vec![
            cleaner(
                "winapp2_thorium",
                "Thorium",
                vec![
                    option("cache", None, ActionKind::Delete),
                    option("cookies", Some("Signs you out."), ActionKind::Delete),
                ],
            ),
            cleaner(
                "winapp2_misc",
                "Misc",
                vec![option("logs", None, ActionKind::Delete)],
            ),
            cleaner("opera", "Opera", vec![]),
        ]);
        let categories = BTreeMap::from([(CleanerId::new("winapp2_thorium"), Category::Browsers)]);
        catalog.add_community(&community, &categories);

        let ids: Vec<&str> = catalog.sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "system",
                "google_chrome",
                "opera",
                "winapp2_thorium",
                "deepscan",
                "winapp2_misc"
            ]
        );
        let opera = catalog.source("opera").unwrap();
        assert!(!opera.community && !opera.options.is_empty());

        let thorium = catalog.source("winapp2_thorium").unwrap();
        assert!(thorium.community);
        assert!(thorium.options.iter().all(|o| !o.default_on));
        assert_eq!(thorium.option("cache").unwrap().risk, None);
        assert_eq!(
            thorium.option("cookies").unwrap().risk,
            Some(Risk {
                tag: RiskTag::Irreversible,
                level: RiskLevel::Caution
            })
        );
        assert_eq!(
            catalog.source("winapp2_misc").unwrap().category,
            Category::Other
        );
    }
}
