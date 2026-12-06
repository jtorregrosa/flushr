## Why

Pruning Docker objects (#54) or deleting files inside a WSL distribution frees space inside a virtual disk, but the `.vhdx` file on Windows never shrinks by itself: on the owner's machine Docker's disk is 113 GiB and Ubuntu's 6.3 GiB (spike `docs/spikes/developer-cleaners.md` §1). Giving that space back to Windows is the last step of reclaiming it. Issue #55. Not in BleachBit: said explicitly here, in DESIGN.md §7 and in the rule file.

## What Changes

- Two new native commands, `flushr.vhdx.docker` (Docker Desktop's data disk) and `flushr.vhdx.wsl` (the disk of every WSL 2 distribution, read from the signed-in user's `Lxss` registry entries), compacted through the Virtual Disk API per ADR 0011: opened detached with metadata-operation access and compacted without the file system. No `diskpart`, no child process, nothing mounted.
- New flushr-authored **Virtual disks** source (`virtual_disks`, Developer tools), both options `SLOW` and off by default. Its running detectors (`vmmemWSL`, `vmmem`, `Docker Desktop.exe`, `com.docker.backend.exe`) skip the source with the usual notice while WSL or Docker runs; flushr never shuts them down. A disk still attached cannot be opened, so the call fails instead of touching it.
- The scan lists each source with an item of 0 bytes: the gain is unknown until compacting. **Native operations may now report what they freed**; the flush report uses that figure instead of the scan's estimate, so the receipt and the done state show the measured gain.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-native`: virtual disks compacted through the Virtual Disk API; native operations may report measured freed bytes.
- `cleaner-rules`: the `virtual_disks` cleaner ships.
- `source-catalog`: virtual disk options are `SLOW` and off by default.

## Impact

- Crates: `flushr-core` (`NativeCommand`), `flushr-clean` (`os/vhdx.rs` with the only new `unsafe`, `NativeOps::run` returns `Option<u64>`, executor), `flushr-cleanerml` (rule file, snapshot), catalog data. `windows-sys` gains the `Win32_Storage_Vhd` feature. No new dependency; bindings unchanged.
- Tests create and compact a throwaway VHDX in a temp folder; the owner's real disks were only listed (scan and dry run).
