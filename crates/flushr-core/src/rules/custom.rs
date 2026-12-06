//! The *Custom* source: folders and files the user listed in the settings.

use super::{
    Action, ActionKind, Cleaner, CleanerId, CleanerOption, EntryKind, Filter, OptionId,
    PathTemplate, Search, Var, VarValue,
};

/// Id of the cleaner built from the user's custom locations.
pub const CUSTOM: &str = "custom";

/// Id of the single option of the custom cleaner.
pub const CUSTOM_OPTION: &str = "locations";

const VAR: &str = "location";

/// Builds the *Custom* cleaner from the locations in the settings.
///
/// Each location is used as written: a listed file is removed, and the contents of a listed
/// folder are removed while the folder itself stays. Locations containing `%` or `$$` are
/// ignored, so no variable or environment expansion ever widens what the user typed. Returns
/// `None` when no location is usable.
#[must_use]
pub fn custom_cleaner(locations: &[String]) -> Option<Cleaner> {
    let values: Vec<VarValue> = locations
        .iter()
        .filter(|location| !location.contains('%') && !location.contains("$$"))
        .filter_map(|location| PathTemplate::parse(location).ok())
        .map(VarValue::Literal)
        .collect();
    if values.is_empty() {
        return None;
    }
    let path = PathTemplate::parse(&format!("$${VAR}$$")).ok()?;
    let files = Action {
        kind: ActionKind::Delete,
        search: Some(Search::File),
        path: Some(path.clone()),
        filter: Filter {
            kind: Some(EntryKind::File),
            ..Filter::default()
        },
        project: None,
    };
    let contents = Action {
        kind: ActionKind::Delete,
        search: Some(Search::WalkAll),
        path: Some(path),
        filter: Filter::default(),
        project: None,
    };
    Some(Cleaner {
        id: CleanerId::new(CUSTOM),
        label: "Custom".to_owned(),
        description: Some("Files and folders you listed in the settings".to_owned()),
        running: Vec::new(),
        vars: vec![Var {
            name: VAR.to_owned(),
            values,
        }],
        options: vec![CleanerOption {
            id: OptionId::new(CUSTOM_OPTION),
            label: "Custom locations".to_owned(),
            description: "Delete the listed files and the contents of the listed folders"
                .to_owned(),
            warning: None,
            detect: Vec::new(),
            actions: vec![files, contents],
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::{CUSTOM, custom_cleaner};
    use crate::rules::{EntryKind, Search, VarValue};

    #[test]
    fn locations_become_one_option_with_two_actions() {
        let cleaner = custom_cleaner(&[r"C:\Logs".to_owned(), r"D:\old.txt".to_owned()]);
        let Some(cleaner) = cleaner else {
            panic!("expected a cleaner");
        };
        assert_eq!(cleaner.id.as_str(), CUSTOM);
        assert_eq!(cleaner.vars.len(), 1);
        let values: Vec<String> = cleaner.vars[0]
            .values
            .iter()
            .map(|value| match value {
                VarValue::Literal(path) => path.raw().to_owned(),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(values, [r"C:\Logs", r"D:\old.txt"]);
        let actions = &cleaner.options[0].actions;
        assert_eq!(actions[0].search, Some(Search::File));
        assert_eq!(actions[0].filter.kind, Some(EntryKind::File));
        assert_eq!(actions[1].search, Some(Search::WalkAll));
        assert_eq!(
            actions[1].path.as_ref().map(|p| p.raw().to_owned()),
            Some("$$location$$".to_owned())
        );
    }

    #[test]
    fn expanding_locations_are_ignored() {
        assert!(custom_cleaner(&[]).is_none());
        assert!(custom_cleaner(&[r"%Temp%\x".to_owned(), "$$base$$".to_owned()]).is_none());
        let cleaner = custom_cleaner(&[r"%Temp%".to_owned(), r"C:\Logs".to_owned()]);
        assert_eq!(cleaner.map(|c| c.vars[0].values.len()), Some(1));
    }
}
