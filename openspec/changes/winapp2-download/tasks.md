## 1. Storage and download

- [x] 1.1 `flushr_settings::data_dir()` with `FLUSHR_DATA_DIR`, plus test
- [x] 1.2 `flushr_winapp2::store` (`Meta`, `Stored`, `read`, `write`, `remove`, `check_due`) with tests for missing files, rebuilt metadata and atomic writes
- [x] 1.3 `flushr_winapp2::fetch` with `ureq` native TLS, URL policy, size limit and error types; tests against a loopback server (ok, 404, oversized, non-UTF-8) and refused plain HTTP
- [x] 1.4 `update` with outcome Updated/UpToDate and rejection of non-winapp2 text keeping the old file; tests

## 2. Command line

- [ ] 2.1 `context::community` loading the stored file when the setting is on; scan, catalog and flush use it; `--winapp2` overrides; warning on stderr for issues
- [ ] 2.2 `flushr community [status] [--json]`, `update [--url]`, `remove`; integration tests with `FLUSHR_CONFIG_DIR`/`FLUSHR_DATA_DIR` and a loopback server
- [ ] 2.3 Docs: README, architecture.md, crate README, ADR 0004 note on download

## 3. Verify

- [ ] 3.1 `pwsh scripts/ci.ps1` green (cargo deny accepts the new dependencies)
- [ ] 3.2 One real `flushr community update` against upstream recorded in the PR
