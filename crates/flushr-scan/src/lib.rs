//! Scan engine.
//!
//! Resolves cleaner actions to concrete files in parallel and measures them, streaming
//! progress so the UI can show live totals. A scan never deletes or modifies anything: it is
//! the read-only half of a `DeletionPlan`. Scans are cancellable at any point.
//!
//! Implementation lands with the `scan-engine` OpenSpec change.
#![forbid(unsafe_code)]
