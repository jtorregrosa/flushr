# Contributing to flushr

Thanks for helping. flushr deletes files on people's machines, so the bar for correctness and safety is high. This guide keeps changes small, reviewable and specified.

## Workflow

1. **Find or open an issue.** Bugs and features are tracked as GitHub issues. Big pieces of work are labelled `type:change` and map to an OpenSpec change.
2. **Specify before coding.** Anything that changes behavior starts as an [OpenSpec](https://github.com/Fission-AI/OpenSpec) change in `openspec/changes/<name>/` (`proposal.md`, `specs/`, `design.md`, `tasks.md`). With an AI assistant: `/opsx:propose <name>`. Validate with `openspec validate <name> --strict`.
3. **Implement on a branch** named `<type>/<short-name>` (e.g. `feat/cleanerml-rules`), ticking tasks in `tasks.md` as you go.
4. **Open a pull request** using the template. CI must be green.
5. **Archive the change** once merged (`openspec archive <name>`), so `openspec/specs/` reflects current behavior.

Typo fixes, dependency bumps and pure refactors don't need an OpenSpec change.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary` in the imperative, lower case, no trailing period.

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
- Scopes: crate or area, e.g. `core`, `cleanerml`, `scan`, `clean`, `app`, `ui`, `cli`, `openspec`, `design`.
- Breaking changes: `feat(scan)!: …` plus a `BREAKING CHANGE:` footer.

## Local checks

Run what CI runs before pushing:

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace
cargo deny check
cargo machete
pnpm lint; pnpm check; pnpm test
```

If you changed a Tauri command or a type crossing IPC, regenerate the bindings with `cargo test -p flushr-app export_bindings` and commit `ui/src/lib/bindings.ts`. CI fails when it drifts.

## Code rules

- **Boundaries** are described in [docs/architecture.md](docs/architecture.md). `flushr-core` does no I/O; the UI never touches the file system directly.
- **No `unsafe`** outside the Windows OS layer in `flushr-clean`, and there only with a `// SAFETY:` comment explaining the invariant.
- **No panics in production paths:** no `unwrap`, `expect`, `panic!`, indexing that can fail. Return typed errors (`thiserror`) from libraries; `anyhow` only in binaries.
- **Deletion safety:** build a `DeletionPlan`, never follow symlinks or junctions, refuse protected system paths, and make dry run use the same plan.
- **Tests:** unit tests next to the code, `insta` snapshots for structured output, `proptest` for parsers and formatting. Every bug fix comes with a test that fails without it.
- **Dependencies:** add them once in `[workspace.dependencies]`; check they pass `cargo deny` (GPL-compatible licenses only).
- **UI:** Svelte 5 runes, TypeScript strict, design tokens from `ui/src/lib/styles/tokens.css`. Follow [DESIGN.md](docs/design/DESIGN.md): keyboard first, WCAG 2.2 AA contrast, targets of at least 24 px, no modal dialogs for confirmation.

## Language

Code, comments, docs, commits, issues and UI copy are in English.

## License

By contributing you agree that your contributions are licensed under GPL-3.0-or-later.
