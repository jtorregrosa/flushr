# 0005. Typed IPC with tauri-specta

- Status: Accepted
- Date: 2026-12-04

## Context

Tauri commands are stringly typed by default (`invoke('name', args)`), so Rust and TypeScript drift silently.

## Decision

Use `tauri-specta` 2 (release candidate, pinned with `=`) with `specta-typescript` to generate `ui/src/lib/bindings.ts` from the Rust command and event signatures. The file is committed; a test (`export_bindings`) regenerates it and CI fails if it differs.

## Consequences

- The UI imports `commands.*` and typed events; renames break the TypeScript build instead of the running app.
- We depend on a pre-1.0 crate pinned exactly; upgrades are deliberate (Dependabot PRs plus CI).
- Types crossing IPC are view models defined in `flushr-app`, not core types, so the domain doesn't depend on `specta`.
