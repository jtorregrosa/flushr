## 1. Runner

- [x] 1.1 `os/program.rs`: `Program`, `Runner`, direct and shell-token launches, quoting, timeout; tests (fake, `where.exe`, elevated `--ignored`)

## 2. uv

- [x] 2.1 `NativeCommand::UvCachePrune`; `os/uv.rs` locate, probe, prune, link-aware measurement; tests (fake prune, hard link, real uv on a throwaway cache)
- [x] 2.2 `rules/uv.xml` with running detector; counts and snapshot; catalog row off by default

## 3. Docs and checks

- [x] 3.1 CLAUDE.md product-decision row, DESIGN.md §7
- [x] 3.2 Owner's machine: scan and dry run only
- [x] 3.3 `pwsh scripts/ci.ps1` green
