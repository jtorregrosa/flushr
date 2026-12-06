## Why

`hard-link-sizes` (#81) made the scan count a hard-linked file only when all its links go, but the flush still reported each deleted link's full size as freed. Deleting the pnpm store of a machine whose projects link most of it would show over a GiB freed in the receipt and the done state while the disk gains a few MiB. No test caught it because the flush tests have no hard links, and the elevated paths (NTFS index, tools started unelevated) had only been checked by unit tests. Issue #84.

## What Changes

- **Freed bytes follow hard links.** When the flush deletes a file with several links, it counts the file's size only when its last link goes, and once. Items run in parallel, so the flush keeps a tally per file (volume serial and file index): the first link count read and the links deleted since. A dry run counts what the plan's estimate gives a linked file, so it matches the scan.
- **A Windows Sandbox scenario for developer sources** (`scripts/sandbox/dev.ps1`). With UAC on, an unelevated user starts flushr elevated, as release builds run. It seeds pnpm, Bun and conda caches whose files are hard-linked into projects and an environment, and a stand-in `uv.exe` that records how it was started. It checks that the NTFS index is used, the scan and walk sizes, the dry run and flush freed bytes, that projects and environments keep their files, and that uv ran unelevated, windowless, with flushr's arguments, in the user's profile.
- The link-count reader moves from `os/uv.rs` to `os/links.rs`, shared by uv's prune measurement and the flush.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `flush-engine`: freed bytes of hard-linked files; dry run of hard-linked files.

## Impact

- `flushr-clean` (`execute.rs`, `os/links.rs`, `os/uv.rs`), `scripts/sandbox/` (two scripts and the README). No change to the scan, rules or bindings.
- Tests: a flush of 50 link pairs deleted in parallel plus a file a project keeps; the link reader against real hard links; the sandbox scenario.
