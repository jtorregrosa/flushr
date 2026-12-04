# Design

## Context

`cleaner-rules` gives a validated `RuleSet` (`flushr-core::rules`): cleaners with variables, options and actions whose paths are `PathTemplate`s (`$$var$$`, `%Env%` segments). BleachBit resolves the same rules in `Action.py` (`expand_multi_var`, `_get_paths`), `CleanerML.py` (`default_vars`), `Windows.py` (`expand_windows_system_vars`, `setup_environment`) and `FileUtilities.py` (`children_in_directory`). This change ports those semantics to `flushr-scan`, which must stay read-only and free of `unsafe`.

The issue (#2) suggested `jwalk` + `globset`. `jwalk` 0.9.0 is now marked deprecated by its author on crates.io, so it is not used.

## Goals / Non-Goals

**Goals:**
- Same results as BleachBit for the Windows rules, with stricter safety (no literal unresolved paths, no links).
- Full scan of a typical profile in under 2 s warm; cancellation within 200 ms.
- Deterministic, testable: environment and registry are injected.

**Non-Goals:**
- Running-application detection, in-use files, protected-path denylist, deletion plan (`flush-engine`).
- Grouping options into Sources, risk (`source-catalog`).
- Tauri commands and UI (`clean-view`).

## Decisions

### D1. Walking: `std::fs::read_dir` + `rayon`, options and sub-folders in parallel
Options are scanned in parallel with `rayon::par_iter`, and each walk lists a folder with `std::fs::read_dir` and walks its sub-folders in parallel too (results are concatenated in a fixed order, each folder after its contents). Per-option parallelism alone was not enough: one real profile had a single option (`android_studio/gradle_cache`, 75k files) that kept a sequential walk at ~4.5 s while every other option was done. On Windows `DirEntry::metadata` comes from the directory listing, so measuring needs no extra system call per file.
*Alternatives:* `walkdir` (sequential inside one tree; was the first implementation), `jwalk` (deprecated), `ignore::WalkParallel` (unordered, filtering features unused).

### D2. Links
`std` reports junctions and symbolic links (name-surrogate reparse points) as symlinks; the walk never descends into an entry whose own metadata is a link. A link is yielded as an item with zero bytes and kind `Link`. Tests create a real junction with `mklink /J` (no admin needed).

### D3. Globs: `glob` crate, values escaped
Globs use `glob::glob_with` with `case_sensitive: false`, `require_literal_separator: true`, `require_literal_leading_dot: false`. Text substituted from variables and the environment is escaped with `glob::Pattern::escape` before globbing, so a user name containing `[` cannot turn into a pattern; only the rule author's own text is a pattern. `glob` and all walk searches go through the glob step (a path with no wildcard matches itself if it exists), as in BleachBit.

### D4. Environment
`Environment` holds a case-insensitive map (keys upper-cased) plus multi-value entries:
- `%WindowsSystem%` → `%WINDIR%\System32`, `%WINDIR%\SysWOW64` (64-bit; flushr ships x64 only).
- `$$ProgramFiles$$` → unique of `%ProgramFiles%`, `%ProgramFiles(x86)%`; `$$CommonProgramFiles$$` → `%CommonProgramFiles%`, `%CommonProgramFiles(x86)%` (BleachBit, running 64-bit, gets native + x86 through `ProgramW6432`; same set).
- `%LocalAppDataLow%` → parent of `%LOCALAPPDATA%` + `LocalLow`; `%CommonAppData%` → `%ProgramData%`; `%Documents%` → `directories::UserDirs::document_dir()` (Known Folder API, safe wrapper), falling back to `%USERPROFILE%\Documents`. Values already in the process environment win.
`Environment::from_process()` builds it; `Environment::from_pairs()` builds it for tests.

### D5. Expansion
`expand(template, vars, env) -> Result<Vec<String>, ExpandError>` produces the cartesian product of cleaner-variable values (each value itself expanded through the environment; glob values resolved against the file system; registry values read through the registry port) and multi-value environment entries. Each result: forward slashes → backslashes, must start with a drive (`X:\`) or UNC prefix (`\\`), else `ExpandError::NotAbsolute`. Undefined environment variable → `ExpandError::UndefinedEnv`. Both become `ScanIssue`s; the path is skipped. Variable values are resolved once per cleaner and cached for its options.
Literal variable values and registry key paths go through `expand_text` (same substitution, no absolute check), since they can be fragments. Some corpus actions and variable values carry Unix paths without an `os` attribute (`~/…`, `/…`, `$XDG_CACHE_HOME/…`, `$APPDATA\…`); a raw path starting with `~`, `/` or a single `$` is treated as not applicable on Windows and skipped silently, not reported.

### D6. Registry port
`trait Registry: Sync { fn key_exists(&self, key: &RegKey) -> bool; fn value(&self, key, name) -> Option<RegValue> }`. `WinRegistry` implements it with the `winreg` crate (read-only `KEY_READ` opens). Hives accepted: `HKCU`, `HKLM`, `HKCR`, `HKU`, `HKCC` and their long names; others → issue. Tests use an in-memory fake. Note: no CleanerML var uses `search="winreg"` today, but winapp2 needs the same port.

### D7. Model
```rust
pub struct ScanRequest { pub selection: Selection, pub deep_roots: Vec<PathBuf> }
pub enum Selection { All, Only(Vec<OptionRef>) } // cleaner, optional option
pub struct ScanReport { pub options: Vec<OptionScan>, pub issues: Vec<ScanIssue>, pub cancelled: bool }
pub struct OptionScan { pub cleaner: CleanerId, pub option: OptionId, pub status: OptionStatus,
                        pub items: Vec<Item>, pub files: u64, pub bytes: ByteSize }
pub enum OptionStatus { Complete, Unsupported { commands: Vec<String> } }
pub struct Item { pub target: Target, pub kind: ItemKind, pub bytes: u64, pub operation: Operation }
pub enum Target { Path(PathBuf), Registry { key: String, value: Option<String> } }
pub enum ItemKind { File, Dir, Link, RegistryKey, RegistryValue }
pub enum Operation { Delete, Modify { command: String } }
pub enum ScanEvent { OptionStarted{..}, OptionFinished{.., files, bytes}, Finished { cancelled } }
```
Types derive `Serialize` for the CLI JSON. `Scanner::new(&RuleSet, Environment, Box<dyn Registry>)` and `scan(&ScanRequest, Option<&Sender<ScanEvent>>, &CancelToken) -> ScanReport`. Options in the report keep rule order (cleaner id, option order), regardless of completion order. Within an option, items are deduplicated case-insensitively by path, first occurrence wins; `files` counts items of kind `File`; `bytes` sums `File` items whose operation is `Delete`.

### D8. Cancellation
`CancelToken` wraps `Arc<AtomicBool>`. Checked before each option, each expanded path and each walked entry; a cancelled option is dropped from the report (only finished options are kept) and `cancelled` is set.

### D9. CLI
`flushr scan [--json] [--cleaner <id>]... [--timings]`. Text: `cleaner/option  N files  size` for options with items, then `Total`, then issues. Exit 0 unless an I/O error writing output (2) or an unknown `--cleaner` id (2, message on stderr).

### D10. Tests
Unit tests per module (env, expand, search, filter). Integration tests build trees in `tempfile` dirs and synthetic `RuleSet`s via `flushr_cleanerml::load` with inline XML (dev-dependency). A junction test and an access-denied test (`icacls /deny` on a temp folder) are Windows-only and clean up after themselves. A synthetic-tree benchmark test (`#[ignore]`, run with `--run-ignored`) builds 50,000 files and reports timing; real-profile timing is measured with `flushr scan --timings` and recorded in the PR.

## Risks / Trade-offs

- [One huge option walks on one thread] → acceptable for now; revisit with `ignore::WalkParallel` per root if measurements show it.
- [`glob` follows links while matching intermediate components] → only the rule's root components are globbed; walks below never follow links. Documented.
- [Logical size ≠ allocated size on compressed/sparse files] → logical size matches what Explorer shows as "Size"; acceptable.
- [Access-denied test depends on `icacls`] → available on all supported Windows; test restores ACLs in a drop guard.

## Migration Plan

None; new functionality.

## Open Questions

None blocking.
