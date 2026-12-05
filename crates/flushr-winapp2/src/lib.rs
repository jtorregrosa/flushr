//! winapp2.ini loader.
//!
//! winapp2.ini is the community cleaner database used by CCleaner and BleachBit on Windows.
//! flushr treats it as untrusted downloaded data: it is parsed strictly, nothing in it runs, and
//! its entries map onto the same [`flushr_core::rules`] model as CleanerML, as community
//! sources that are never selected by default.
//!
//! Entries are grouped into sources by `Section` or by `LangSecRef`; applications that a shipped
//! CleanerML cleaner already covers are skipped, so the same app does not appear twice.
//!
//! ```
//! use flushr_core::rules::RuleSet;
//!
//! let text = "; Version: 261121\n\
//!             [Thorium Cache *]\n\
//!             Section=Thorium Web Browser\n\
//!             FileKey1=%LocalAppData%\\Thorium\\User Data\\Default\\Cache|*.*|RECURSE\n";
//! let community = flushr_winapp2::load(text, &RuleSet::default());
//! assert!(community.issues.is_empty());
//! assert_eq!(community.version.as_deref(), Some("261121"));
//! let cleaner = &community.rules.cleaners[0];
//! assert_eq!(cleaner.id.as_str(), "winapp2_thorium_web_browser");
//! assert_eq!(cleaner.options[0].label, "Thorium Cache");
//! ```
#![forbid(unsafe_code)]

pub mod fetch;
mod ini;
mod report;
pub mod store;
mod translate;
mod update;

use std::collections::{BTreeMap, HashMap, HashSet};

use flushr_core::catalog::Category;
use flushr_core::rules::{Cleaner, CleanerId, CleanerOption, OptionId, RuleSet};

pub use report::{Issue, IssueReason};
use translate::{GroupKey, translate};
pub use update::{Outcome, UpdateError, update};

/// Largest file accepted, in bytes. The current file is under 2 MiB.
pub const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;

/// Prefix of every community cleaner id.
pub const ID_PREFIX: &str = "winapp2_";

/// Description of every community cleaner.
pub const DESCRIPTION: &str = "Community cleaner from winapp2.ini";

/// What a winapp2.ini file contributes.
#[derive(Debug, Default)]
pub struct Community {
    /// Value of the `; Version:` header, when present.
    pub version: Option<String>,
    /// Community cleaners, ids starting with [`ID_PREFIX`].
    pub rules: RuleSet,
    /// Category of every community cleaner.
    pub categories: BTreeMap<CleanerId, Category>,
    /// Sources left out because a shipped cleaner covers the same application.
    pub skipped: Vec<Skipped>,
    /// Entries and lines that were not loaded, in file order.
    pub issues: Vec<Issue>,
}

/// A community source left out in favour of a shipped cleaner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// Label the source would have had.
    pub label: String,
    /// The shipped cleaner that covers it.
    pub cleaner: CleanerId,
}

/// How a `LangSecRef` number groups its entries.
enum Grouping {
    /// One source for every entry with the number.
    Shared {
        label: &'static str,
        category: Category,
        equivalent: Option<&'static str>,
    },
    /// Every entry is its own source.
    PerEntry(Category),
}

fn lang_sec_ref(number: &str) -> Grouping {
    use Category::{Apps, Browsers, Media, Other, System};
    let shared = |label, category, equivalent| Grouping::Shared {
        label,
        category,
        equivalent,
    };
    match number {
        "3001" => shared("Internet Explorer", Browsers, Some("internet_explorer")),
        "3005" | "3006" => shared("Microsoft Edge", Browsers, Some("microsoft_edge")),
        "3021" | "3022" | "3024" => Grouping::PerEntry(Apps),
        "3023" => Grouping::PerEntry(Media),
        "3025" => Grouping::PerEntry(System),
        "3026" => shared("Firefox", Browsers, Some("firefox")),
        "3027" => shared("Opera", Browsers, Some("opera")),
        "3028" => shared("Safari", Browsers, Some("safari_windows")),
        "3029" => shared("Google Chrome", Browsers, Some("google_chrome")),
        "3030" => shared("Thunderbird", Apps, Some("thunderbird")),
        "3031" => shared("Windows Store", System, None),
        "3032" => shared("CCleaner Browser", Browsers, None),
        "3033" => shared("Vivaldi", Browsers, Some("vivaldi")),
        "3034" => shared("Brave", Browsers, Some("brave")),
        "3035" => shared("Opera GX", Browsers, None),
        "3036" => shared("Spotify", Media, None),
        "3037" => shared("Avast Secure Browser", Browsers, None),
        "3038" => shared("AVG Secure Browser", Browsers, None),
        "3039" => shared("Arc", Browsers, None),
        "3043" => shared("Norton Secure Browser", Browsers, None),
        "3044" => shared("Avira Secure Browser", Browsers, None),
        _ => Grouping::PerEntry(Other),
    }
}

fn section_category(section: &str) -> Category {
    if section.eq_ignore_ascii_case("Games") {
        Category::Media
    } else if section.to_ascii_lowercase().ends_with("browser") {
        Category::Browsers
    } else {
        Category::Apps
    }
}

/// Lower-cased ASCII, runs of anything else than `[a-z0-9]` as `_`, trimmed; `entry` if empty.
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "entry".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Name used to match community sources with shipped cleaners.
fn norm(text: &str) -> String {
    let lower = text.trim().to_ascii_lowercase();
    let lower = lower.strip_suffix(" web browser").unwrap_or(&lower);
    lower.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// Returns `base`, or `base_2`, `base_3`, … whichever is not used yet, and marks it used.
fn unique(base: &str, used: &mut HashSet<String>) -> String {
    let mut candidate = base.to_owned();
    let mut n = 2;
    while !used.insert(candidate.clone()) {
        candidate = format!("{base}_{n}");
        n += 1;
    }
    candidate
}

struct Group {
    label: String,
    category: Category,
    equivalent: Option<&'static str>,
    options: Vec<CleanerOption>,
}

/// Loads `text` (the contents of winapp2.ini) against the `shipped` CleanerML rules.
///
/// Faulty entries are reported in [`Community::issues`] and left out; the rest still load. A
/// file larger than [`MAX_FILE_BYTES`] is rejected whole.
#[must_use]
pub fn load(text: &str, shipped: &RuleSet) -> Community {
    let mut community = Community::default();
    if text.len() > MAX_FILE_BYTES {
        community.issues.push(Issue::new(
            0,
            None,
            IssueReason::TooLarge { bytes: text.len() },
        ));
        return community;
    }
    let parsed = ini::parse(text);
    community.version = parsed.version;
    community.issues = parsed.issues;
    let groups = group_entries(&parsed.entries, &mut community.issues);
    add_groups(groups, shipped, &mut community);
    community
}

/// Translates the entries and groups them into sources, in order of first appearance.
fn group_entries(entries: &[ini::Entry], issues: &mut Vec<Issue>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for entry in entries {
        let translated = match translate(entry) {
            Ok(Some(translated)) => translated,
            Ok(None) => continue,
            Err(issue) => {
                issues.push(issue);
                continue;
            }
        };
        let (key, label, category, equivalent) = match &translated.group {
            GroupKey::Section(section) => (
                Some(format!("s:{}", section.to_ascii_lowercase())),
                section.clone(),
                section_category(section),
                None,
            ),
            GroupKey::LangSecRef(number) => match lang_sec_ref(number) {
                Grouping::Shared {
                    label,
                    category,
                    equivalent,
                } => (
                    Some(format!("n:{label}")),
                    label.to_owned(),
                    category,
                    equivalent,
                ),
                Grouping::PerEntry(category) => {
                    (None, translated.option.label.clone(), category, None)
                }
            },
        };
        let slot = key.as_ref().and_then(|k| index.get(k).copied());
        if let Some(slot) = slot {
            groups[slot].options.push(translated.option);
        } else {
            if let Some(key) = key {
                index.insert(key, groups.len());
            }
            groups.push(Group {
                label,
                category,
                equivalent,
                options: vec![translated.option],
            });
        }
    }
    groups
}

/// Drops groups covered by a shipped cleaner and adds the rest as community cleaners.
fn add_groups(groups: Vec<Group>, shipped: &RuleSet, community: &mut Community) {
    let shipped_names: Vec<(String, String, &CleanerId)> = shipped
        .cleaners
        .iter()
        .map(|c| (norm(&c.label), norm(c.id.as_str()), &c.id))
        .collect();
    let mut used_ids = HashSet::new();
    for group in groups {
        let covered = group
            .equivalent
            .and_then(|id| shipped.cleaner(id))
            .map(|c| c.id.clone())
            .or_else(|| {
                let name = norm(&group.label);
                shipped_names
                    .iter()
                    .find(|(label, id, _)| *label == name || *id == name)
                    .map(|(_, _, id)| (*id).clone())
            });
        if let Some(cleaner) = covered {
            community.skipped.push(Skipped {
                label: group.label,
                cleaner,
            });
            continue;
        }
        let id = CleanerId::new(unique(
            &format!("{ID_PREFIX}{}", slug(&group.label)),
            &mut used_ids,
        ));
        let mut option_ids = HashSet::new();
        let options = group
            .options
            .into_iter()
            .map(|mut option| {
                option.id = OptionId::new(unique(&slug(&option.label), &mut option_ids));
                option
            })
            .collect();
        community.categories.insert(id.clone(), group.category);
        community.rules.cleaners.push(Cleaner {
            id,
            label: group.label,
            description: Some(DESCRIPTION.to_owned()),
            running: Vec::new(),
            vars: Vec::new(),
            options,
        });
    }
    community.rules.cleaners.sort_by(|a, b| a.id.cmp(&b.id));
}

#[cfg(test)]
mod tests {
    use super::{norm, slug};

    #[test]
    fn slugs_and_names() {
        assert_eq!(slug("7-Zip"), "7_zip");
        assert_eq!(slug("  Thorium Web Browser "), "thorium_web_browser");
        assert_eq!(slug("µTorrent"), "torrent");
        assert_eq!(slug("***"), "entry");
        assert_eq!(norm("Thorium Web Browser"), "thorium");
        assert_eq!(norm("google_chrome"), "googlechrome");
    }
}
