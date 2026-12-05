## Context

ADR 0010 gave release builds a `requireAdministrator` manifest. `CreateProcess` cannot start such an executable from an unelevated process (`ERROR_ELEVATION_REQUIRED`, 740); `ShellExecute` asks for consent instead. The installer and the updater start flushr through `nsis_tauri_utils::RunAsUser`, which is meant to start the app *unelevated*, so it was the obvious place for a silent failure.

## How each start works

| Start | Who starts flushr | Call | Result |
|---|---|---|---|
| Installer *Run flushr* (per-user installer, unelevated) | `RunMainBinary` → `nsis_tauri_utils::RunAsUser` | Unelevated caller: `ShellExecuteW("open")` | Consent prompt, flushr elevated |
| Updater relaunch | `tauri-plugin-updater` runs `ShellExecuteW("open", setup, "/P /UPDATE /R /ARGS")` from the elevated app and exits; the installer inherits elevation; `.onInstSuccess` → `RunAsUser` | Elevated caller: `CreateProcessWithTokenW` with Explorer's token fails with 740, then it falls back to `ShellExecuteW` | flushr elevated, no second prompt |
| Start menu / desktop shortcut | Explorer | `ShellExecute` | Consent prompt (the shortcut shows the shield overlay), flushr elevated |

`RunAsUser`'s fallback on 740 is what makes the updater path work. It lives in `nsis_tauri_utils` (bundled by the Tauri CLI, `crates/nsis-process` upstream), not in our code, so the sandbox check is the guard against it changing.

## Decisions

### Verify in Windows Sandbox with UAC turned on
- Windows Sandbox ships with `EnableLUA=0`: every process runs with a full administrator token and `CreateProcess` on a `requireAdministrator` executable just works. A naive test passes even when the real thing fails.
- The scenario's first logon sets `EnableLUA=1`, `ConsentPromptBehaviorAdmin=0` (elevate without prompting, so the run is unattended) and `PromptOnSecureDesktop=0`, then restarts the sandbox (24H2 keeps its state across a restart from inside). After the restart the logon command runs at Medium integrity with a split token, like a normal administrator account.
- `ConsentPromptBehaviorAdmin=0` changes only whether consent is asked, not the split token: `CreateProcess` still fails with 740 (checked). The last step sets it back to the default (5) and checks that opening the desktop shortcut brings up the consent prompt (screenshot `uac-prompt.png`).
- Elevation of the running app is read from its token (`TokenElevation`) by an elevated helper.

### Reproduce the updater's handoff instead of serving a real update
- A real update needs a signed artifact from the hard-coded GitHub endpoint, and the updater's HTTP client trusts only its bundled roots, so a local server cannot stand in for it.
- What the elevation change can break is the handoff after the download: the plugin's `ShellExecuteW` of the installer with `/P /UPDATE /R /ARGS` from an elevated process, and the installer's relaunch. The scenario runs exactly that call from an elevated process. Download and signature checks do not depend on elevation.

### No installer or updater change
All starts work with the stock Tauri NSIS template, so no `installerHooks` file is added. If a future Tauri CLI changes `RunAsUser`, the fix is an `NSIS_HOOK_PREFINISHPAGE` hook that points `MUI_FINISHPAGE_RUN_FUNCTION` at an `ExecShell "open"` launch, plus an `NSIS_HOOK_POSTINSTALL` hook that does the same for `/R`.

## Result (2026-12-05, flushr 0.1.0 release build, Tauri CLI 2.13, sandbox Windows 11 Enterprise 26100)

| Check | Result |
|---|---|
| UAC on, test unelevated (Medium) | pass |
| Installer finished, app installed per user | pass |
| Installer *Run flushr* starts flushr elevated | pass |
| `CreateProcess` from an unelevated process fails with 740 | pass (the hazard is real) |
| Start menu shortcut starts flushr elevated | pass |
| Desktop shortcut starts flushr elevated | pass |
| Updater relaunch (`/P /UPDATE /R /ARGS` from an elevated process) starts flushr elevated | pass, installer exit code 0 |
| Desktop shortcut shows the UAC prompt | pass |

## Risks

- The updater check reinstalls the same version rather than a newer one; the relaunch logic does not depend on the version.
- `RunAsUser` is outside our code. Re-run `pwsh scripts/sandbox/elevation.ps1` after bumping the Tauri CLI and before each release.
