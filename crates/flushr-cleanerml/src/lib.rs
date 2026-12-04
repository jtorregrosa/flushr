//! CleanerML parser.
//!
//! flushr embeds BleachBit's CleanerML definitions (`cleaners/*.xml`, GPL-3.0) and parses them
//! at startup into `flushr-core` types. Parsing is strict about structure and lenient about
//! unknown attributes so that upstream additions do not break startup; every rejected rule is
//! reported with its file and line.
//!
//! Implementation lands with the `cleanerml-rules` OpenSpec change.
#![forbid(unsafe_code)]
