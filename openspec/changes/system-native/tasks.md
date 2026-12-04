## 1. Rules and catalog

- [ ] 1.1 `NativeCommand` + `ActionKind::Native` in flushr-core; converter accepts `flushr.*` commands and rejects `search`/`path` on them (tests)
- [ ] 1.2 `system.xml` options `recycle_bin`, `dns_cache`, `clipboard`, `updates`; snapshot and System test updated
- [ ] 1.3 Catalog entries for the new options and optional `custom` cleaner (tests: defaults, no issue when absent)
- [ ] 1.4 `custom_cleaner(locations)` in flushr-core (tests: skipped templated locations, empty → none)

## 2. Scan

- [ ] 2.1 `Target::Native`, `ItemKind::Native`; `NativeProbe` + `Scanner::with_native`; native bytes counted (tests with fake probe: content, empty, no probe, probe error)
- [ ] 2.2 Custom source scan test: listed file, folder contents, folder itself never listed

## 3. Flush

- [ ] 3.1 `NativeOps` + `Flusher::with_native`; unavailable by default, dry run, failure (tests with fake ops); plan dedup/bytes for native items
- [ ] 3.2 `os::native::SystemNative` (Recycle Bin, clipboard, DNS cache) with SAFETY comments; windows-sys features
- [ ] 3.3 Sandbox script checks Recycle Bin and clipboard are emptied; run once

## 4. CLI and docs

- [ ] 4.1 CLI helper: settings → custom source + expert; `scan`/`flush`/`catalog`/`cookies` use it; `SystemNative` passed to scan and flush; expert gating (integration tests)
- [ ] 4.2 Docs: README, docs/architecture.md, DESIGN.md note if needed

## 5. Verify

- [ ] 5.1 `pwsh scripts/ci.ps1` green
- [ ] 5.2 PR with sandbox result
