//! What a flush did: per option results, skips, failures and progress events.

use flushr_core::rules::{CleanerId, OptionId};
use flushr_core::size::ByteSize;
use flushr_scan::Target;
use serde::Serialize;

/// A source left out because its application is running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Blocked {
    /// The source.
    pub cleaner: CleanerId,
    /// Why, for example `chrome.exe is running`.
    pub reason: String,
}

/// An item flushr will not touch because it is protected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    /// The source.
    pub cleaner: CleanerId,
    /// The option that listed the item.
    pub option: OptionId,
    /// The item.
    pub target: Target,
    /// Why, for example ``protected location `c:\users\me` ``.
    pub reason: String,
}

/// Why an item was left alone. Skips are expected and not errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SkipReason {
    /// The item no longer exists.
    Gone,
    /// The item is now a different kind (file, folder or link) than when scanned.
    Changed,
    /// Another program holds the item open.
    InUse,
    /// The folder still holds content that was not part of the plan.
    NotEmpty,
    /// The file to vacuum is not a SQLite database.
    NotSqlite,
    /// The cookie file is not a Chromium or Firefox cookie database.
    NotCookieDatabase,
    /// The file is not in the format its command expects (JSON, INI,
    /// LibreOffice settings or the browser database), so it was left as is.
    Unrecognized,
    /// A folder on the item's path is a link or junction.
    LinkedPath,
    /// The command is not available in this version.
    Unavailable {
        /// The CleanerML command.
        command: String,
    },
}

/// Why an item could not be removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum FailReason {
    /// The operating system denied access.
    AccessDenied,
    /// The cookies to keep list could not be read, so cookies were not cleaned.
    KeepListUnreadable {
        /// Why the list could not be read.
        message: String,
    },
    /// Any other error.
    Io {
        /// The error text.
        message: String,
    },
}

/// One item and what happened to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemNote<R> {
    /// The item.
    pub target: Target,
    /// The reason.
    pub reason: R,
}

/// The result of one option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionResult {
    /// The source.
    pub cleaner: CleanerId,
    /// The option.
    pub option: OptionId,
    /// Bytes freed (in a dry run, bytes that would be freed).
    pub freed: ByteSize,
    /// Items removed or modified (in a dry run, that would be).
    pub deleted: u64,
    /// Items left alone.
    pub skipped: Vec<ItemNote<SkipReason>>,
    /// Items that could not be removed.
    pub failed: Vec<ItemNote<FailReason>>,
}

impl OptionResult {
    pub(crate) fn new(cleaner: CleanerId, option: OptionId) -> Self {
        Self {
            cleaner,
            option,
            freed: ByteSize::default(),
            deleted: 0,
            skipped: Vec::new(),
            failed: Vec::new(),
        }
    }
}

/// The result of a flush, in plan order. It feeds the receipt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlushReport {
    /// Nothing was changed.
    pub dry_run: bool,
    /// The flush was cancelled; options not finished are missing.
    pub cancelled: bool,
    /// Per option results.
    pub options: Vec<OptionResult>,
    /// Sources left out because their application is running.
    pub blocked: Vec<Blocked>,
    /// Protected items that were not touched.
    pub refused: Vec<Refused>,
}

impl FlushReport {
    /// Total bytes freed.
    #[must_use]
    pub fn freed(&self) -> ByteSize {
        self.options.iter().map(|option| option.freed).sum()
    }

    /// Total items removed or modified.
    #[must_use]
    pub fn deleted(&self) -> u64 {
        self.options.iter().map(|option| option.deleted).sum()
    }

    /// Total items that failed.
    #[must_use]
    pub fn failures(&self) -> usize {
        self.options.iter().map(|option| option.failed.len()).sum()
    }
}

/// Progress while a flush runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "event")]
pub enum FlushEvent {
    /// An option started.
    OptionStarted {
        /// The source.
        cleaner: CleanerId,
        /// The option.
        option: OptionId,
    },
    /// An option finished.
    OptionFinished {
        /// The source.
        cleaner: CleanerId,
        /// The option.
        option: OptionId,
        /// Bytes freed.
        freed: ByteSize,
        /// Items removed.
        deleted: u64,
    },
    /// The flush finished; always the last event.
    Finished {
        /// Whether it was cancelled.
        cancelled: bool,
    },
}
