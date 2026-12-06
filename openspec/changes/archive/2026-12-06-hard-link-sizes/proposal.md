## Why

pnpm and Bun hard-link their package caches into every project's `node_modules` (#61). Deleting a cache file that a project also links frees nothing, so counting logical sizes would promise space a flush cannot give back. The scan has no notion of hard links today, which is why the pnpm store was kept out of the developer tool caches (spike, §5). On the owner's machine the pnpm store and cache hold 1.3 + 0.9 GiB. Not in BleachBit: said here and in each rule file.

## What Changes

- **Hard-link-aware sizes.** The NTFS index counts each file record's long names (its hard links). A file found through the index carries its volume, record number and link count. Within one option, a file with several links counts its bytes once, and only when all its links are among the option's items; otherwise it counts 0 bytes. Without the index (unelevated dev builds, other file systems) sizes stay as they are.
- **pnpm**: new flushr-authored `pnpm` source (Developer tools) whose `store` option empties `%LocalAppData%\pnpm\store`. It is skipped while `pnpm.exe` runs.
- **Bun**: new flushr-authored `bun` source whose `cache` option empties `%UserProfile%\.bun\install\cache`. It is skipped while `bun.exe` runs.

uv is already covered by `uv cache prune` (`tool-cache-prune`), which measures its own gain. conda is not installed on the owner's machine, so it waits for a change that can be checked.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `scan-engine`: measurement counts hard-linked files once, and only when all their links go.
- `cleaner-rules`: the pnpm and Bun cleaners ship.

## Impact

- `flushr-scan` (`index.rs`, `search.rs`, `scanner.rs`), two rule files, catalog rows, rule counts and the shipped-rules snapshot. Bindings unchanged.
- Tests: a fake volume with two links to one record; the collector with complete and partial link sets; scans of both rules against temporary trees.
