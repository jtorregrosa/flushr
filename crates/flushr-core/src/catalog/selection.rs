//! What the user switched on per source, and the derived row toggle.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Source;
use crate::rules::OptionId;

/// The options switched on for one source.
///
/// The row toggle has no state of its own: a source is on exactly when at least one of its
/// options is selected. Switching the row off remembers the selection so switching it on again
/// restores it. Persisted by the settings layer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSelection {
    /// Options currently switched on.
    pub selected: BTreeSet<OptionId>,
    /// The selection before the row was last switched off.
    pub remembered: Option<BTreeSet<OptionId>>,
}

impl Source {
    /// The selection a source starts with: its safe defaults are *not* switched on until the
    /// user switches the row on, so the initial selection is the defaults themselves.
    #[must_use]
    pub fn default_selection(&self) -> SourceSelection {
        SourceSelection {
            selected: self.defaults(),
            remembered: None,
        }
    }

    /// The row toggle state: on when at least one option is selected.
    #[must_use]
    pub fn is_on(&self, selection: &SourceSelection) -> bool {
        selection.selected.iter().any(|id| self.selectable(id))
    }

    /// Switches the whole row on or off.
    ///
    /// On restores the remembered selection; failing that, the safe defaults; failing that
    /// (every option carries a tag), every supported option. Off remembers the selection and
    /// clears it.
    pub fn set_row(&self, selection: &mut SourceSelection, on: bool) {
        if on {
            if self.is_on(selection) {
                return;
            }
            let remembered: BTreeSet<OptionId> = selection
                .remembered
                .take()
                .unwrap_or_default()
                .into_iter()
                .filter(|id| self.selectable(id))
                .collect();
            selection.selected = if !remembered.is_empty() {
                remembered
            } else if !self.defaults().is_empty() {
                self.defaults()
            } else {
                self.options
                    .iter()
                    .filter(|o| o.supported)
                    .map(|o| o.id.clone())
                    .collect()
            };
        } else if self.is_on(selection) {
            selection.remembered = Some(std::mem::take(&mut selection.selected));
        } else {
            selection.selected.clear();
        }
    }

    /// Switches one option on or off. Unknown and unsupported options are ignored.
    pub fn set_option(&self, selection: &mut SourceSelection, id: &OptionId, on: bool) {
        if !self.selectable(id) {
            return;
        }
        if on {
            selection.selected.insert(id.clone());
        } else {
            selection.selected.remove(id);
        }
    }

    /// The receipt line detail, e.g. `1 of 15 on`.
    #[must_use]
    pub fn detail(&self, selection: &SourceSelection) -> String {
        let on = selection
            .selected
            .iter()
            .filter(|id| self.selectable(id))
            .count();
        format!("{on} of {} on", self.options.len())
    }

    fn defaults(&self) -> BTreeSet<OptionId> {
        self.options
            .iter()
            .filter(|o| o.default_on)
            .map(|o| o.id.clone())
            .collect()
    }

    fn selectable(&self, id: &OptionId) -> bool {
        self.option(id.as_str()).is_some_and(|o| o.supported)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::sample;
    use super::*;

    fn ids(selection: &SourceSelection) -> Vec<&str> {
        selection.selected.iter().map(OptionId::as_str).collect()
    }

    #[test]
    fn first_switch_on_selects_the_safe_defaults() {
        let (catalog, _) = sample();
        let chrome = catalog.source("google_chrome").unwrap();
        let mut selection = SourceSelection::default();
        assert!(!chrome.is_on(&selection));
        chrome.set_row(&mut selection, true);
        assert!(chrome.is_on(&selection));
        assert_eq!(ids(&selection), ["crash_reports", "history"]);
        assert_eq!(
            ids(&chrome.default_selection()),
            ["crash_reports", "history"]
        );
    }

    #[test]
    fn switching_back_on_restores_the_last_selection() {
        let (catalog, _) = sample();
        let chrome = catalog.source("google_chrome").unwrap();
        let mut selection = chrome.default_selection();
        chrome.set_option(&mut selection, &OptionId::new("cookies"), true);
        chrome.set_option(&mut selection, &OptionId::new("history"), false);
        chrome.set_row(&mut selection, false);
        assert!(!chrome.is_on(&selection));
        assert_eq!(ids(&selection), Vec::<&str>::new());
        chrome.set_row(&mut selection, true);
        assert_eq!(ids(&selection), ["cookies", "crash_reports"]);
        assert_eq!(selection.remembered, None);
    }

    #[test]
    fn last_option_off_switches_the_row_off() {
        let (catalog, _) = sample();
        let chrome = catalog.source("google_chrome").unwrap();
        let mut selection = SourceSelection::default();
        chrome.set_option(&mut selection, &OptionId::new("history"), true);
        assert!(chrome.is_on(&selection));
        assert_eq!(chrome.detail(&selection), "1 of 5 on");
        chrome.set_option(&mut selection, &OptionId::new("history"), false);
        assert!(!chrome.is_on(&selection));
    }

    #[test]
    fn unsupported_and_unknown_options_cannot_be_selected() {
        let (catalog, _) = sample();
        let chrome = catalog.source("google_chrome").unwrap();
        let mut selection = SourceSelection::default();
        chrome.set_option(&mut selection, &OptionId::new("cache"), true);
        chrome.set_option(&mut selection, &OptionId::new("nope"), true);
        assert!(!chrome.is_on(&selection));
        assert_eq!(chrome.detail(&selection), "0 of 5 on");
    }

    #[test]
    fn row_without_defaults_selects_every_supported_option() {
        let (catalog, _) = sample();
        let leftovers = catalog.source("leftovers").unwrap();
        let mut selection = SourceSelection::default();
        leftovers.set_row(&mut selection, true);
        assert_eq!(ids(&selection), ["tmp"]);
    }
}
