# Design

## Context

`flushr-scan` produces a `ScanReport`: per option an ordered list of `Item { target, kind, bytes, operation }` (folders after their contents, links listed but never descended). `flushr-core` provides the catalog (risk, safe defaults, admin) and the rule model, including `RunningDetector { Exe { name, same_user }, Path(PathTemplate) }`. This change adds the only code that changes the machine.

## Goals / Non-Goals

Goals: delete exactly what the scan listed; never more; make every refusal and skip explainable; same code path for dry run; prompt cancellation; keep `unsafe` to a tiny, reviewed OS module.

Non-goals: the remaining modify commands (`app-data-cleaners` change), cookies to keep (#7), Recycle Bin and other native System options (#21), the UI and the single-instance hand-over (#9), secure overwrite (out of scope for the product).

## Decisions

### D1. Crate layout

`flushr-clean` depends on `flushr-core` and `flushr-scan` (it consumes `ScanReport`, `Item`, `Selection`, `Environment`, `RegKeyPath`, `CancelToken`). Modules:

- `protect.rs` - protected locations.
- `running.rs` - running-application detection.
- `plan.rs` - `DeletionPlan` and its builder.
- `execute.rs` - `Flusher`, re-validation and the per-item actions.
- `registry.rs` - `RegistryEditor` port, Windows implementation, in-memory fake.
- `sqlite.rs` - header check and `VACUUM`.
- `report.rs` - `FlushReport`, outcomes, events.
- `os/` - `#[allow(unsafe_code)]` Windows-only module with `elevation.rs`. Every other module keeps `unsafe` denied.

### D2. Protected locations

`ProtectedPaths { entries: Vec<Protected { path, depth: Depth }> }` with `Depth::{Exact, Children, Any}`. Matching is case-insensitive on normalized paths (backslashes, no trailing separator): an item `T` is protected by `P` when `T == P`, or `T` is below `P` and (`Children` and one level below, or `Any`). Separately, any path with a component equal to `.git`, `.hg`, `.svn` or `.bzr` is protected.

`ProtectedPaths::for_windows(&Environment, &UserFolders)` builds the list from BleachBit's `protected_path.xml` (Windows and cross-platform groups translated to Windows):

| Depth | Locations |
|---|---|
| Exact | each drive root of `%SystemDrive%`/`%HomeDrive%`, `pagefile.sys`, `hiberfil.sys`, `swapfile.sys` on the system drive, `%WinDir%`, `%SystemRoot%`, `%UserProfile%`, `%LocalAppData%`, `%UserProfile%\Searches` |
| Children | `%AppData%`, `%ProgramData%`, `%LocalAppDataLow%`, `$$ProgramFiles$$` (both), `%Public%`, Documents, `%SystemDrive%\Users`, `\Boot`, `\Recovery`, `%WinDir%\System32` |
| Any | Desktop, Music, Pictures, Videos, `%OneDrive%`, and under `%UserProfile%`: `Box`, `Creative Cloud Files`, `Dropbox`, `Favorites`, `Google Drive`, `Links`, `My Virtual Machines`, `OneDrive`, `Saved Games`, `.ssh`, `.gnupg`, `.aws`, `.azure`, `.kube`, `.gcloud`, `.ansible`, `.idea`, `.git-credentials`, `.netrc`, `.env` |

`UserFolders` comes from `directories::UserDirs` (Documents, Desktop, Music, Pictures, Videos); tests build it by hand. Unset variables simply contribute nothing. Unlike BleachBit (which only warns for user-added paths), a match is a hard refusal: rules never need to delete these locations, and community rules are untrusted.

Registry: a key path with fewer than three components (hive plus two) is protected.

### D3. Running applications

`ProcessList` is a snapshot of `(lower-case exe name, owned by current user)` pairs. `ProcessList::from_system()` uses `sysinfo` (processes only, user refresh on) and compares each process `user_id` with the current process's; `ProcessList::from_entries()` serves tests. `RunningApps::detect(&RuleSet, &Environment, &ProcessList) -> BTreeMap<CleanerId, String>` returns, per blocked cleaner, a reason such as `chrome.exe is running` or `<path> exists`. A `Path` detector expands with the scan engine's expansion and matches when any expansion exists. `sysinfo` keeps this module free of `unsafe`.

### D4. Plan

```rust
pub struct DeletionPlan { pub options: Vec<PlannedOption>, pub blocked: Vec<Blocked>, pub refused: Vec<Refused> }
pub struct PlannedOption { pub cleaner: CleanerId, pub option: OptionId, pub items: Vec<Item>, pub bytes: ByteSize }
pub struct Blocked { pub cleaner: CleanerId, pub reason: String }
pub struct Refused { pub cleaner: CleanerId, pub option: OptionId, pub target: Target, pub reason: RefuseReason }
DeletionPlan::build(&ScanReport, &Selection, &ProtectedPaths, &BTreeMap<CleanerId, String>) -> DeletionPlan
```

Report order is kept. Options with status `Unsupported`, or not selected, are left out. Blocked cleaners contribute no options. Items are deduplicated by lower-cased path (or registry key/value) across the whole plan, first wins. Protected items move to `refused`. Option bytes are the sum of `Delete` file items, as in the scan. Empty options stay in the plan (they show `0 B` in the receipt).

### D5. Execution and re-validation

`Flusher::new(&ProtectedPaths, &dyn RegistryEditor)`, `execute(&DeletionPlan, &BTreeMap<CleanerId, String> /* fresh running check */, Mode, Option<&Sender<FlushEvent>>, &CancelToken) -> FlushReport`. Options run in parallel with `rayon`, items in plan order within an option (contents before folders). Per path item:

1. Cancelled? stop.
2. Protected? refused.
3. Any ancestor below the drive root is a link (`symlink_metadata().file_type().is_symlink()`, which is true for junctions and other name-surrogate reparse points)? skipped `LinkedPath`. Ancestors already checked are cached per option.
4. `symlink_metadata(path)`: not found -> `Gone`; kind differs from the scan (`File`, `Dir`, `Link`) -> `Changed`.
5. Act (skipped in a dry run, which counts the item as deleted and its current size as freed):
   - File + `Delete`: `remove_file`; on permission denied with the read-only attribute set, clear it and retry. Freed = size from step 4.
   - Link: directory links and junctions with `remove_dir`, file links with `remove_file` - both remove the link itself.
   - Dir: `remove_dir`; `DirectoryNotEmpty` -> skipped `NotEmpty`.
   - File + `Modify { "sqlite.vacuum" }`: see D7.
   - Any other `Modify` -> skipped `Unavailable { command }`.

Error mapping: raw OS errors 32 (sharing violation) and 33 (lock violation) -> skipped `InUse`; `PermissionDenied` -> failed `AccessDenied`; anything else -> failed `Io { message }`.

### D6. Registry

`trait RegistryEditor: Send + Sync + Debug { fn key_exists(&self, &RegKeyPath) -> bool; fn value_exists(&self, &RegKeyPath, &str) -> bool; fn delete_key(&self, &RegKeyPath) -> io::Result<()>; fn delete_value(&self, &RegKeyPath, &str) -> io::Result<()>; }`. `WinRegistryEditor` (Windows) opens the parent key with write access and uses `delete_subkey_all` for keys and `delete_value` for values; `MemoryRegistryEditor` keeps keys and values in a mutex for tests. Re-validation: unparsable key or fewer than three components -> refused; missing -> `Gone`. Dry run checks existence only.

### D7. SQLite vacuum

Read the first 16 bytes; anything other than `SQLite format 3\0` -> skipped `NotSqlite`. Open with `SQLITE_OPEN_READ_WRITE | SQLITE_OPEN_NO_MUTEX` (never create), `busy_timeout` 250 ms, `VACUUM`. `SQLITE_BUSY`/`SQLITE_LOCKED` -> skipped `InUse`. Freed = size before minus size after, saturating. Dry run reports 0 bytes because the gain is unknown until it runs.

### D8. Report and events

```rust
pub struct FlushReport { pub dry_run: bool, pub cancelled: bool, pub options: Vec<OptionResult>, pub blocked: Vec<Blocked>, pub refused: Vec<Refused> }
pub struct OptionResult { pub cleaner, pub option, pub freed: ByteSize, pub deleted: u64, pub skipped: Vec<ItemNote<SkipReason>>, pub failed: Vec<ItemNote<FailReason>> }
pub enum SkipReason { Gone, Changed, InUse, NotEmpty, NotSqlite, LinkedPath, Unavailable { command } }
pub enum FailReason { AccessDenied, Io { message } }
pub enum FlushEvent { OptionStarted { cleaner, option }, OptionFinished { cleaner, option, freed, deleted }, Finished { cancelled } }
```

Refusals found at execution join `refused`. Sources blocked by the fresh running check at execution are added to `blocked` and their options are not run. All types serialize in camelCase for the UI. A running application is reported once per source in `blocked` rather than as a per-item skip reason, so there is no `AppRunning` skip reason. `Refused.reason` is a human-readable `String` (for example ``inside a `.git` folder``) because the UI only displays it. `RunningApps::reasons()` exposes the map that `DeletionPlan::build` and `Flusher::execute` take.

### D9. Elevation (OS layer)

`os::elevation::is_elevated() -> io::Result<bool>` (`OpenProcessToken` + `GetTokenInformation(TokenElevation)`), `restart_elevated(exe: &Path) -> io::Result<()>` (`ShellExecuteExW`, verb `runas`, parameters `ELEVATED_RESTART_FLAG = "--elevated-restart"`, `SW_SHOWNORMAL`; a cancelled UAC prompt is `ERROR_CANCELLED` and returned as an error the UI can ignore). Uses `windows-sys` (already in the dependency tree through Tauri and `sysinfo`; plain function bindings are all this needs) instead of the `windows` crate. The parameter string is a constant, so no path or selection can cross the privilege boundary. Tests cover `is_elevated` returning without error and the constant; nothing in CI triggers UAC.

### D10. Command line

`flushr flush [--dry-run | --yes] [--cleaner <id>]... [--option <cleaner/option>]... [--json]`:

1. Load rules and catalog, scan (`Selection::Only` of the `--cleaner`/`--option` cleaners, else everything).
2. Selection: for each source with items (or each `--cleaner`), its options with `default_on`; plus every `--option` (must exist and be supported, else exit 2).
3. Running check, protected paths, plan.
4. Neither flag -> message and exit 2, nothing deleted. `--dry-run` -> execute as dry run. `--yes` -> execute.
5. Text: one line per option with results (`cleaner/option  freed  N deleted  [S skipped]  [F failed]`), blocked sources, refused count, `Total  freed`; failures listed. JSON: `FlushReport` serialized. Exit 1 when any item failed.

### D11. Tests and the sandbox

Unit and integration tests delete only inside `tempfile` folders they create: plan building, protection matching, re-validation (gone, changed, junction on the path via `mklink /J`), link removal keeps the target, read-only files, non-empty folders, file held open without delete sharing (`OpenOptions` + `share_mode(0)` from `std::os::windows::fs::OpenOptionsExt`), SQLite vacuum on a real database and on a text file, memory registry editor, running detection with fake process lists, dry run leaves everything, cancellation within 200 ms on 10,000 files.

`scripts/sandbox/run.ps1` builds `flushr.exe` (release), writes a `.wsb` that maps the binary folder read-only and a results folder read-write, and starts Windows Sandbox with `inside.ps1` as logon command. `inside.ps1` creates a synthetic profile (temp files, a read-only file, a junction from `%Temp%` to a folder of *precious* files, a `.git` folder under `%Temp%`), runs `flushr scan`, `flushr flush --dry-run`, `flushr flush --yes`, verifies that the precious files and `.git` survive and that temp is emptied, and writes `results/summary.json`. `run.ps1` waits for the summary and prints it.

The first sandbox run showed that `flushr.exe` did not start there (`STATUS_DLL_NOT_FOUND`): the sandbox, like a fresh Windows install, has no Visual C++ Redistributable. `.cargo/config.toml` therefore links the C runtime statically (`+crt-static`) for `x86_64-pc-windows-msvc`, which also keeps the desktop installer free of a redistributable prerequisite.

## Risks / Trade-offs

- **A rule targets something precious that is not on the denylist** -> mitigated by the plan review, safe defaults, and the denylist covering user data folders; new entries are cheap to add.
- **TOCTOU between check and delete** -> the window is one `symlink_metadata` call; Windows `remove_file`/`remove_dir` act on the link itself, so a swapped-in junction is removed rather than followed.
- **`sysinfo` cost** -> one process snapshot per plan and per flush (~tens of ms).
- **`rusqlite` bundled SQLite** adds C compilation to the build -> accepted; already in the stack.
- **Parallel options touching overlapping folders** -> folders are removed only when empty, so the worst case is a `NotEmpty` skip.
