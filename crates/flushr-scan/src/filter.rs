//! Action filters: name and path patterns, entry type.

use std::path::Path;

use flushr_core::rules::{EntryKind, Filter};

use crate::model::ItemKind;

/// Whether an entry passes the action's filter. Patterns are case-insensitive (compiled so
/// by the rule loader); links pass neither type filter.
pub(crate) fn keep(filter: &Filter, path: &Path, kind: ItemKind) -> bool {
    if let Some(wanted) = filter.kind {
        let matches = match wanted {
            EntryKind::File => kind == ItemKind::File,
            EntryKind::Dir => kind == ItemKind::Dir,
        };
        if !matches {
            return false;
        }
    }
    let needs_name = filter.regex.is_some() || filter.nregex.is_some();
    let needs_whole = filter.wholeregex.is_some() || filter.nwholeregex.is_some();
    if needs_name {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        if filter.regex.as_ref().is_some_and(|p| !p.is_match(&name))
            || filter.nregex.as_ref().is_some_and(|p| p.is_match(&name))
        {
            return false;
        }
    }
    if needs_whole {
        let whole = path.to_string_lossy();
        if filter
            .wholeregex
            .as_ref()
            .is_some_and(|p| !p.is_match(&whole))
            || filter
                .nwholeregex
                .as_ref()
                .is_some_and(|p| p.is_match(&whole))
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use flushr_core::rules::{EntryKind, Filter, Pattern};

    use super::keep;
    use crate::model::ItemKind;

    fn pattern(source: &str) -> Option<Pattern> {
        Pattern::new(source).ok()
    }

    #[test]
    fn name_patterns() {
        let filter = Filter {
            regex: pattern(r"\.tmp$"),
            ..Filter::default()
        };
        assert!(keep(&filter, Path::new(r"C:\x\a.TMP"), ItemKind::File));
        assert!(!keep(&filter, Path::new(r"C:\x.tmp\b.dat"), ItemKind::File));
        let filter = Filter {
            nregex: pattern("^keep"),
            ..Filter::default()
        };
        assert!(!keep(&filter, Path::new(r"C:\x\Keep.me"), ItemKind::File));
        assert!(keep(&filter, Path::new(r"C:\x\other"), ItemKind::File));
    }

    #[test]
    fn whole_path_patterns() {
        let filter = Filter {
            wholeregex: pattern(r"\\cache\\"),
            ..Filter::default()
        };
        assert!(keep(&filter, Path::new(r"C:\Cache\a"), ItemKind::File));
        assert!(!keep(&filter, Path::new(r"C:\data\a"), ItemKind::File));
        let filter = Filter {
            nwholeregex: pattern(r"\\keep\\"),
            ..Filter::default()
        };
        assert!(!keep(&filter, Path::new(r"C:\Keep\a"), ItemKind::File));
    }

    #[test]
    fn type_filter() {
        let files = Filter {
            kind: Some(EntryKind::File),
            ..Filter::default()
        };
        let dirs = Filter {
            kind: Some(EntryKind::Dir),
            ..Filter::default()
        };
        assert!(keep(&files, Path::new(r"C:\a"), ItemKind::File));
        assert!(!keep(&files, Path::new(r"C:\a"), ItemKind::Dir));
        assert!(keep(&dirs, Path::new(r"C:\a"), ItemKind::Dir));
        assert!(!keep(&dirs, Path::new(r"C:\a"), ItemKind::Link));
    }
}
