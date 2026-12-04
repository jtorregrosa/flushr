//! flushr domain model.
//!
//! This crate holds the types every other crate agrees on: cleaners and their options,
//! the source catalog (categories, risk tags, safe defaults, selection), the cookies to
//! keep list and byte sizes. It performs **no I/O**:
//! no file system, no registry, no network. Keeping it pure makes it fast to test and safe
//! to depend on from the UI layer.
#![forbid(unsafe_code)]

pub mod catalog;
pub mod cookies;
pub mod rules;
pub mod size;

pub use size::{ByteSize, Units};
