# Proposal

## Why

flushr is being rebuilt in Rust as a Windows desktop app (Tauri 2 + Svelte), replacing the BleachBit fork (`jtorregrosa/flushr-old`). Before any feature work, the repository needs a workspace that enforces the agreed architecture, quality gates and security posture, so every later change starts from the same baseline and is reviewed against the same rules.

## What Changes

- Cargo workspace with one crate per concern: `flushr-core` (domain, no I/O), `flushr-cleanerml`, `flushr-winapp2`, `flushr-scan`, `flushr-clean` (the only crate allowed `unsafe`, for the Windows OS layer), `flushr-settings`, `flushr-cli`, `flushr-app` (Tauri host). Engine crates are empty stubs that name the change that will fill them.
- Shared lint policy (clippy pedantic, no `unwrap`/`expect`/`panic` outside tests, `unsafe` denied by default), pinned toolchain, rustfmt, cargo-deny (GPL-compatible licenses, advisories, no unknown sources).
- `flushr-core::ByteSize` with IEC and SI formatting at three significant digits; mirrored by a TypeScript display helper.
- Tauri 2 app shell: single instance, remembered window geometry, strict CSP, typed IPC generated with `tauri-specta` into `ui/src/lib/bindings.ts`, one `app_info` command.
- Svelte 5 + Vite UI (`ui/`) with design tokens, typography and focus styles from the Sluice design system (Paper/Ink themes), ESLint, Prettier, svelte-check and Vitest.
- `flushr` CLI binary skeleton (clap) with verbosity flags.
- Placeholder app icon and NSIS per-user installer configuration.

## Capabilities

### New Capabilities
- `byte-size-format`: how byte counts are shown to the user (IEC/SI units, precision, rounding).
- `desktop-shell`: process-level behavior of the desktop app (single instance, window geometry, content security, theme following the system).

### Modified Capabilities
- None.

## Impact

- New: `Cargo.toml`, `crates/*`, `ui/*`, `package.json`, `pnpm-workspace.yaml`, toolchain and lint config files.
- Dependencies: Tauri 2.13, tauri-specta 2.0.0-rc (pinned exact; release candidate accepted for typed IPC), Svelte 5, Vite 8.
- No runtime behavior beyond an empty window: cleaning arrives in later changes.
