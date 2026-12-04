## Context

`system.xml` (flushr-authored CleanerML) covers the file-based System options. BleachBit implements Recycle Bin, DNS cache and clipboard in Python against Win32; CleanerML cannot express them. The workspace rule is that only `flushr-clean`'s OS layer may use `unsafe`; `flushr-scan` forbids it. Tests must never empty the developer's Recycle Bin or clipboard. The `settings` change stores `cleaning.custom_locations` and `cleaning.expert`, which nothing reads yet.

## Goals / Non-Goals

**Goals:** native System options flowing through the same scan → plan → flush path; Windows Update leftovers; *Custom* source; Expert mode for the CLI.

**Non-Goals:** UI (clean-view, settings-view); per-drive Recycle Bin items; clipboard history (Win+V) — only the current clipboard is emptied.

## Decisions

### D1 Native action kind
`flushr_core::rules::NativeCommand { RecycleBin, DnsCache, Clipboard }` with `command()` → `flushr.recycle_bin` / `flushr.dns_cache` / `flushr.clipboard`, and `ActionKind::Native(NativeCommand)`. `needs_search()` is false. The CleanerML converter rejects a native action that has `search` or `path` (`InvalidAttribute`). The `flushr.` prefix cannot collide with CleanerML commands. Alternative (separate config outside CleanerML) rejected: the System source would then be built from two places.

### D2 Scan model
`Target::Native { command }`, `ItemKind::Native`, `Operation::Modify { command }`. Native item bytes count towards the option's reclaimable bytes and the plan bytes (as files with `Delete` do); `files` counts files only. Plan identity for dedup is the command.

### D3 Probe
`flushr_scan::NativeProbe: Send + Sync + Debug { fn probe(&self, NativeCommand) -> io::Result<Option<u64>> }` — `Some(bytes)` → one item, `None` → nothing to clean. `Scanner::with_native(self, Box<dyn NativeProbe>)`; without it native actions yield nothing and no issue. Errors become `ScanIssue` with the command as path.

### D4 Operations
`flushr_clean::NativeOps: Send + Sync + Debug { fn run(&self, NativeCommand) -> io::Result<()> }`. `Flusher::with_native(self, &'a dyn NativeOps)`; without it native items are skipped as `Unavailable { command }`. Success → `Done { freed: item.bytes }`, counted as deleted. Dry run → planned bytes, no call. Error → `Failed(Io { message })`.

### D5 Windows implementation (`os::native::SystemNative`, implements both traits)
- Recycle Bin: `SHQueryRecycleBinW(null, &mut SHQUERYRBINFO)` for all drives; `i64NumItems == 0` → `None`. Empty with `SHEmptyRecycleBinW(null, null, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND)`.
- Clipboard: probe `CountClipboardFormats() > 0` → `Some(0)`. Run: `OpenClipboard(null)` (retried 5 × 20 ms because other processes hold it briefly), `EmptyClipboard`, `CloseClipboard`.
- DNS cache: probe always `Some(0)`. Run: `LoadLibraryExW("dnsapi.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)` + `GetProcAddress("DnsFlushResolverCache")` (undocumented, `BOOL WINAPI fn()`), `FreeLibrary`.
- windows-sys features added: `Win32_System_DataExchange`, `Win32_System_LibraryLoader`, `Win32_System_Memory` if required by the clipboard bindings.
- Only the CLI (later the app) passes `SystemNative`; library tests use fakes. The real calls run in Windows Sandbox (`scripts/sandbox/inside.ps1` adds a file to the Recycle Bin and text to the clipboard).

### D6 System options
`system.xml` gains `recycle_bin`, `dns_cache`, `clipboard` (one native action each) and `updates` (`walk.all` of `%WinDir%\SoftwareDistribution\Download`, warning *Removing downloaded updates may prevent uninstalling some updates.*). Catalog: `recycle_bin` IRREVERSIBLE danger, `clipboard` IRREVERSIBLE caution, `updates` IRREVERSIBLE caution + admin, `dns_cache` untagged (so on by default).

### D7 Custom source
`flushr_core::rules::custom_cleaner(locations: &[String]) -> Option<Cleaner>`: id `custom`, label `Custom`, option `locations` (*Custom locations*); cleaner var `location` whose values are the locations (literal templates; locations with `%` or `$$` skipped; none left → `None`). Actions: `delete search=file type=f $$location$$` (a listed file) and `delete search=walk.all $$location$$` (a listed folder's contents). Substituted variable text is glob-escaped by the scanner, so brackets in folder names are safe. Catalog entry `[custom]` (system category, `locations` IRREVERSIBLE caution); `Catalog::build` treats `custom` as an optional cleaner and does not report it as unknown when absent. Every plan/flush safety rule applies (protected paths, links). The CLI merges it via `RuleSet::merge`.

### D8 Expert mode in the CLI
A shared CLI helper loads settings once and returns rules (+ custom) and options. `flush`: `--cleaner`/`--option` naming an expert-only source fails with exit 2 (`… needs expert mode: flushr settings set cleaning.expert true`) when expert is off. `scan` and `flush` pass `deep_roots = [%USERPROFILE%]` when expert is on, none otherwise.

## Risks / Trade-offs

- `DnsFlushResolverCache` is undocumented → resolved dynamically; missing export → error message, item fails, nothing else affected.
- Recycle Bin size is the shell's figure; freed bytes equal the probed size, not re-measured.
- Clipboard probe reports 0 bytes, so it never changes totals.
