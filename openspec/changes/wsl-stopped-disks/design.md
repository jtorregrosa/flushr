## Context

`vhdx-compact` (#55) compacts WSL 2 and Docker Desktop disks through the Virtual Disk API and relies on source-level CleanerML running detectors to stay away from attached disks. Those detectors are all-or-nothing per source, so while one distribution runs, the stopped ones are never compacted. ADR 0012 allows running another tool's program when no API answers, under fixed guardrails, and asks each change that runs one to say in design.md why no API serves.

On the owner's machine (Ubuntu, `docker-desktop` and Docker Desktop all running), opening each disk file read-only with read sharing (`FILE_SHARE_READ`) fails with `ERROR_SHARING_VIOLATION` (`0x80070020`) for every attached disk: `Docker\wsl\main\ext4.vhdx`, `Docker\wsl\disk\docker_data.vhdx` and Ubuntu's `ext4.vhdx`. `wsl.exe --list --running` listed the same two distributions. The `docker-desktop` distribution's disk lives under `%LocalAppData%\Docker\wsl\main`, so it was counted as a WSL disk until now.

## Goals / Non-Goals

**Goals:**
- Compact the disks that nothing holds while others are attached, and say which were left alone.
- Keep Docker Desktop's disks untouched while Docker Desktop runs.
- Let a dry run show which disks would be skipped.

**Non-Goals:**
- Stopping, terminating or starting a distribution or Docker (`wsl --shutdown`, `wsl --terminate`, a bare `wsl.exe`).
- Naming the running distribution in the notice (the skip names the disk path).
- The program runner of ADR 0012: no program runs here.
- A per-disk row in the scan: the source still lists one 0-byte item per option.

## Decisions

1. **An API answers, so no program runs.** The question is not "which distribution runs" but "is this disk attached", and the file system answers it directly: the WSL VM worker opens every attached disk for writing, so a read-only open that only shares reading fails with a sharing violation. This is the documented share-mode contract of `CreateFile`, read through `std::fs::OpenOptions` with `share_mode` (no `unsafe`, no handle kept, no byte read). It is also more exact than `wsl --list --running`: it covers disks attached by `wsl --mount`, a VM still holding a stopped distribution's disk, backup tools, and Hyper-V. `wsl.exe --list --running` would add a process start per scan, a UTF-16 text output with a localized header, and still need the open check for the race. Rejected for those reasons; the ADR's runner is left to the first change that needs a program.
2. **Checked twice, failure is a skip.** The scan probe still lists the option when any disk exists. When the command runs, each disk is checked right before it is compacted, and a sharing or lock violation from `OpenVirtualDisk` (the VM attached it after the check) also counts as in use. Both are skips (`InUse`), not failures: nothing was wrong, the disk was busy. While a disk is being compacted, flushr holds it, so a distribution started meanwhile fails to attach it until compaction ends; this already held before and is covered by the `SLOW` warning.
3. **Docker stays guarded by its processes.** Docker Desktop may attach its disks at any moment while it runs (Resource Saver stops the VM but not Docker Desktop), so `flushr.vhdx.docker` skips every Docker disk as in use while `Docker Desktop.exe` or `com.docker.backend.exe` runs, checked through the process list flushr already reads for running detectors. Docker disks are the two fixed data-disk paths plus the disk of any `Lxss` entry named `docker-desktop` or `docker-desktop-data`; `flushr.vhdx.wsl` excludes all of them.
4. **Source-level running detectors removed.** They would still block WSL disks whenever Docker runs. Option-level `<running>` would be a CleanerML extension that BleachBit lacks and would ripple into the scan model and the UI for one source; the native check keeps it local.
5. **`NativeRun` result.** `NativeOps::run` returns `NativeRun { acted, freed, skipped }`. `acted` is false when every part was skipped: the item is then not counted as deleted, and each skipped part is a skip note whose target is the disk path. The flush report shape does not change, so the bindings and the receipt stay as they are (the receipt already shows skipped counts).
6. **Read-only preview for dry run.** `NativeOps::preview` (default: acted, nothing measured, nothing skipped) lets a dry run report the same skips without changing anything. For virtual disks it runs the same in-use and Docker checks and never opens a disk through the Virtual Disk API.

## Risks / Trade-offs

- [The source no longer shows the *SKIPPED* running notice before the flush] → the option still reads `0 B`, and the receipt reports each disk left alone. Accepted: the notice was wrong for every disk that was free.
- [Something else holds a disk briefly, such as an antivirus scan] → the disk is skipped as in use this time and compacted next time; never touched while held.
- [Whether WSL detaches a terminated distribution's disk while the VM keeps running was not observed on the owner's machine (that needs stopping a distribution, which this change never does)] → either way is safe: a disk still attached is skipped, a detached one is compacted.
