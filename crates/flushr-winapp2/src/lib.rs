//! winapp2.ini parser.
//!
//! winapp2.ini is the community cleaner database used by CCleaner and BleachBit on Windows.
//! It is opt-in (Settings → *Community cleaners*) and its entries map onto the same
//! `flushr-core` cleaner model as CleanerML, flagged as community-sourced.
//!
//! Implementation lands with the `winapp2-rules` OpenSpec change.
#![forbid(unsafe_code)]
