//! What was rejected while loading rules, and why.

use std::fmt;

use flushr_core::rules::{CleanerId, OptionId};

/// Every rule that was dropped while loading. Empty for the shipped rules.
#[derive(Debug, Clone, Default)]
pub struct LoadReport {
    /// Rejected rules in file order.
    pub issues: Vec<RuleIssue>,
}

impl LoadReport {
    /// Whether nothing was rejected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }
}

/// One rejected rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleIssue {
    /// File name, e.g. `google_chrome.xml`.
    pub file: String,
    /// 1-based line of the offending element.
    pub line: usize,
    /// The cleaner, when known.
    pub cleaner: Option<CleanerId>,
    /// The option, when the issue is within one.
    pub option: Option<OptionId>,
    /// Why the rule was dropped.
    pub reason: IssueReason,
}

impl fmt::Display for RuleIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)?;
        match (&self.cleaner, &self.option) {
            (Some(c), Some(o)) => write!(f, " [{c}/{o}]")?,
            (Some(c), None) => write!(f, " [{c}]")?,
            _ => {}
        }
        write!(f, ": {}", self.reason)
    }
}

/// Why a rule was dropped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IssueReason {
    /// The file is not well-formed XML.
    #[error("malformed XML: {error}")]
    MalformedXml {
        /// Parser message.
        error: String,
    },
    /// The file declares a document type (and possibly entities).
    #[error("document type declarations are not allowed")]
    DocType,
    /// The file references an entity other than the predefined ones.
    #[error("unexpected entity reference `&{name};`")]
    UnexpectedEntity {
        /// Entity name.
        name: String,
    },
    /// The root element is not `<cleaner>`.
    #[error("root element is `<{element}>`, expected `<cleaner>`")]
    NotACleaner {
        /// The root element's name.
        element: String,
    },
    /// A required attribute is missing.
    #[error("`<{element}>` is missing attribute `{attribute}`")]
    MissingAttribute {
        /// Element name.
        element: String,
        /// Attribute name.
        attribute: String,
    },
    /// An attribute has a value outside its allowed set.
    #[error("`<{element}>` has invalid `{attribute}=\"{value}\"`")]
    InvalidAttribute {
        /// Element name.
        element: String,
        /// Attribute name.
        attribute: String,
        /// The value as written.
        value: String,
    },
    /// A required child element is missing.
    #[error("`<{parent}>` is missing `<{element}>`")]
    MissingElement {
        /// Parent element name.
        parent: String,
        /// Missing element name.
        element: String,
    },
    /// A child element that may appear once appears again.
    #[error("`<{parent}>` has more than one `<{element}>`")]
    DuplicateElement {
        /// Parent element name.
        parent: String,
        /// Repeated element name.
        element: String,
    },
    /// A child element CleanerML does not allow there.
    #[error("`<{parent}>` has unknown child `<{element}>`")]
    UnknownElement {
        /// Parent element name.
        parent: String,
        /// Unknown element name.
        element: String,
    },
    /// A regular expression attribute does not compile.
    #[error("invalid regular expression in `{attribute}`: {error}")]
    InvalidRegex {
        /// `regex`, `nregex`, `wholeregex` or `nwholeregex`.
        attribute: String,
        /// Compiler message.
        error: String,
    },
    /// The action command is not defined by CleanerML.
    #[error("unknown command `{command}`")]
    UnknownCommand {
        /// The command as written.
        command: String,
    },
    /// A path uses a `$$variable$$` the cleaner does not declare.
    #[error("undefined variable `$${name}$$`")]
    UndefinedVariable {
        /// Variable name.
        name: String,
    },
    /// A path template cannot be parsed.
    #[error("invalid path `{path}`: {error}")]
    InvalidPath {
        /// The path as written.
        path: String,
        /// Parser message.
        error: String,
    },
    /// An option has no `<action>` at all.
    #[error("option has no actions")]
    EmptyOption,
    /// An option id appears twice in a cleaner; the first one is kept.
    #[error("duplicate option id; the first one is kept")]
    DuplicateOption,
    /// A cleaner id appears in two files; the one from the first file (by name) is kept.
    #[error("duplicate cleaner id, already loaded from `{first_file}`")]
    DuplicateCleaner {
        /// File the kept cleaner came from.
        first_file: String,
    },
}
