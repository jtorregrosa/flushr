## Why

ADR 0012 lets flushr run another tool's program when that is the tool's documented way to clean up, but release builds run elevated and per-user tools live in folders the user can write, so the ADR held them back until flushr could run them unelevated. Tools that hard-link their caches into projects (uv, pnpm, conda) are exactly the ones whose own prune is safer than deleting the folder (#61): it removes only what nothing uses. On the owner's machine uv's cache is 4.1 GB. Issue #77, part of #61. Not in BleachBit: said here and in the rule file.

## What Changes

- **Process runner** in the Windows OS layer (`os/program.rs`): absolute path, argument array, no shell, no window, no input, timeout (the process is ended on expiry), exit code as the answer. Elevated, it runs the program with the desktop shell's token and the user's environment (`CreateProcessWithTokenW`); unelevated, directly with `CREATE_NO_WINDOW`.
- **uv**: new native command `flushr.uv.cache_prune` runs `uv cache prune` with uv from `.local\bin` or `.cargo\bin`. The scan lists a 0-byte item; the flush reports the measured drop in bytes of cache files with no other hard link.
- New flushr-authored `uv` source (Developer tools), skipped while `uv.exe` runs, off by default.

pnpm is **not** covered: on the owner's machine it runs through corepack, a JavaScript shim that needs a shell, or a pnpm version picked from corepack's cache (11 and 12 here, with different store layouts). conda is not installed here, so it is left for a change that can be checked.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-native`: other tools' programs run as the signed-in user; uv prunes its own cache.
- `cleaner-rules`: the uv cleaner ships.

## Impact

- `flushr-core` (`NativeCommand::UvCachePrune`), `flushr-clean` (`os/program.rs` and `os/uv.rs`, both with `unsafe` in the OS layer; `windows-sys` gains `Win32_System_Environment`), rule file, catalog, counts and snapshot. Bindings unchanged.
- Tests: fake runners; `where.exe` run windowless; the real uv against a throwaway cache. The elevated launch has a test that only runs from an elevated prompt (`--ignored`); the owner's machine was only scanned and dry-run.
