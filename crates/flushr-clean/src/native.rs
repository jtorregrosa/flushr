//! Native operations: Windows facilities cleaned through a system call.

use std::fmt::Debug;
use std::io;

use flushr_core::rules::NativeCommand;

use crate::report::{ItemNote, SkipReason};

/// What a native command did, or in a preview would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeRun {
    /// Whether it did anything. `false` when it left every part alone: the item is then not
    /// counted as removed or modified.
    pub acted: bool,
    /// The bytes it freed when it measured them (a compacted disk); `None` keeps the scan's
    /// estimate.
    pub freed: Option<u64>,
    /// Parts it left alone, such as a virtual disk in use, each with why.
    pub skipped: Vec<ItemNote<SkipReason>>,
}

impl NativeRun {
    /// It acted, skipped nothing, and freed `freed` when measured.
    #[must_use]
    pub fn done(freed: Option<u64>) -> Self {
        Self {
            acted: true,
            freed,
            skipped: Vec::new(),
        }
    }
}

/// Carries out native commands for the flusher.
///
/// The application passes [`crate::os::native::SystemNative`]; tests pass
/// fakes so they never empty the real Recycle Bin or clipboard.
pub trait NativeOps: Send + Sync + Debug {
    /// Runs `command`. It must not show any user interface or play a sound.
    ///
    /// # Errors
    ///
    /// Returns the system error when the operation fails.
    fn run(&self, command: NativeCommand) -> io::Result<NativeRun>;

    /// What running `command` would do, for a dry run. It must not change anything. The
    /// default foresees no skipped parts and no measurement.
    fn preview(&self, command: NativeCommand) -> NativeRun {
        let _ = command;
        NativeRun::done(None)
    }
}
