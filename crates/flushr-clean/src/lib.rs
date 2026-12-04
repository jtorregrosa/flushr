//! Deletion engine.
//!
//! Executes a reviewed `DeletionPlan` and nothing else. Safety rules:
//!
//! - never follow symlinks or junctions;
//! - refuse anything under the protected system path denylist;
//! - a dry run walks the very same plan and reports what it would delete;
//! - every deletion is recorded for the receipt.
//!
//! This is the only crate allowed to use `unsafe`, and only inside its Windows OS layer.
//!
//! Implementation lands with the `flush-engine` OpenSpec change.
