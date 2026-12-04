//! User settings.
//!
//! Settings are stored as TOML in the per-user config directory. Unknown keys are kept on
//! save, invalid values fall back to defaults and are reported, and writes are atomic.
//!
//! Implementation lands with the `settings` OpenSpec change.
#![forbid(unsafe_code)]
