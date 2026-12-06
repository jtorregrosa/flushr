## Why

The *Virtual disks* source (#55) is skipped as a whole while any of its running detectors matches (`vmmemWSL`, `vmmem`, `Docker Desktop.exe`, `com.docker.backend.exe`). On a developer machine one distribution or Docker Desktop is almost always up, so nothing is ever compacted, not even the disks of the distributions that are stopped. ADR 0012 lets flushr run `wsl.exe --list --running` to learn which distributions run, but it prefers an API when one answers the question, and one does: Windows refuses to open a disk the WSL virtual machine holds.

## What Changes

- The `virtual_disks` cleaner loses its four running detectors. Each disk is checked on its own instead: a disk another process holds open (an attached disk) is **left alone and reported as skipped, in use**, and the other disks are compacted. The check is a read-only open of the file through the file system API; no program runs, so the shared program runner of ADR 0012 is not built by this change.
- Docker Desktop's disks are still left alone while Docker Desktop runs (`Docker Desktop.exe` or `com.docker.backend.exe`), even when the file is not held, because Docker may attach it at any moment. Docker's own WSL distributions (`docker-desktop`, `docker-desktop-data`) count as Docker's disks, never as WSL disks.
- **Native operations may report parts they left alone.** A native command returns what it freed, the parts it skipped (each with its path and reason), and whether it did anything at all. A command that skipped every part is not counted as done.
- **Dry run asks native operations for a read-only preview**, so `flushr flush --dry-run --option virtual_disks/wsl_disks` already lists the disks in use. Previews never change anything.
- flushr still never shuts down WSL or Docker, never runs `wsl.exe`, and never starts their virtual machine.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-native`: native operations can report skipped parts and offer a read-only preview for dry runs; virtual disks are checked one by one, attached disks and Docker's disks while Docker Desktop runs are skipped as in use.
- `cleaner-rules`: the `virtual_disks` cleaner ships without running detectors.

## Impact

- Crates: `flushr-clean` (`NativeOps` gains a `NativeRun` result and a `preview`, executor, `os/vhdx.rs`, `os/native.rs`), `flushr-cleanerml` (rule file, snapshot if any). No new dependency, no new `unsafe`, bindings unchanged (the flush report shape does not change).
- `docs/design/DESIGN.md` §7 text for the source.
- Tests use throwaway VHDX files in temp folders, held open by the test to stand in for the WSL virtual machine. The owner's real disks are only scanned and dry-run.
