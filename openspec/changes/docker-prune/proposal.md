## Why

Docker is the largest single item on the owner's machine (a 113 GiB engine disk, spike `docs/spikes/developer-cleaners.md` §1), and nothing in flushr can reach inside it: Docker objects live in the engine, not in files CleanerML can match. Cleaning them means asking another tool to act, which is a new trust boundary for an always-elevated app and needs a decision first. Issue #54. Not in BleachBit: said explicitly here, in DESIGN.md §7 and in the rule file.

## What Changes

- **ADR 0011**: flushr reaches other tools through their documented APIs and never runs their programs (no child process, no shell, no `PATH` lookup), with fixed requests, typed answers and timeouts; it never starts or stops another tool.
- Four new native commands, `flushr.docker.build_cache`, `flushr.docker.dangling_images`, `flushr.docker.unused_images` and `flushr.docker.anonymous_volumes`, measured with `GET /v1.44/system/df` and pruned with the engine's prune endpoints over `\\.\pipe\docker_engine`.
- New flushr-authored **Docker engine** source (`docker_engine`, Developer tools): build cache (`SLOW`, on by default: only rebuilds), dangling images (on), unused images (`LOSES DOWNLOADS`, off), anonymous volumes (`IRREVERSIBLE` danger, off). Named volumes and stopped containers are never touched.
- When Docker Desktop is installed but not running, the scan reports it and the Clean view shows a *SKIPPED* notice ("Docker engine is left alone: Docker Desktop is not running."). Without Docker Desktop the source finds nothing and stays hidden.
- CLAUDE.md product decisions, DESIGN.md §7 and the `system-native` purpose updated.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-native`: Docker objects measured and pruned through the Docker Engine API.
- `cleaner-rules`: the `docker_engine` cleaner ships.
- `source-catalog`: Docker engine options are tagged by their cost.
- `clean-view`: a source whose native commands all fail is skipped with a notice.

## Impact

- Crates: `flushr-core` (`NativeCommand`), `flushr-clean` (`os/docker.rs`, `SystemNative`), `flushr-cleanerml` (`rules/docker_engine.xml`, snapshot), `flushr-core` catalog data, `flushr-app` (notice). No new dependency; bindings unchanged.
- Pruning frees space inside the engine's virtual disk only; the `.vhdx` file shrinks with `vhdx-compact` (#55).
