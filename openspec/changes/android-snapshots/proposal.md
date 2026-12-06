## Why

The Android emulator saves each virtual device's whole running state (RAM included) to a Quick Boot snapshot when it closes, and keeps it until the next start. On the owner's machine one device holds 2.0 GiB in `snapshots\default_boot`. Deleting it only costs one cold boot, after which the emulator saves a new one. Issue #75. Not in BleachBit: its `android_studio` cleaner covers IDE caches and Gradle only; said here and in the rule file.

The spike (`docs/spikes/developer-cleaners.md` §6) left AVDs out of scope because they are installed devices. The Quick Boot snapshot is not: it is state the emulator rebuilds by itself.

## What Changes

- New flushr-authored rule file `rules/android_emulator.xml`: cleaner `android_emulator`, option `quick_boot`, `walk.top` on `%UserProfile%\.android\avd\*.avd\snapshots\default_boot`. Snapshots saved by hand and device disks are never matched.
- Running detectors: `emulator.exe` and the `qemu-system-*` emulator processes, same user.
- Catalog row in Developer tools: `SLOW` (caution), off by default.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cleaner-rules`: the Android emulator cleaner ships.

## Impact

- `flushr-cleanerml` (rule file, embedded count, cleaner bound, snapshot), catalog data, a scan test in `flushr-scan/tests/developer_tools.rs`. No engine change, no new dependency.
- `ANDROID_AVD_HOME` and `ANDROID_USER_HOME` are not read, like the other developer rules, which only cover default locations.
