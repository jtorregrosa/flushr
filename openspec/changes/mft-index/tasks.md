## 1. Decision records

- [x] 1.1 ADR 0010 (always elevated, release manifest); ADR 0008 marked superseded; `CLAUDE.md` decision table; `docs/architecture.md`

## 2. Scan engine (`flushr-scan`)

- [x] 2.1 `index` module: `NtfsVolumes` / `NtfsVolume` / `RecordReader` traits; record parsing (fixups, names, size, kind, extension records)
- [x] 2.2 Parallel build into nodes, names grouped by parent and a UTF-16 arena; failure and cancellation give no index
- [x] 2.3 Listing from the index with the walk's rules (links, order, skip set, metafiles); path resolution with short names; `None` when it cannot place a folder
- [x] 2.4 Scanner: `with_volumes`, build before the fork-join for the volumes of walk and deep roots; searches list through the index first
- [x] 2.5 Tests: record parsing, index listing equals the walk of the same tree (fake volume), links, short names, fallback

## 3. OS layer (`flushr-clean`)

- [x] 3.1 `os::ntfs::SystemVolumes`: open `\\.\X:`, `FSCTL_GET_NTFS_VOLUME_DATA`, a handle per reader, `FSCTL_GET_NTFS_FILE_RECORD`
- [x] 3.2 Ignored elevated test: index listing of a temp tree equals the walk

## 4. Hosts

- [x] 4.1 App and CLI pass `SystemVolumes`; `flushr scan --timings` prints per-volume index time and entries
- [x] 4.2 Release-only `requireAdministrator` manifest in `crates/flushr-app/build.rs`

## 5. Wrap up

- [x] 5.1 Measure (`flushr scan --timings`, elevated and not; peak memory); record figures in the PR
- [x] 5.2 `pwsh scripts/ci.ps1` green
