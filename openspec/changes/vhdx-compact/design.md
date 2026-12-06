## Context

ADR 0011 settled that flushr reaches other tools through their APIs. Native commands are path-less items measured by `NativeProbe` and run by `NativeOps` in the OS layer of `flushr-clean`, the only place allowed `unsafe`. Running applications already skip a source through CleanerML `<running>` detectors (`RunningApps`), with a *SKIPPED* notice and no deletion.

## Goals / Non-Goals

**Goals:**
- Shrink Docker Desktop's and WSL 2's disk files safely, with the gain reported truthfully.

**Non-Goals:**
- Running `fstrim` inside a distribution (would run commands in the user's Linux).
- Shutting down WSL or Docker (`wsl --shutdown` kills every distribution).
- Sparse VHDs (`wsl --manage --set-sparse`): not turned on; a sparse disk refuses or gains nothing, reported as an error.
- Docker disks moved to a custom location in Docker's settings.

## Decisions

1. **Virtual Disk API, detached, file-system agnostic.** `OpenVirtualDisk(VIRTUAL_DISK_ACCESS_METAOPS)` then `CompactVirtualDisk`. File-system-aware compaction needs NTFS inside; these disks hold ext4, so attaching read-only would add risk (a mounted device) for no gain. Detached compaction reclaims blocks the distribution discarded (WSL mounts ext4 with discard) and blocks never written. It also works on Windows Home, unlike `Optimize-VHD`, and needs no elevation for files the user owns (verified on a throwaway disk from an unelevated test).
2. **Two guards against compacting an attached disk.** The source's running detectors skip it while `vmmemWSL`/`vmmem` (the WSL VM, which also hosts Docker's disk) or Docker Desktop run; and `OpenVirtualDisk` fails with a sharing violation on a disk the VM holds, so a race fails the item instead of touching it.
3. **Disks found, not configured.** Docker: `%LocalAppData%\Docker\wsl\disk\docker_data.vhdx` and the pre-4.30 `wsl\data\ext4.vhdx`. WSL: every `Lxss\{GUID}` entry with `Version` 2, `BasePath` (without `\\?\`) plus `VhdFileName` (default `ext4.vhdx`), from the signed-in user's hive (ADR 0010). Only existing `.vhdx` files count; Docker's disk is not counted twice.
4. **Zero until measured.** The probe lists one 0-byte item per source when it has a disk: flushr does not promise space it cannot measure (the used size needs the distribution running). `NativeOps::run` now returns `Option<u64>`; `Some(freed)` (the drop in file size) replaces the planned bytes in the flush report. Dry run still counts the planned 0. Alternatives rejected: the file size as estimate (promises up to 113 GiB that may not come back), or a new "unknown size" display (Figma work for one source).
5. **Every disk is tried.** A failing disk does not stop the others; the first error is reported with its path.
6. **`SLOW`, off by default.** Compaction of a large disk takes minutes and blocks the flush; the owner opts in.

## Risks / Trade-offs

- [Compaction is synchronous and not cancellable] → `SLOW` tag and warning; the API documents that an interrupted compaction is safe to re-run.
- [Gain may be small without fstrim] → reported truthfully after the flush.
- [Hyper-V VMs also run as `vmmem`] → the source is skipped while any runs; conservative.
