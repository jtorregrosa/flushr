## Why

`rust_target` deletes a project's whole `target`, so the next build compiles every dependency again. Most of `target` is often the incremental compilation cache: on the owner's machine flushr's `target` held 45 GiB of `debug\incremental` out of 111 GiB, and C: ran out of space while this change was being built. Deleting only the incremental caches frees most of the space and keeps built dependencies, so the next build recompiles only the project's own crates. Issue #79. Not in BleachBit: said here and in the rule file.

## What Changes

- New Projects option `rust_incremental`: `target\debug\incremental` and `target\release\incremental` next to a `Cargo.toml`. `SLOW` (caution), on by default like `rust_target`.
- **Project search:** a folder can now yield more than one artifact when actions name different paths below it (`target` and `target\debug\incremental`). Before, the first matching action took the folder and the inner artifact was never offered.
- **Each byte once:** scan totals and the Clean view receipt count an artifact that lies inside another one (of a selected kind, for the receipt) only once. With both Rust kinds on, `target` wins; with `rust_target` off, the incremental caches count on their own. The deletion plan already deduplicates files across options.
- Projects view labels for the new kind.

Old dependency versions inside `target` (what `cargo-sweep` removes) stay out: telling them apart needs Cargo's fingerprints or timestamps. Target triples (`target\<triple>\debug\incremental`) are not matched, because project paths take no wildcards; here they held only a few MiB.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `scan-engine`: a folder can hold several artifacts; totals count nested artifacts once.
- `cleaner-rules`: the projects cleaner gains `rust_incremental`.
- `clean-view`: the receipt counts a nested chosen artifact once.

## Impact

- `flushr-scan` (`projects.rs`, `ScanReport::total_bytes`/`total_files`, `nested_artifacts`), `flushr-app` (`projects::chosen` takes the selected kinds; labels), rule file, catalog, snapshot. Bindings unchanged.
- Owner's machine: scan only (4.41 GiB of incremental caches after flushr's own 45 GiB were removed to free the full disk).
