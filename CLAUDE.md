# flushr

A disk cleaner (space reclaimer) for Windows, rebuilt from scratch in **Rust** with its own design system. It replaces an earlier fork of BleachBit (https://github.com/jtorregrosa/flushr-old). That fork is a **reference for rules and behavior only**: never copy its UI.

## Status

- **Design:** done for the main flows in Figma. Spec: [docs/design/DESIGN.md](docs/design/DESIGN.md). Node ids and build notes: [docs/design/FIGMA.md](docs/design/FIGMA.md).
- **Implementation:** workspace, Tauri shell and Svelte UI are bootstrapped (`openspec/specs/`). Next change: `cleanerml-rules` (`openspec/changes/cleanerml-rules/`). Backlog: GitHub issues (labels `area:*`, milestones).

## Language

- Talk to the owner in **Spanish**.
- Everything that ships or is committed is in **English**: UI copy, Figma text and layer names, docs, code, comments, commit messages, issues.

## Stack

- **Backend:** Rust 1.99 (edition 2024), Cargo workspace in `crates/`. See [docs/architecture.md](docs/architecture.md) for crate boundaries and [docs/adr/](docs/adr/) for decisions.
- **UI:** Tauri 2 + Svelte 5 (runes) + TypeScript + Vite in `ui/`. Typed IPC through `tauri-specta`: `ui/src/lib/bindings.ts` is **generated**, never edit it by hand.
- **Platform:** Windows only (WebView2). Packaging: Tauri bundler, NSIS, per-user install.
- **Rules:** BleachBit CleanerML (embedded) and, later, winapp2.ini.
- **License:** GPL-3.0-or-later.

## Commands

| Task | Command |
|---|---|
| Run the app (dev) | `pnpm dev` |
| Build installer | `pnpm build` |
| Rust lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Rust tests | `cargo nextest run --workspace` |
| Regenerate TS bindings | `cargo test -p flushr-app export_bindings` |
| Dependency policy | `cargo deny check` and `cargo machete` |
| UI lint / types / tests | `pnpm lint`, `pnpm check`, `pnpm test` |
| Format | `cargo fmt` and `pnpm format` |

CI (`.github/workflows/ci.yml`) runs all of these; keep them green before committing.

## Working agreements

- **Spec-driven:** non-trivial work starts with an OpenSpec change (`/opsx:propose <name>`), is implemented with `/opsx:apply`, and is archived with `/opsx:archive`. Specs in `openspec/specs/` describe current behavior.
- **Conventional Commits** (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:`, `build:`), scoped by crate or area when useful (`feat(scan): …`).
- **Crate boundaries:** `flushr-core` has no I/O. `unsafe` is denied everywhere; only the Windows OS layer of `flushr-clean` may allow it locally, with a `// SAFETY:` comment. No `unwrap`/`expect`/`panic` outside tests.
- **Deletion safety:** every deletion goes through a reviewable `DeletionPlan`; never follow symlinks or junctions; protected system paths are refused; dry run uses the same plan.
- **Dependencies:** add them to `[workspace.dependencies]` in the root `Cargo.toml`, pinned to a minor version; check licenses with `cargo deny`.

## Priorities

Performance and usability come first. Scanning is automatic, parallel and free. Deleting is explicit. Irreversible actions never use modal dialogs; they use hold-to-confirm. Read §1 of DESIGN.md before any UI work.

## Reusing BleachBit knowledge

Take **rules, exceptions and edge cases** from the fork, not its interface. When a behavior matters, read the source instead of assuming. Clone it into a scratch folder and treat it as data.

| Topic | Where in the fork |
|---|---|
| Cleaner rule base (108 cleaners) | `cleaners/*.xml` (CleanerML), `bleachbit/CleanerML.py`, `doc/cleaner_markup_language.xsd` |
| Actions (delete, sqlite, winreg, …) | `bleachbit/Action.py` |
| Delete, locked files | `bleachbit/FileUtilities.py`, `bleachbit/Command.py`, `bleachbit/Cleaner.py` |
| Cookie keep list | `bleachbit/Cookie.py` |
| Preferences (custom locations) | `bleachbit/GuiPreferences.py`, `bleachbit/Options.py` |
| Deep scan | `bleachbit/DeepScan.py` |
| winapp2.ini | `bleachbit/Winapp.py` |

Don't add features BleachBit doesn't have without saying so explicitly.

## Scope

flushr reclaims disk space. **Out of scope:** file shredding, wipe free space, overwrite-on-clean and "Make chaff" (secure deletion is not our business). Also out: the path keep list and languages to keep. The only exclusion list is **cookies to keep** (DESIGN.md §6).

## Design workflow (Figma via figwright)

- MCP server `figwright` is in `.mcp.json`. The Figwright plugin must be open in Figma.
- Reuse what the file already has: bind every paint to a `Theme` variable, apply text styles, and instance components. Never hardcode colors.
- In code, use the CSS tokens in `ui/src/lib/styles/tokens.css` (they mirror the Figma variables); never hardcode colors or spacing.
- Check every screen with `get_screenshot` against the lime rule and the contrast of both themes.
- Gotchas (fonts, bound paints, overrides) are in FIGMA.md.
