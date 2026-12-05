## 1. Sandbox scenario

- [x] 1.1 `scripts/sandbox/elevation.ps1`: build (or reuse) the installer, map it into a sandbox, wait for the summary
- [x] 1.2 `scripts/sandbox/inside-elevation.ps1`: turn UAC on and restart; install unelevated through every page; check the *Run flushr* start, `CreateProcess` 740, Start menu and desktop shortcuts, the updater relaunch and the consent prompt
- [x] 1.3 README section for the scenario

## 2. Verify

- [x] 2.1 Run the scenario on the release build; all checks pass (results in design.md)
- [x] 2.2 No installer hook needed; the fallback is documented in design.md

## 3. Record

- [x] 3.1 ADR 0010: replace the open risk with the verified result
- [x] 3.2 `desktop-shell` spec: scenarios for the installer, the updater relaunch and the desktop shortcut
- [x] 3.3 `pwsh scripts/ci.ps1` green
