## Why

Docker counts an image as used while any container made from it exists, running or not. On the owner's machine 14 stopped containers, 314 MiB of their own, keep 14 images (13.6 GiB) out of *Unused images*. Pruning stopped containers is the step that unlocks them. Issue #73. Not in BleachBit: said here, in the rule file and in DESIGN.md §7.

## What Changes

- New native command `flushr.docker.stopped_containers`: measured from `GET /v1.44/system/df` (writable layers of `created`, `exited` and `dead` containers) and run with `POST /v1.44/containers/prune`, through the Engine API (ADR 0012).
- New option `docker_engine/stopped_containers`, first in the source, `IRREVERSIBLE` danger and off by default: files written inside a container are lost.
- **Flush engine:** the native-only options of one source now run one after another in plan order instead of in parallel, so the containers go before the image prunes in the same flush, and Docker never gets two prunes at once (it refuses a concurrent prune with 409).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-native`: stopped containers measured and pruned.
- `cleaner-rules`: the Docker cleaner has five options.
- `source-catalog`: `stopped_containers` is `IRREVERSIBLE` danger, off.
- `flush-engine`: native options of one source run in order.

## Impact

- `flushr-core` (`NativeCommand`), `flushr-clean` (`os/docker.rs`, `os/native.rs`, `execute.rs`), rule file and snapshot, catalog. Bindings unchanged.
- The unused-images estimate does not count images held by stopped containers; the measured `SpaceReclaimed` (#69) reports the real gain after the flush.
