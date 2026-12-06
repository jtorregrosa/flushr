//! Native operations: Windows facilities cleaned through a system call.

use std::fmt::Debug;
use std::io;

use flushr_core::rules::NativeCommand;

/// Carries out native commands for the flusher.
///
/// The application passes [`crate::os::native::SystemNative`]; tests pass
/// fakes so they never empty the real Recycle Bin or clipboard.
pub trait NativeOps: Send + Sync + Debug {
    /// Runs `command`. It must not show any user interface or play a sound. Returns the bytes
    /// it freed when it measured them (a compacted disk); `None` keeps the scan's estimate.
    ///
    /// # Errors
    ///
    /// Returns the system error when the operation fails.
    fn run(&self, command: NativeCommand) -> io::Result<Option<u64>>;
}
