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
| Regenerate app icons (from `docs/design/brand/`) | `pwsh scripts/brand-icons.ps1` |
| Dependency policy | `cargo deny check` and `cargo machete` |
| UI lint / types / tests | `pnpm lint`, `pnpm check`, `pnpm test` |
| Format | `cargo fmt` and `pnpm format` |

`pwsh scripts/ci.ps1` runs every gate locally (same as `.github/workflows/ci.yml`; `-Quick` skips `cargo deny` and the UI build). Keep it green before committing. **CI is local only:** the repository is private on a free plan, so the GitHub workflow runs only when started by hand (`workflow_dispatch`); never trigger it.

## Working agreements

- **Spec-driven:** non-trivial work starts with an OpenSpec change (`/opsx:propose <name>`), is implemented with `/opsx:apply`, and is archived with `/opsx:archive`. Specs in `openspec/specs/` describe current behavior.
- **Conventional Commits** (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:`, `build:`), scoped by crate or area when useful (`feat(scan): …`).
- **Crate boundaries:** `flushr-core` has no I/O. `unsafe` is denied everywhere; only the Windows OS layer of `flushr-clean` may allow it locally, with a `// SAFETY:` comment. No `unwrap`/`expect`/`panic` outside tests.
- **Deletion safety:** every deletion goes through a reviewable `DeletionPlan`; never follow symlinks or junctions; protected system paths are refused; dry run uses the same plan.
- **Destructive tests:** real deletions run only in temp dirs, fixtures, or Windows Sandbox (`scripts/sandbox/`). Against the developer's own machine: scans and dry runs only.
- **Dependencies:** add them to `[workspace.dependencies]` in the root `Cargo.toml`, pinned to a minor version; check licenses with `cargo deny`.

## Autonomous work (agreed with the owner, 2026-12-04)

- **Flow per OpenSpec change:** branch `change/<name>` → propose → apply → `pwsh scripts/ci.ps1` green locally → PR → merge (squash) without remote CI or review → archive the change → close its issue and move it to Done on the project board (https://github.com/users/jtorregrosa/projects/1). The owner reviews merged PRs afterwards.
- **Stop and ask before:** spending money, publishing anything (repo visibility, releases, announcements), or deleting real data. Everything else (including revisiting a design detail when implementation proves it wrong) is decided autonomously and recorded in the change's design.md or an ADR.

## Product decisions (2026-12-04)

| Topic | Decision |
|---|---|
| Deletion | Permanent delete (like BleachBit), not the Recycle Bin. Safety comes from dry run, the reviewable plan and hold-to-confirm. |
| App running | Skip the source and show a notice (`Close Chrome to flush`). flushr never kills processes. |
| Deep scan | Retired (2026-12-06, [spike](docs/spikes/developer-cleaners.md) §5b): BleachBit's `deepscan.xml` stays vendored but is not embedded; its developer options are the marker-checked Projects source, `Thumbs.db`, `.DS_Store` and Office crash temps are the *Leftover files* source (System, on by default, searched across the profile). Name-matched backups stay out; Vim swap files wait for `skip_open`. |
| Expert mode | Removed with the deep scan, its only tenant (no setting, catalog flag or CLI gate). Risky options rely on risk tags, safe defaults and hold-to-confirm, never on a global mode. |
| Developer projects | A Projects view entered from one row in Developer tools (drill-down like Settings, receipt and Flush stay visible), not a separate developer mode or tab. Other developer cleaners (tool caches, Docker, virtual disks) are ordinary source rows. |
| Unsupported CleanerML commands (`json`, `ini`, `office_registrymodifications`, …) | Implemented in `flush-engine`; until then those options show as unavailable. |
| Risk table and defaults | Built from CleanerML warnings and DESIGN.md §5; reviewed in the PR. |
| winapp2.ini | Not bundled; downloaded on demand from the official repo when the user turns it on. |
| Missing designs (option side panel, admin notice row) | Designed in Figma by the agent following the system, before the UI change that needs them. |
| Languages | English only in v1; all UI strings centralized for later translation. |
| Size units | IEC (default) shows KiB/MiB/GiB, SI shows kB/MB/GB (#15). |
| Admin rights | Release builds always run as administrator (`requireAdministrator`), so scans can read the NTFS master file table; dev builds stay unelevated (ADR 0010, supersedes 0008). |
| Signing | v0.1 unsigned; decide before v1.0 (costs money → ask). |
| Distribution | GitHub Releases + Tauri updater, semver. Repo public since 2026-12-09 (GitHub Actions only run for public repos on this account). First release is v0.1.1: the v0.1.0 tag points at a commit whose release workflow could not build, and no release was made from it. |
| Platform | Windows 10 22H2+ and Windows 11, x64 only. No telemetry; logs stay local. |
| Other tools (Docker, virtual disks, CLIs) | Documented API first (Docker Engine API on its named pipe, Virtual Disk API). Their programs may run when no API serves, under fixed guardrails: flushr-authored commands only, absolute paths from fixed locations (never `PATH`), no shell, no window, timeouts, JSON output when offered; per-user tools run as the signed-in user, unelevated (`os/program.rs`). flushr never starts or stops another tool (ADR 0012, supersedes 0011). |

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
