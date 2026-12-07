## Why

The *SKIPPED* notice for a source whose application is running is a snapshot taken when the scan ends. After the owner closes Chrome the notice stays until the next scan, so flushr looks as if it will still leave Chrome alone. The flush already checks the running applications again right before acting, so the notice is the only stale part.

## What Changes

- The Clean view checks the running applications again, without rescanning, when the flushr window gets the focus back and every 3 seconds while it is ready and visible.
- A notice whose application has closed disappears; one for an application started since the scan appears.
- New `refresh_running` command: it detects the running applications, stores them, and returns the new view only when they changed.
- No new behavior beyond BleachBit: BleachBit checks running applications at clean time; this only keeps flushr's notice in step with the check the flush already makes.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `clean-view`: the running-application notices follow the applications that run now, not the ones that ran when the scan ended.

## Impact

- `crates/flushr-app`: `state.rs` (store a fresh running set), `commands.rs` (new command, registered with tauri-specta), regenerated `ui/src/lib/bindings.ts`.
- `ui/`: the API layer (`types.ts`, `tauri.ts`, `demo.ts`), the view store and `App.svelte` (focus listener and interval).
- No change to scanning or flushing.
