## 1. Model and storage

- [x] 1.1 `flushr-core::cookies`: `normalize_domain`, `InvalidDomain`, `KeepList` (serde as array) with unit tests and a proptest for subdomain matching
- [x] 1.2 `flushr-settings`: `config_dir` (`FLUSHR_CONFIG_DIR`), `SettingsError`, `load_keep_list[_from]`, `save_keep_list[_to]` (atomic), tests for missing, BOM, malformed, invalid domain and round trip

## 2. Engine

- [x] 2.1 `flushr-clean` report variants `SkipReason::NotCookieDatabase` and `FailReason::KeepListUnreadable`
- [x] 2.2 `cookie.rs`: clean (unreadable, empty list with side files, keep-aware delete + vacuum, unknown schema, in use, dry-run estimate) wired into `Flusher::with_keep_list`
- [x] 2.3 `cookie_hosts` read-only listing
- [x] 2.4 Integration tests with Chromium-like and Firefox-like databases in temp folders

## 3. Command line and docs

- [x] 3.1 `flushr cookies hosts|keep` and `flush` loading the keep list, with integration tests using `FLUSHR_CONFIG_DIR`
- [x] 3.2 README, docs/architecture.md and crate docs; drop `cookie` from issue #25

## 4. Verify

- [x] 4.1 `pwsh scripts/ci.ps1` passes
- [x] 4.2 PR notes the keep list location and fail-safe behaviour
