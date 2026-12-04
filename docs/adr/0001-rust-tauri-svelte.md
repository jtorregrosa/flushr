# 0001. Rust engine, Tauri 2 + Svelte 5 UI

- Status: Accepted
- Date: 2026-12-04

## Context

flushr replaces a Python/GTK fork of BleachBit. Priorities are scan speed, a precise custom design system (Sluice: condensed variable fonts, hatch patterns, rolling counters, hold-to-confirm) and accessibility. Options considered for the UI: Slint (stable, native, good accessibility), Tauri 2 (stable, web UI in WebView2), and egui/iced/Dioxus/GPUI (pre-1.0; iced has no screen-reader support).

## Decision

- Engine in Rust (parallel scanning with `rayon`/`jwalk`, no GC pauses, single binary).
- UI with **Tauri 2** and **Svelte 5** (runes) + TypeScript + Vite.

## Consequences

- The design system maps directly to CSS (variables, `font-variation-settings`, pattern fills), and web accessibility tooling applies.
- Depends on WebView2 (preinstalled on Windows 10/11; the installer bootstraps it otherwise).
- Two toolchains (cargo, pnpm) and an IPC boundary to keep typed (see 0005).
- The webview is an attack surface: strict CSP, minimal capabilities, no remote content.
