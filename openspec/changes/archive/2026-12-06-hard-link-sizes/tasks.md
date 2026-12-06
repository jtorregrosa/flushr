## 1. Hard-link-aware sizes

- [x] 1.1 `index.rs`: count long names per record; `Found.hard_links` for files with more than one link; fake volume with extra links; test
- [x] 1.2 `scanner.rs`: collector holds linked files at 0 bytes and settles them at the end of the option; tests (all links, partial links, duplicates, non-delete operations)

## 2. Sources

- [x] 2.1 `rules/pnpm.xml` and `rules/bun.xml` with running detectors and warnings; catalog rows; counts and snapshot; scan test

## 3. Docs and checks

- [x] 3.1 DESIGN.md §7 and the developer-cleaners spike
- [x] 3.2 Owner's machine: scan only
- [x] 3.3 `pwsh scripts/ci.ps1` green
