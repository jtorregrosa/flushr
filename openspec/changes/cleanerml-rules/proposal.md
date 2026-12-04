# Proposal

## Why

Every other feature (scan, receipt, flush) needs to know *what* can be cleaned. BleachBit's CleanerML files are the most complete, reviewed rule base for that (108 cleaners, 64 that apply to Windows), and they are GPL-3.0 like flushr. Today `flushr-cleanerml` is an empty crate, so nothing downstream can start.

## What Changes

- Vendor the CleanerML files from the flushr fork (`jtorregrosa/flushr-old`, pinned commit) into `crates/flushr-cleanerml/cleaners/`, together with an `UPSTREAM` file recording the source commit and a script to refresh them.
- Embed the files in the binary at build time; nothing is read from disk at runtime, so users can't inject rules by dropping files next to the executable.
- Parse them into a typed, I/O-free rule model in `flushr-core`: cleaner → options → actions, plus variables and "running" detectors. Unexpanded path templates (`$$profile$$`, `%LocalAppData%`) are kept for the scan engine to resolve.
- Keep only what applies to Windows (`os` attribute on cleaner, option, action, var value and running).
- Reject unsafe or malformed input: DTDs and entities, unknown elements in strict positions, missing labels or descriptions, invalid regexes. A bad cleaner or option is dropped and reported; it never stops startup.
- Model every action command BleachBit's Windows cleaners use. Commands flushr won't run in the first release (`process`, `process.terminate`, `ini`, `json`, `office_registrymodifications`, `win.shell.change.notify`) are kept as `Unsupported` so the option can say so, never silently dropped.
- Add a `flushr rules` CLI subcommand that lists the loaded cleaners and options and reports any rejected ones, for debugging rule updates.

## Capabilities

### New Capabilities
- `cleaner-rules`: loading, validating and filtering the embedded CleanerML rule base into the rule model that the scan and flush engines consume.

### Modified Capabilities
<!-- none -->

## Impact

- Code: `crates/flushr-cleanerml` (parser, embedded corpus), `crates/flushr-core` (new `rules` module), `crates/flushr-cli` (`rules` subcommand).
- Dependencies: `quick-xml` (already in the workspace catalog), `regex` (new; validates action regexes up front), `include_dir` or a `build.rs` generated table (decided in design).
- Licensing: the vendored XML keeps its GPL-3.0-or-later headers; the README credits BleachBit.
- Binary size: about 330 KB of XML across 108 files (Windows-only filtering at build time can shrink it). Acceptable; the design records how to measure it.
- winapp2.ini rules are **not** part of this change (`winapp2-rules`), but the rule model is designed so they map onto it.
