//! Problems found while loading winapp2.ini.

use std::fmt;

/// A problem with one line or entry of the file. The entry it belongs to is not loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// 1-based line number (0 for problems with the whole file).
    pub line: usize,
    /// Entry name as written between the brackets, when the problem belongs to one.
    pub entry: Option<String>,
    /// What is wrong.
    pub reason: IssueReason,
}

impl Issue {
    pub(crate) fn new(line: usize, entry: Option<String>, reason: IssueReason) -> Self {
        Self {
            line,
            entry,
            reason,
        }
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.line)?;
        if let Some(entry) = &self.entry {
            write!(f, " [{entry}]")?;
        }
        write!(f, ": {}", self.reason)
    }
}

/// Why a line or entry was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IssueReason {
    /// The file is larger than [`crate::MAX_FILE_BYTES`].
    #[error("the file is too large ({bytes} bytes)")]
    TooLarge {
        /// Size of the file.
        bytes: usize,
    },
    /// A line that is neither a comment, an entry header nor `key=value` inside an entry.
    #[error("malformed line")]
    MalformedLine,
    /// A second entry with a name already used; the first one is kept.
    #[error("duplicate entry")]
    DuplicateEntry,
    /// A key winapp2 does not define.
    #[error("unknown key `{key}`")]
    UnknownKey {
        /// The key as written.
        key: String,
    },
    /// A `FileKey` flag other than `RECURSE` and `REMOVESELF`.
    #[error("unknown flag `{flag}`")]
    UnknownFlag {
        /// The flag as written.
        flag: String,
    },
    /// A `FileKey` or `ExcludeKey` without a required part.
    #[error("`{key}` is missing a part")]
    MissingPart {
        /// The key as written.
        key: String,
    },
    /// A path that is relative, climbs with `..`, uses `$$` or cannot be parsed.
    #[error("invalid path `{path}`")]
    InvalidPath {
        /// The path as written.
        path: String,
    },
    /// A registry key outside the known hives.
    #[error("invalid registry key `{key}`")]
    InvalidRegistryKey {
        /// The key as written.
        key: String,
    },
    /// An `ExcludeKey` type other than `FILE`, `PATH` and `REG`.
    #[error("unknown exclusion type `{kind}`")]
    UnknownExcludeType {
        /// The type as written.
        kind: String,
    },
    /// A `SpecialDetect` code flushr does not know.
    #[error("unknown special detection `{code}`")]
    UnknownSpecialDetect {
        /// The code as written.
        code: String,
    },
    /// A `DetectOS` value that is not `min|max` with versions like `6.1`.
    #[error("invalid DetectOS `{value}`")]
    InvalidDetectOs {
        /// The value as written.
        value: String,
    },
    /// An entry with neither `LangSecRef` nor `Section`.
    #[error("no LangSecRef or Section")]
    MissingGroup,
    /// An entry that has nothing to clean.
    #[error("no actions")]
    EmptyEntry,
}
