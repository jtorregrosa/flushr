# Tasks

## 1. Rust workspace

- [x] 1.1 Workspace `Cargo.toml` with shared package metadata, dependency catalog, lints and release profile
- [x] 1.2 `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `.editorconfig`, `.gitattributes`
- [x] 1.3 `deny.toml` (licenses, advisories, bans, sources)
- [x] 1.4 Stub crates: `flushr-cleanerml`, `flushr-winapp2`, `flushr-scan`, `flushr-clean`, `flushr-settings`

## 2. Core

- [x] 2.1 `ByteSize` and `Units` with IEC/SI formatting at three significant digits, rounding carry, saturating sum
- [x] 2.2 Unit tests and a property test for the formatter

## 3. Hosts

- [x] 3.1 `flushr-cli` binary with clap and tracing
- [x] 3.2 `flushr-app` Tauri host: single instance, window state, strict CSP, NSIS per-user bundle
- [x] 3.3 `tauri-specta` builder with `app_info`; bindings export on debug run and in a test
- [x] 3.4 Placeholder icon set

## 4. UI

- [x] 4.1 pnpm workspace, `ui/` Svelte 5 + Vite + TypeScript strict
- [x] 4.2 Design tokens, typography and focus styles from the design system (Paper/Ink)
- [x] 4.3 ESLint, Prettier, svelte-check, Vitest with `formatBytes` tests

## 5. Verification

- [x] 5.1 `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo nextest run --workspace`, `cargo machete`, `cargo deny check` all pass
- [x] 5.2 `pnpm lint`, `pnpm check`, `pnpm test`, `vite build` pass
