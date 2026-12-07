//! The Settings screen model.
//!
//! [`build`] turns the settings, the cookies to keep list and the hosts found in browser
//! cookie databases into a [`SettingsView`]. [`discover_hosts`] finds those hosts. Both are
//! free of Tauri types, so they are tested with plain folders.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use flushr_clean::{ProtectedPaths, cookie_hosts};
use flushr_core::cookies::KeepList;
use flushr_core::rules::{ActionKind, RuleSet};
use flushr_core::size::Units;
use flushr_scan::{
    CancelToken, ItemKind, Operation, OptionRef, ScanRequest, Scanner, Selection, Target,
};
use flushr_settings::{Confirm, Language, Settings, Theme};
use serde::{Deserialize, Serialize};
use specta::Type;

/// General settings as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GeneralView {
    /// `system`, `paper` or `ink`.
    pub theme: String,
    /// `iec` or `si`.
    pub units: String,
    /// `auto` or `en`.
    pub language: String,
    /// Remember the window size and position.
    pub remember_window: bool,
}

/// Cleaning settings as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools, reason = "independent switches")]
pub struct CleaningView {
    /// Hide sources of applications that are not installed.
    pub only_installed: bool,
    /// Quit after a flush finishes.
    pub close_after_flush: bool,
    /// `hold` or `type`.
    pub confirm: String,
}

/// Update settings as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdatesView {
    /// Look for new versions.
    pub check: bool,
    /// Include beta releases.
    pub beta: bool,
    /// Use the community cleaner rules (winapp2.ini).
    pub community_cleaners: bool,
}

/// A site whose cookies survive a flush.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SiteView {
    /// The domain, which covers its subdomains.
    pub domain: String,
    /// Browsers that hold cookies for it, for example `Chrome · Firefox`; empty when unknown.
    pub note: String,
}

/// A folder or file flushr may delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LocationView {
    /// The absolute path.
    pub path: String,
    /// `folder`, `file`, `missing` or `protected`.
    pub kind: String,
}

/// Advanced settings as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedView {
    /// Write detailed messages to the log.
    pub debug_log: bool,
    /// Folder that holds the log files, when the data folder is known.
    pub log_dir: Option<String>,
}

/// Everything the Settings screen draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// General section.
    pub general: GeneralView,
    /// Cleaning section.
    pub cleaning: CleaningView,
    /// Cookies to keep, sorted.
    pub sites: Vec<SiteView>,
    /// Custom locations in the order they were added.
    pub locations: Vec<LocationView>,
    /// Updates section.
    pub updates: UpdatesView,
    /// Advanced section.
    pub advanced: AdvancedView,
}

/// A host found in a browser cookie database, for the site picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HostView {
    /// The host name.
    pub host: String,
    /// Browsers that hold cookies for it.
    pub browsers: Vec<String>,
    /// Already covered by the keep list.
    pub kept: bool,
}

/// A host and the browsers that hold cookies for it.
pub type Hosts = BTreeMap<String, BTreeSet<String>>;

/// Builds the Settings screen model.
#[must_use]
pub fn build(
    settings: &Settings,
    log_dir: Option<&Path>,
    keep: &KeepList,
    hosts: &Hosts,
    protected: &ProtectedPaths,
) -> SettingsView {
    SettingsView {
        general: GeneralView {
            theme: match settings.general.theme {
                Theme::System => "system",
                Theme::Paper => "paper",
                Theme::Ink => "ink",
            }
            .to_owned(),
            units: match settings.general.units {
                Units::Iec => "iec",
                Units::Si => "si",
            }
            .to_owned(),
            language: match settings.general.language {
                Language::Auto => "auto",
                Language::En => "en",
            }
            .to_owned(),
            remember_window: settings.general.remember_window,
        },
        cleaning: CleaningView {
            only_installed: settings.cleaning.only_installed,
            close_after_flush: settings.cleaning.close_after_flush,
            confirm: match settings.cleaning.confirm {
                Confirm::Hold => "hold",
                Confirm::Type => "type",
            }
            .to_owned(),
        },
        sites: keep
            .iter()
            .map(|domain| SiteView {
                note: note(domain, hosts),
                domain: domain.to_owned(),
            })
            .collect(),
        locations: settings
            .cleaning
            .custom_locations
            .iter()
            .map(|path| LocationView {
                kind: kind(path, protected).to_owned(),
                path: path.clone(),
            })
            .collect(),
        updates: UpdatesView {
            check: settings.updates.check,
            beta: settings.updates.beta,
            community_cleaners: settings.updates.community_cleaners,
        },
        advanced: AdvancedView {
            debug_log: settings.advanced.debug_log,
            log_dir: log_dir.map(|dir| dir.display().to_string()),
        },
    }
}

/// The picker rows: every discovered host, marked when the keep list covers it.
#[must_use]
pub fn host_rows(hosts: &Hosts, keep: &KeepList) -> Vec<HostView> {
    hosts
        .iter()
        .map(|(host, browsers)| HostView {
            host: host.clone(),
            browsers: browsers.iter().cloned().collect(),
            kept: keep.keeps(host),
        })
        .collect()
}

/// Browsers holding cookies for `domain` or any of its subdomains, `Chrome · Firefox`.
fn note(domain: &str, hosts: &Hosts) -> String {
    let mut browsers = BTreeSet::new();
    for (host, found) in hosts {
        if covers(domain, host) {
            browsers.extend(found.iter().map(|label| short_name(label)));
        }
    }
    browsers.into_iter().collect::<Vec<_>>().join(" \u{b7} ")
}

fn covers(domain: &str, host: &str) -> bool {
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|rest| rest.ends_with('.'))
}

/// `Google Chrome` → `Chrome`, `Microsoft Edge` → `Edge`.
fn short_name(label: &str) -> &str {
    label
        .strip_prefix("Google ")
        .or_else(|| label.strip_prefix("Microsoft "))
        .unwrap_or(label)
}

fn kind(path: &str, protected: &ProtectedPaths) -> &'static str {
    if protected.check(Path::new(path)).is_some() {
        return "protected";
    }
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => "folder",
        Ok(_) => "file",
        Err(_) => "missing",
    }
}

/// Finds the hosts in every browser cookie database, with the browsers that hold them.
/// Databases that cannot be read are skipped.
#[must_use]
pub fn discover_hosts(rules: &RuleSet) -> Hosts {
    let mut hosts = Hosts::new();
    for (browser, file) in cookie_files(rules) {
        let found = cookie_hosts([file.as_path()]);
        for host in found.hosts {
            hosts.entry(host).or_default().insert(browser.clone());
        }
    }
    hosts
}

/// The cookie databases the rules know about, each with the label of its application.
fn cookie_files(rules: &RuleSet) -> Vec<(String, PathBuf)> {
    let refs: Vec<OptionRef> = rules
        .cleaners
        .iter()
        .flat_map(|cleaner| {
            cleaner
                .options
                .iter()
                .filter(|option| {
                    option
                        .actions
                        .iter()
                        .any(|action| action.kind == ActionKind::Cookie)
                })
                .map(|option| OptionRef {
                    cleaner: cleaner.id.clone(),
                    option: Some(option.id.clone()),
                })
        })
        .collect();
    let request = ScanRequest {
        selection: Selection::Only(refs),
        ..ScanRequest::default()
    };
    let report = Scanner::new(
        rules,
        flushr_clean::Session::current().environment(),
        flushr_clean::Session::current().registry(),
    )
    .scan(&request, None, &CancelToken::new());
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for option in &report.options {
        let label = rules
            .cleaner(option.cleaner.as_str())
            .map_or_else(|| option.cleaner.as_str().to_owned(), |c| c.label.clone());
        for item in &option.items {
            let is_cookie =
                matches!(&item.operation, Operation::Modify { command } if command == "cookie");
            if let (true, ItemKind::File, Target::Path { path }) =
                (is_cookie, item.kind, &item.target)
                && !files.iter().any(|(_, known)| known == path)
            {
                files.push((label.clone(), path.clone()));
            }
        }
    }
    files
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use flushr_clean::Depth;

    use super::*;

    fn hosts() -> Hosts {
        let mut hosts = Hosts::new();
        hosts
            .entry("accounts.google.com".to_owned())
            .or_default()
            .extend(["Google Chrome".to_owned(), "Firefox".to_owned()]);
        hosts
            .entry("github.com".to_owned())
            .or_default()
            .insert("Google Chrome".to_owned());
        hosts
            .entry("notgithub.com".to_owned())
            .or_default()
            .insert("Opera".to_owned());
        hosts
    }

    #[test]
    fn sites_note_the_browsers_of_their_subdomains() {
        let keep = KeepList::from_domains(["google.com", "github.com", "proton.me"]).unwrap();
        let view = build(
            &Settings::default(),
            None,
            &keep,
            &hosts(),
            &ProtectedPaths::new(),
        );
        let notes: Vec<(&str, &str)> = view
            .sites
            .iter()
            .map(|site| (site.domain.as_str(), site.note.as_str()))
            .collect();
        assert_eq!(
            notes,
            [
                ("github.com", "Chrome"),
                ("google.com", "Chrome \u{b7} Firefox"),
                ("proton.me", ""),
            ]
        );
    }

    #[test]
    fn picker_marks_hosts_the_list_covers() {
        let keep = KeepList::from_domains(["google.com"]).unwrap();
        let rows = host_rows(&hosts(), &keep);
        let kept: Vec<(&str, bool)> = rows.iter().map(|r| (r.host.as_str(), r.kept)).collect();
        assert_eq!(
            kept,
            [
                ("accounts.google.com", true),
                ("github.com", false),
                ("notgithub.com", false)
            ]
        );
        assert_eq!(rows[0].browsers, ["Firefox", "Google Chrome"]);
    }

    #[test]
    fn locations_report_their_kind() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("obj");
        fs::create_dir(&folder).unwrap();
        let file = dir.path().join("a.log");
        fs::write(&file, "x").unwrap();
        let blocked = dir.path().join("blocked");
        let mut settings = Settings::default();
        settings.cleaning.custom_locations = [&folder, &file, &dir.path().join("gone"), &blocked]
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        let protected = ProtectedPaths::new().with(blocked.display().to_string(), Depth::Any);
        let view = build(&settings, None, &KeepList::new(), &Hosts::new(), &protected);
        let kinds: Vec<&str> = view.locations.iter().map(|l| l.kind.as_str()).collect();
        assert_eq!(kinds, ["folder", "file", "missing", "protected"]);
    }

    #[test]
    fn switches_follow_the_settings() {
        let mut settings = Settings::default();
        settings.general.theme = Theme::Ink;
        settings.general.units = Units::Si;
        settings.cleaning.confirm = Confirm::Type;
        settings.updates.community_cleaners = true;
        let view = build(
            &settings,
            Some(Path::new(r"C:\data\logs")),
            &KeepList::new(),
            &Hosts::new(),
            &ProtectedPaths::new(),
        );
        assert_eq!(view.general.theme, "ink");
        assert_eq!(view.general.units, "si");
        assert_eq!(view.cleaning.confirm, "type");
        assert!(view.updates.community_cleaners);
        assert!(view.cleaning.only_installed);
        assert!(!view.advanced.debug_log);
        assert_eq!(view.advanced.log_dir.as_deref(), Some(r"C:\data\logs"));
    }

    #[test]
    fn subdomain_matching_needs_a_dot() {
        assert!(covers("github.com", "github.com"));
        assert!(covers("github.com", "gist.github.com"));
        assert!(!covers("github.com", "notgithub.com"));
    }
}
