## Context

BleachBit keeps a `cookie_keep_list.json` (JSON array of domains) and its `cookie` action deletes the rows of non-kept hosts from Chromium `cookies.host_key` and Firefox `moz_cookies.host`, then vacuums; with an empty list it deletes the file; an unreadable list fails the action. flushr already scans `cookie` actions as `Operation::Modify { command: "cookie" }` file items and the flush engine skips them as unavailable. `flushr-settings` is still empty.

## Goals / Non-Goals

**Goals:** one keep list for every browser; fail safe when the list is broken; host listing for a future picker; CLI parity.

**Non-Goals:** UI, other row-level commands (#25), syncing the list across machines, per-browser lists.

## Decisions

### D1 Pure model in `flushr-core::cookies`
`normalize_domain(&str) -> Result<String, InvalidDomain>`; `KeepList` wraps a `BTreeSet<String>` with `from_domains`, `insert`, `remove`, `keeps(host)`, `len`, `is_empty`, `iter`, serde as a JSON array (`try_from = Vec<String>`). `keeps` normalizes the host and checks equality or a `.`-boundary suffix. No I/O, so the UI and engine share it.

### D2 Storage in `flushr-settings`
`config_dir() -> Result<PathBuf, SettingsError>` uses `FLUSHR_CONFIG_DIR`, else `directories::ProjectDirs::from("io.github", "jtorregrosa", "flushr").config_dir()`. `KEEP_LIST_FILE = "cookies-to-keep.json"`. `load_keep_list_from(dir)` / `save_keep_list_to(dir, &KeepList)` plus wrappers using `config_dir()`. Save writes `<file>.tmp` then renames over the target (atomic on NTFS for the same volume) and creates the folder. JSON is pretty printed so users can edit it. Errors (`SettingsError::{NoConfigDir, Io{path, source}, Parse{path, message}}`) always name the file. The later `settings` change adds `settings.toml` next to it.

### D3 Engine integration
`Flusher::with_keep_list(self, Result<KeepList, String>) -> Self`; default is `Ok(empty)` so existing callers are unchanged. In `run_path` the arm `(Modify{command}, File) if command == "cookie"` calls `cookies::clean(path, keep, mode)` in a new `cookie.rs`:

| keep list | execute | dry run |
|---|---|---|
| `Err(msg)` | `Failed(KeepListUnreadable{message})` | same |
| empty | delete db, `-wal`, `-shm` (missing side files ignored); freed = sum of deleted sizes | sum of sizes |
| non-empty | header check → `NotCookieDatabase`; open RW, busy timeout 250 ms; table `cookies`/`host_key` or `moz_cookies`/`host` else `NotCookieDatabase`; in one transaction `DELETE FROM t WHERE c = ?` for each distinct non-kept host; `VACUUM`; freed = (db + wal before) − (db + wal after), saturating | read-only open; estimate = size × deleted rows / total rows |

The empty-list case does not check the schema: it matches BleachBit and the item came from a rule that names the cookie file. Deleting by exact host value avoids SQL string building and keeps the kept logic in Rust. BUSY/LOCKED → `InUse`.

New report variants: `SkipReason::NotCookieDatabase`, `FailReason::KeepListUnreadable { message }` (serde `kind` tags `notCookieDatabase`, `keepListUnreadable`).

### D4 Host listing
`flushr_clean::cookie_hosts(paths) -> CookieHosts { hosts: BTreeSet<String>, errors: Vec<(PathBuf, String)> }` opens each file read-only (`SQLITE_OPEN_READ_ONLY`, busy 250 ms), reads distinct hosts from whichever table exists, normalizes them. A locked database (browser open) is reported in `errors`.

### D5 CLI
`flushr cookies hosts [--json]`: loads rules, scans every option that contains a `Cookie` action (Selection::Only), collects file items with the `cookie` command, prints `host` lines with `  [kept]`, then errors; JSON `{hosts:[{host,kept}], errors:[{path,message}]}`; exit 0 (errors are informational) and 2 when the keep list is unreadable. `flushr cookies keep`: load, apply `--remove` then `--add`, save only when changed, print one domain per line or a JSON array; invalid domain / unreadable list → stderr + exit 2. `flushr flush` passes `load_keep_list().map_err(to_string)`.

### D6 Tests
Core unit tests for normalization and matching (incl. proptest: a kept domain keeps any `x.` prefix). Settings tests in temp folders (missing, BOM, malformed, invalid domain, round trip, atomic tmp removed). Clean tests build Chromium-like and Firefox-like databases in temp folders (unreadable list, empty list with wal/shm, kept hosts, unknown schema, dry-run estimate, locked database via an open exclusive transaction, host listing). CLI tests use `FLUSHR_CONFIG_DIR` pointing at a temp folder.

## Risks / Trade-offs

- Browsers keep cookie databases locked while running; those sources are already blocked by running detection, and a remaining lock gives `InUse`, never corruption.
- Chromium encrypts cookie values but not `host_key`, so host matching works without decryption.
- A hand-edited invalid file disables cookie cleaning until fixed; that is the fail-safe choice and the error names the file.
