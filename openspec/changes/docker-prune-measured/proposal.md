## Why

A Docker prune answers with `SpaceReclaimed`, the bytes the engine actually freed, but flushr drops that answer and reports the scan's estimate. Native operations can already report measured bytes (virtual disks, #55), so the flush report and the receipt can show what Docker really freed. Issue #68, follow-up of #54.

While checking the estimate against Docker Desktop on the owner's machine, its unused-image figure (35.86 GB) did not match flushr's (18.7 GiB). The engine's own code explains it: Docker Engine 29.1.3 subtracts the unused images from the total instead of the used ones (`daemon/disk_usage.go` at tag `docker-v29.1.3`); moby master sums each unused image's size minus its shared size, which is flushr's figure. The estimate stays as it is.

## What Changes

- Running a Docker native command returns the engine's `SpaceReclaimed`; the flush report counts that figure. An answer without it keeps the planned bytes.
- No change to the measurement, the requests or the rules.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-native`: Docker prunes report the bytes the engine reclaimed.

## Impact

- `flushr-clean`: `os/docker.rs` (`prune` returns `Option<u64>`), `os/native.rs`. No new dependency; bindings unchanged.
- Unit tests with a fake engine; no prune on the owner's machine.
