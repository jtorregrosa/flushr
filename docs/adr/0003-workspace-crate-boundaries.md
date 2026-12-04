# 0003. Workspace with an I/O-free core

- Status: Accepted
- Date: 2026-12-04

## Context

A cleaner's riskiest code is the code that decides what to delete. It should be testable without touching a disk, and the code that does touch a disk should be small and easy to audit.

## Decision

A Cargo workspace with one crate per responsibility (see [architecture.md](../architecture.md)): `flushr-core` (domain, no I/O), rule parsers, `flushr-scan` (read-only), `flushr-clean` (the only crate that deletes, the only one allowed `unsafe`), `flushr-settings`, and two hosts, `flushr-app` and `flushr-cli`. Workspace-wide lints deny `unsafe`, and warn on `unwrap`/`expect`/`panic` (CI fails on warnings).

## Consequences

- Deletion decisions are pure functions over a `DeletionPlan`, covered by unit and property tests.
- The CLI reuses the engine and doubles as a debugging tool.
- More crates mean more `Cargo.toml` files; shared versions live in `[workspace.dependencies]`.
- `flushr-app` is excluded from `default-members` so `cargo test` stays fast without building Tauri; CI builds it explicitly.
