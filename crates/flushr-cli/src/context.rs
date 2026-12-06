//! What every command derives from the settings: the rule set (shipped rules plus the
//! *Custom* source) and the folders a deep scan may search.

use std::path::PathBuf;

use flushr_core::rules::{RuleSet, custom_cleaner};
use flushr_scan::ProjectRoots;
use flushr_settings::Settings;

/// The message given when an expert-only source is asked for with expert mode off.
pub(crate) const EXPERT_HINT: &str = "flushr settings set cleaning.expert true";

/// The embedded rules plus the *Custom* source built from the custom locations.
pub(crate) fn rules(settings: &Settings) -> RuleSet {
    let (mut rules, _) = flushr_cleanerml::load_embedded();
    if let Some(custom) = custom_cleaner(&settings.cleaning.custom_locations) {
        rules.merge(RuleSet {
            cleaners: vec![custom],
        });
    }
    rules
}

/// The folders a deep scan searches: the user profile in expert mode, nothing otherwise.
pub(crate) fn deep_roots(settings: &Settings) -> Vec<PathBuf> {
    if !settings.cleaning.expert {
        return Vec::new();
    }
    flushr_clean::Session::current()
        .home()
        .into_iter()
        .collect()
}

/// Where projects are searched: the `--project-root` folders when given, else the settings.
pub(crate) fn project_roots(settings: &Settings, given: &[PathBuf]) -> ProjectRoots {
    let configured: Vec<String> = if given.is_empty() {
        settings.cleaning.project_roots.clone()
    } else {
        given
            .iter()
            .map(|path| std::path::absolute(path).unwrap_or_else(|_| path.clone()))
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    };
    flushr_clean::Session::current().project_roots(&configured)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_locations_add_the_custom_source() {
        let mut settings = Settings::default();
        assert!(rules(&settings).cleaner("custom").is_none());
        settings.cleaning.custom_locations = vec![r"C:\Logs".to_owned()];
        assert!(rules(&settings).cleaner("custom").is_some());
    }

    #[test]
    fn deep_roots_need_expert_mode() {
        let mut settings = Settings::default();
        assert_eq!(deep_roots(&settings), Vec::<PathBuf>::new());
        settings.cleaning.expert = true;
        assert_eq!(
            deep_roots(&settings).len(),
            usize::from(flushr_clean::Session::current().home().is_some())
        );
    }
}
