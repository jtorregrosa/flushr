//! Deletion engine.
//!
//! Turns a scan report and a selection into a reviewable [`DeletionPlan`],
//! then executes that plan and nothing else. Safety rules:
//!
//! - only items found by the scan are ever touched;
//! - protected locations ([`ProtectedPaths`]) are refused, at planning and again
//!   right before acting;
//! - every item is re-validated before acting; links and junctions are removed
//!   as themselves and never followed, and nothing is removed through one;
//! - folders are removed only when empty;
//! - sources whose application is running are skipped, never killed;
//! - cookie databases keep the cookies of the keep list
//!   ([`Flusher::with_keep_list`]); an unreadable list leaves them untouched;
//! - native items (Recycle Bin, DNS cache, clipboard) run only through the
//!   [`NativeOps`] the caller supplies ([`Flusher::with_native`]);
//! - a dry run walks the very same plan and changes nothing;
//! - every outcome is recorded in the [`FlushReport`] for the receipt.
//!
//! This is the only crate allowed to use `unsafe`, and only inside its
//! Windows OS layer ([`os`]).
//!
//! ```
//! use std::collections::BTreeMap;
//! use flushr_clean::{DeletionPlan, Flusher, MemoryRegistryEditor, Mode, ProtectedPaths};
//! use flushr_scan::{CancelToken, ScanReport, Selection};
//!
//! let report = ScanReport::default();
//! let protected = ProtectedPaths::new();
//! let plan = DeletionPlan::build(&report, &Selection::All, &protected, &BTreeMap::new());
//! let registry = MemoryRegistryEditor::default();
//! let flusher = Flusher::new(&protected, &registry);
//! let result = flusher.execute(&plan, &BTreeMap::new(), Mode::DryRun, None, &CancelToken::new());
//! assert!(result.dry_run);
//! assert_eq!(result.deleted(), 0);
//! ```

mod app_data;
mod cookie;
mod execute;
mod native;
pub mod os;
mod plan;
mod protect;
mod registry;
mod report;
mod running;
mod session;
mod sqlite;

pub use cookie::{CookieHosts, cookie_hosts};
pub use execute::{Flusher, Mode};
pub use native::{NativeOps, NativeRun};
pub use plan::{DeletionPlan, PlannedOption};
pub use protect::{Depth, Protected, ProtectedPaths, UserFolders, check_registry_key};
#[cfg(windows)]
pub use registry::WinRegistryEditor;
pub use registry::{
    MemoryRegistryEditor, RegistryEditor, system_registry_editor, system_registry_editor_for,
};
pub use report::{
    Blocked, FailReason, FlushEvent, FlushReport, ItemNote, OptionResult, Refused, SkipReason,
};
pub use running::{ProcessList, RunningApps};
pub use session::Session;
