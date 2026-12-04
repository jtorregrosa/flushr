//! Probing Windows facilities that are cleaned through native calls.

use std::fmt::Debug;
use std::io;

use flushr_core::rules::NativeCommand;

/// Tells what a native command would clean. Implemented by the OS layer of `flushr-clean`;
/// a scanner without a probe lists no native items.
pub trait NativeProbe: Send + Sync + Debug {
    /// `Some(bytes)` when there is something to clean (bytes may be zero when the size is not
    /// meaningful), `None` when there is nothing to clean.
    ///
    /// # Errors
    ///
    /// Any failure to query the facility; it is reported as a scan issue.
    fn probe(&self, command: NativeCommand) -> io::Result<Option<u64>>;
}
