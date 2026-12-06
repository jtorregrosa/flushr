# Architecture decision records

Short records of decisions that are expensive to reverse. Format: [MADR](https://adr.github.io/madr/)-lite (context, decision, consequences). Add a new file `NNNN-title.md`; never rewrite an accepted record, supersede it.

| # | Decision | Status |
|---|---|---|
| [0001](0001-rust-tauri-svelte.md) | Rust engine, Tauri 2 + Svelte 5 UI | Accepted |
| [0002](0002-windows-only.md) | Windows only | Accepted |
| [0003](0003-workspace-crate-boundaries.md) | Workspace with an I/O-free core | Accepted |
| [0004](0004-cleanerml-and-winapp2.md) | Embed CleanerML; add winapp2.ini | Accepted |
| [0005](0005-typed-ipc-tauri-specta.md) | Typed IPC with tauri-specta | Accepted |
| [0006](0006-spec-driven-development.md) | Spec-driven development with OpenSpec | Accepted |
| [0007](0007-gpl-3-or-later.md) | GPL-3.0-or-later | Accepted |
| [0008](0008-elevate-on-demand.md) | Run unelevated; restart as administrator on demand | Superseded by 0010 |
| [0009](0009-distribution.md) | Draft releases, signed updates, unsigned installer for 0.1.0 | Accepted |
| [0010](0010-always-elevated.md) | Run as administrator in release builds | Accepted |
| [0011](0011-other-tools-through-their-apis.md) | Reach other tools through their APIs, not by running their programs | Superseded by 0012 |
| [0012](0012-other-tools-programs-under-guardrails.md) | Prefer other tools' APIs; run their programs under fixed guardrails | Accepted |
