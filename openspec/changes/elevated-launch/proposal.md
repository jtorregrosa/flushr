## Why

Since `mft-index` (ADR 0010), release builds of flushr declare `requireAdministrator`. Windows refuses to start such an executable with `CreateProcess` from an unelevated process (`ERROR_ELEVATION_REQUIRED`, 740); only `ShellExecute` and the shell ask for consent. Three ways of starting flushr were never tried with that manifest:

1. the *Run flushr* box at the end of the per-user NSIS installer, which runs unelevated;
2. the relaunch after an in-app update (the updater starts the new installer, which starts flushr again);
3. the Start menu and desktop shortcuts.

If any of them fails silently, people who install or update flushr see nothing happen. This has to be known before v0.1.0.

## What Changes

- **A repeatable Windows Sandbox check** (`scripts/sandbox/elevation.ps1` and `inside-elevation.ps1`). Windows Sandbox runs with UAC off, which hides this failure, so the script turns UAC on and restarts the sandbox first, then installs the real installer as an unelevated user and checks that each of the three starts gives an elevated flushr.
- **The result is recorded** in ADR 0010 and in the `desktop-shell` spec as scenarios.
- No change to the installer or updater configuration is needed if the check passes (see design.md); if one fails, it is fixed here through an NSIS installer hook.

## Capabilities

### Modified Capabilities
- `desktop-shell`: the requirement *Release builds run as administrator* gains scenarios for the installer, the updater relaunch and the desktop shortcut.

## Impact

- `scripts/sandbox/`: new scenario and README section.
- `docs/adr/0010-always-elevated.md`: the open risk is replaced by the verified result.
- No Rust, UI or Tauri configuration changes.
