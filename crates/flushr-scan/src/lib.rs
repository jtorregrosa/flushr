//! Scan engine.
//!
//! Resolves cleaner actions to concrete files, folders and registry entries and measures them,
//! in parallel across options, streaming progress so the UI can show live totals. A scan never
//! deletes or modifies anything: its item lists are the read-only input of the deletion plan
//! built by the flush engine. Scans are cancellable at any point.
//!
//! From the command line: `flushr scan [--cleaner <id>]... [--json] [--timings]`.
//!
//! ```
//! use flushr_scan::{CancelToken, Environment, MemoryRegistry, ScanRequest, Scanner};
//!
//! let (rules, report) = flushr_cleanerml::load([(
//!     "demo.xml",
//!     r#"<cleaner id="demo"><label>Demo</label>
//!          <option id="logs"><label>Logs</label><description>Old logs</description>
//!            <action command="delete" search="file" path="%Temp%\does-not-exist.log"/>
//!          </option></cleaner>"#,
//! )]);
//! assert!(report.is_empty());
//!
//! let env = Environment::from_pairs([("TEMP", r"C:\Temp")]);
//! let scanner = Scanner::new(&rules, env, Box::new(MemoryRegistry::default()));
//! let scan = scanner.scan(&ScanRequest::default(), None, &CancelToken::new());
//! assert_eq!(scan.options.len(), 1);
//! assert_eq!(scan.total_files(), 0);
//! ```
#![forbid(unsafe_code)]

mod env;
mod expand;
mod filter;
mod index;
mod model;
mod native;
mod profile;
mod projects;
mod registry;
mod scanner;
mod search;

pub use env::Environment;
pub use index::{NtfsVolume, NtfsVolumes, RecordReader};
pub use model::{
    Artifact, CancelToken, Edit, Holder, Item, ItemKind, Operation, OptionRef, OptionScan,
    OptionStatus, ProjectRoots, ScanEvent, ScanIssue, ScanReport, ScanRequest, Selection,
    SharedLinks, Target,
};
pub use native::NativeProbe;
pub use profile::UserProfile;
#[cfg(windows)]
pub use registry::WinRegistry;
pub use registry::{
    Hive, MemoryRegistry, RegKeyPath, Registry, UnsupportedHive, system_registry,
    system_registry_for,
};
pub use scanner::Scanner;
