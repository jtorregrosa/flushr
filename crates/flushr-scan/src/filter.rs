//! Action filters: name and path patterns, entry type.

use std::path::Path;

use flushr_core::rules::{EntryKind, Filter, Pattern};

use crate::model::ItemKind;
use crate::search::GLOB_OPTIONS;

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

/// An action exclusion with its path expanded and compiled.
#[derive(Debug)]
pub(crate) struct Excluded<'a> {
    /// Case-insensitive glob pattern of the excluded path.
    pub(crate) path: glob::Pattern,
    /// File-name patterns; empty means the whole path.
    pub(crate) names: &'a [Pattern],
}

/// Whether an exclusion removes the entry at `path`.
///
/// Without name patterns, the entry is removed when its path or any parent folder matches.
/// With name patterns, it is removed when it is a file whose name matches one of them and one
/// of its parent folders matches.
pub(crate) fn excluded(exclusions: &[Excluded<'_>], path: &Path, kind: ItemKind) -> bool {
    if exclusions.is_empty() {
        return false;
    }
    let whole = path.to_string_lossy();
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    // Prefixes at `\` boundaries: every parent folder, then the path itself.
    let mut parents: Vec<&str> = whole
        .match_indices('\\')
        .map(|(at, _)| &whole[..at])
        .filter(|prefix| !prefix.is_empty() && !prefix.ends_with(':'))
        .collect();
    // A drive root keeps its separator (`C:\`).
    if let Some(at) = whole.find(":\\") {
        parents.insert(0, &whole[..at + 2]);
    }
    exclusions.iter().any(|exclusion| {
        let parent_matches = parents
            .iter()
            .any(|parent| exclusion.path.matches_with(parent, GLOB_OPTIONS));
        if exclusion.names.is_empty() {
            parent_matches || exclusion.path.matches_with(&whole, GLOB_OPTIONS)
        } else {
            kind == ItemKind::File
                && parent_matches
                && exclusion.names.iter().any(|p| p.is_match(&name))
        }
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use flushr_core::rules::{EntryKind, Filter, Pattern};

    use super::{Excluded, excluded, keep};
    use crate::model::ItemKind;

    #[test]
    fn exclusions_cover_folders_and_name_patterns() {
        let folder = [Excluded {
            path: glob::Pattern::new(r"C:\App\Keep").unwrap(),
            names: &[],
        }];
        assert!(excluded(&folder, Path::new(r"C:\app\keep"), ItemKind::Dir));
        assert!(excluded(
            &folder,
            Path::new(r"C:\App\Keep\a\b.tmp"),
            ItemKind::File
        ));
        assert!(!excluded(
            &folder,
            Path::new(r"C:\App\Keeper\b.tmp"),
            ItemKind::File
        ));
        assert!(!excluded(
            &folder,
            Path::new(r"C:\App\b.tmp"),
            ItemKind::File
        ));

        let names = [Pattern::new(r"^(?:.*\.db)$").unwrap()];
        let pattern = [Excluded {
            path: glob::Pattern::new(r"C:\App\*").unwrap(),
            names: &names,
        }];
        assert!(excluded(
            &pattern,
            Path::new(r"C:\App\Sub\x.DB"),
            ItemKind::File
        ));
        assert!(!excluded(
            &pattern,
            Path::new(r"C:\App\Sub\x.tmp"),
            ItemKind::File
        ));
        assert!(!excluded(&pattern, Path::new(r"C:\App\Sub"), ItemKind::Dir));
        assert!(!excluded(
            &pattern,
            Path::new(r"C:\App\x.db"),
            ItemKind::File
        ));
        assert!(!excluded(&[], Path::new(r"C:\App\x.db"), ItemKind::File));
    }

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
