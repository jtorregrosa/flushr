## Why

After `scan-flush-performance` a full scan still takes 5.1 s with Deep scan off and 9.2–10.5 s with it on. The time goes into opening folders one by one: the owner's profile has 442 k folders, and `%Temp%` alone has 223 k. There is no cheaper way to read a folder, so the walk itself has to go.

Tools like WizTree and Everything read the NTFS master file table (MFT) instead, which lists every file of a volume with its parent, name, attributes and size. A prototype on the owner's machine (C:, 930 GB, 3.96 M file records) measured:

| Route | Whole volume |
|---|---|
| `FSCTL_GET_NTFS_FILE_RECORD`, 8 threads | **2.9 s** |
| Raw `$MFT` read through `\\.\PhysicalDrive0`, 1 thread | 4.4 s (reading `\\.\C:` is refused on this build; BitLocker would make it unreadable) |
| `FSCTL_ENUM_USN_DATA` | 20 s, and no sizes |

The per-record route matched the folder walk of the profile (1.543 M files, 445 k folders, 376.98 GiB against 1.546 M, 442 k and 376.96 GiB; the walk ran minutes earlier on a live system).

Every route needs an elevated process. The owner decided on 2026-12-05 that flushr always runs as administrator (ADR 0010, superseding ADR 0008).

## What Changes

- **Release builds require administrator** (`requireAdministrator` in the application manifest). Development builds keep the default manifest so `pnpm dev` and tests run unelevated; the elevated-restart path stays for them.
- **NTFS index.** Before a scan, the scanner reads the MFT of every NTFS volume it will walk, in parallel, into an in-memory index. Walk and deep searches list folders from it. A folder the index cannot place (another file system, a path through a link, a name it does not know, an index that failed to build) is walked as before. File and glob searches, registry and native actions are unchanged.
- **Same results.** Index listings follow the walk's rules: links (name-surrogate reparse points) are listed with zero bytes and never descended, folders come after their contents, claimed folders are skipped, and sizes are the logical size of the unnamed data stream.
- **`flushr scan --timings`** prints how long each volume index took, or why a volume was walked instead.

This is new behaviour that BleachBit does not have (it walks with `os.scandir`); it changes how fast a scan runs, not what it finds.

## Capabilities

### Modified Capabilities
- `scan-engine`: walks and deep searches read an NTFS index when the process can build one.
- `desktop-shell`: release builds run elevated.

## Impact

- `crates/flushr-scan`: new `index` module (traits, MFT record parsing, index and listing); `search` and `scanner` use it.
- `crates/flushr-clean`: new OS-layer module `os::ntfs` reading file records through `DeviceIoControl` (`unsafe`, with `// SAFETY:` comments).
- `crates/flushr-app`, `crates/flushr-cli`: pass the OS volumes to the scanner.
- `crates/flushr-app/build.rs`: release manifest.
- Docs: ADR 0010, ADR 0008 marked superseded, `CLAUDE.md` decision table, `docs/architecture.md`.
