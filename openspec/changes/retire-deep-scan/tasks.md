## 1. Rules

- [x] 1.1 Skip `deepscan.xml` when embedding (`RETIRED` list in `crates/flushr-cleanerml/build.rs`)
- [x] 1.2 Add `crates/flushr-cleanerml/rules/leftovers.xml` (`thumbs_db`, `ds_store`, `office_tmp`)
- [x] 1.3 Update the embedded file count, the cleaner bound and the rules snapshot

## 2. Catalog and settings

- [x] 2.1 Replace `[deepscan]` with `[leftovers]` (category `system`) in `catalog.toml`; drop the `expert` field from the catalog data, `Source`, `SourceOption` and `Catalog::visible`
- [x] 2.2 Sort `system` first within its category
- [x] 2.3 Remove `cleaning.expert` from `flushr-settings`; test that an old file with `expert` still loads

## 3. App and CLI

- [x] 3.1 App: deep roots are always the profile; drop `expert` from the view, flush and settings view; rewrite the deep-option test around Leftover files
- [x] 3.2 CLI: remove `require_expert`, `EXPERT_HINT` and the `[expert]` markers; deep roots are always the profile; update tests
- [x] 3.3 Regenerate `ui/src/lib/bindings.ts`

## 4. UI and docs

- [x] 4.1 Remove the Expert mode row from Settings, the demo preference and the e2e toggle
- [x] 4.2 Update DESIGN.md, README and CLAUDE.md
- [x] 4.3 `pwsh scripts/ci.ps1` green
