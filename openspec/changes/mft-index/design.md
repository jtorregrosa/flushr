## Context

Walks are the cost of a scan: every folder is a `read_dir` (an open, an enumeration, a close), and the file system serializes opens. The prototype (`FSCTL_GET_NTFS_FILE_RECORD` on 8 handles) read all 3.96 M file records of C: in 2.9 s, then listed the owner's profile from memory in 0.6 s. ADR 0010 makes the app run elevated, which these calls need.

## Goals / Non-Goals

**Goals:** list walked and deep-scanned folders from an in-memory index of each NTFS volume, with the same items as the walk; fall back to the walk for anything the index cannot answer; keep `unsafe` in the OS layer.

**Non-Goals:** keeping an index between scans (USN journal), reading the raw `$MFT`, indexing non-NTFS volumes, changing file and glob searches, changing deletion (the flusher still re-validates every item through the normal file API).

## Decisions

### Read file records with `FSCTL_GET_NTFS_FILE_RECORD`, one handle per thread
- It goes through NTFS and its cache, so it sees the live state and works with BitLocker.
- The raw `$MFT` read was 1.5 s slower single-threaded, needs the physical disk on this Windows build and fails on encrypted volumes.
- `FSCTL_ENUM_USN_DATA` has no sizes.
- Synchronous handles serialize their I/O, so each rayon worker opens its own handle.

### Split: parsing in `flushr-scan`, reading in `flushr-clean`
- `flushr-scan` defines `NtfsVolumes` → `NtfsVolume` → `RecordReader` (like `NativeProbe`) and parses records itself. The parser is plain safe code tested with synthetic records.
- `flushr-clean::os::ntfs::SystemVolumes` only opens `\\.\X:` and issues the two control codes.

### What a record contributes
- In use: header flag `0x01`.
- Folder: header flag `0x02`.
- Extension records (non-zero base reference) add to their base record.
- Names: every `$FILE_NAME` except DOS-only ones. Hard links give one name per parent, each listed, as the walk does. DOS-only names are kept for folders, only to resolve 8.3 paths such as a `TEMP` of `C:\Users\JTORR~1\…`.
- Size: the unnamed `$DATA` real size (non-resident, starting VCN 0) or the value length (resident). This is what `metadata().len()` returns.
- Links: the reparse attribute (`$STANDARD_INFORMATION`) with a name-surrogate tag, taken from `$FILE_NAME` (offset `0x3C`) or a resident `$REPARSE_POINT`. This is exactly what `std` calls `is_symlink()` (symbolic links, junctions, mount points). Other reparse points, such as OneDrive placeholders and WOF-compressed files, stay files or folders, as in the walk.
- Fixups: applied when the sector ends carry the update sequence number. Applying them is idempotent, so records the control code already fixed up stay correct.
- Volume metafiles (records below 24, children of the root) are left out.

### Index layout
- Nodes by record number: size and kind, 16 bytes each.
- Names grouped by parent in one array (compressed-row layout: start offset per record). Each name holds the record, parent, and offset and length into one UTF-16 arena.
- Paths are rebuilt with `OsString::from_wide`, so names that are not valid Unicode round-trip exactly.
- Built in parallel chunks of 64 k records and merged once.

### When to build
- After the variables are resolved and before the scan's fork-join, for the volumes of every walk root and deep root.
- Volumes are built one after another, each in parallel.
- Building lazily inside a walk would block rayon workers on a `OnceLock` while the builder needs them.
- The index is dropped with the scan.

### Fallback rules
`list_below` asks the index first and walks when it returns `None`. That happens when:
- the folder's volume has no index;
- a path component is not found or is a link (the walk then resolves it as before);
- the index failed: the volume could not be opened, a reader failed, more than 1 % of the reads failed, or the build was cancelled.

### Elevation
- `crates/flushr-app/build.rs` embeds a manifest with `requireAdministrator` only when `PROFILE=release`.
- Development and test binaries keep Tauri's default manifest, so `pnpm dev`, `cargo test` and Playwright run unelevated and use the walk.
- The admin notice and *Restart as administrator* remain for those builds.

## Risks / Trade-offs

- **Memory:** the index of C: on the owner's machine holds about 4.7 M entries. Peak working set of an elevated `flushr scan` rose from 939 MiB (walk) to about 1.3 GiB. It lives only during a scan; storing names as UTF-8 could shrink it later.
- **Live changes:** files created or removed during the build may differ from a walk at another moment. This is the same as a walk, and deletion re-validates.
- **Release-only elevation:** a bug that appears only in elevated mode is caught by the ignored integration test (`cargo test -p flushr-clean --test ntfs -- --ignored` from an elevated shell), which compares index and walk listings of a temp tree.
- **Installer and updater:** a `requireAdministrator` executable started with `CreateProcess` from an unelevated parent fails (`ERROR_ELEVATION_REQUIRED`). Start menu, Explorer and `ShellExecute` prompt for consent. The NSIS *Run flushr* checkbox must be checked in Windows Sandbox before v0.1.
- **Standard accounts:** an over-the-shoulder admin makes `%AppData%` resolve to the admin's profile. The existing notice for a different account covers it.
- **Packaged app folders (MSIX):** a folder that Windows projects into a profile for a packaged app (for example `AppData\Local\SWT` of a Store app) lives physically under `AppData\Local\Packages\<package>\LocalCache`. The index places it there only, so a path through the projection is not in the index and is walked (the fallback rule), while a deep scan of the whole profile lists those files once, at their physical path, where the walk lists them twice. Measured on the owner's machine: 2 of 128 `deepscan/backup` items.
