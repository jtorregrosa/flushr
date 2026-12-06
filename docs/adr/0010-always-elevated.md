# 0010. Run as administrator in release builds

- Status: Accepted
- Date: 2026-12-05
- Supersedes: [0008](0008-elevate-on-demand.md)

## Context

ADR 0008 started flushr unelevated and offered *Restart as administrator* for the sources that need it. Since then, scanning has become bound by opening folders one at a time (the owner's profile alone has 442 k folders). Reading the NTFS master file table lists a whole volume far faster. On the owner's machine, all 3.96 M records of C: took 2.9 s, while walking the profile took ~8 s. Every way of reading it needs an elevated process: `FSCTL_GET_NTFS_FILE_RECORD`, `FSCTL_ENUM_USN_DATA`, or raw volume reads. WizTree and Everything have the same constraint. Everything works around it with a privileged service, which ADR 0008 rejected as attack surface.

## Decision

The **release** executable declares `requireAdministrator` in its application manifest, so Windows asks for consent at every start and flushr always runs elevated. `crates/flushr-app/build.rs` embeds that manifest only when Cargo builds with the `release` profile.

Development and test builds keep Tauri's default manifest. `pnpm dev`, `cargo test` and the browser tests therefore run unelevated, and the scanner walks folders as before. The admin notice and *Restart as administrator* from ADR 0008 remain and only show in those builds.

## Consequences

- Scans can index NTFS volumes (OpenSpec change `mft-index`). The system sources that need administrator rights (system temp, Windows Update cache) are always readable and deletable in release builds.
- There is a consent prompt at every start. Starting flushr with `CreateProcess` from an unelevated process fails with `ERROR_ELEVATION_REQUIRED`, while Explorer, the Start menu and `ShellExecute` prompt for consent.
- Verified in Windows Sandbox on 2026-12-05 (OpenSpec change `elevated-launch`): the installer's *Run flushr* box, the Start menu and desktop shortcuts start flushr elevated after the consent prompt, and the updater's relaunch starts it elevated without a second prompt. The stock Tauri NSIS template is enough, because `nsis_tauri_utils::RunAsUser` uses `ShellExecuteW` when the installer is unelevated and falls back to it on error 740 when it is elevated. Re-run `pwsh scripts/sandbox/elevation.ps1` after a Tauri CLI upgrade and before each release.
- On a standard account, the process runs as the consenting administrator, so its own `%AppData%`, `%Temp%` and `HKCU` are that administrator's. Rules therefore resolve against the user signed in to the session instead: their profile folders and hive are read from the registry (OpenSpec change `interactive-user-profile`, 2026-12-06). flushr's own settings stay in the process account's app data. This replaces the different-account notice ADR 0008 planned, which was never built.
- A mistake has more reach in an elevated process. The deletion rules do not change: the reviewable plan, the protected-path denylist, re-validation before every deletion, and never following links.
- Bugs that only show elevated are covered by ignored tests run from an elevated shell (`cargo test -p flushr-clean --test ntfs -- --ignored`).
