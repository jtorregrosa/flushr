# Destructive tests in Windows Sandbox

Real flushes (not dry runs) are never run against a developer's own profile. They run in
[Windows Sandbox](https://learn.microsoft.com/windows/security/application-security/application-isolation/windows-sandbox/),
a disposable VM that is wiped when it closes.

One-time setup (admin PowerShell, then reboot; needs Windows Pro/Enterprise and virtualization on):

```powershell
Enable-WindowsOptionalFeature -Online -FeatureName Containers-DisposableClientVM -All
```

Run:

```powershell
pwsh scripts/sandbox/run.ps1            # builds flushr in release first
pwsh scripts/sandbox/run.ps1 -NoBuild   # reuse target/release/flushr.exe
```

`run.ps1` copies `flushr.exe` to `target/sandbox/bin`, writes `target/sandbox/flushr.wsb`
(networking and clipboard off; the binary and these scripts mapped read-only, `target/sandbox/out`
writable) and starts the sandbox. At logon the sandbox runs `inside.ps1`, which:

1. seeds junk under `%Temp%\flushr-seed` (files, nested folders, a read-only file) and traps:
   a junction to `%UserProfile%\Precious`, a `.git` folder and a file held open without sharing;
2. runs `flushr scan`, `flushr flush --dry-run` and `flushr flush --yes` for the System source,
   then a second scan, saving each JSON report to `out/`;
3. checks that the junk is gone, the junction was removed without touching its target, the
   `.git` folder survived and the held-open file was skipped as in use;
4. writes `out/summary.json` and shuts the sandbox down.

`run.ps1` waits for the summary, prints the checks and exits with 1 if any failed.

## Elevated starts (ADR 0010)

Release builds require administrator rights. This scenario checks that every way of starting
the installed app still works:

```powershell
pwsh scripts/sandbox/elevation.ps1            # runs `pnpm build` first
pwsh scripts/sandbox/elevation.ps1 -NoBuild   # reuse the newest installer in target/release/bundle/nsis
```

It honours `CARGO_TARGET_DIR`. Windows Sandbox runs with UAC off, which would hide the failure
this looks for, so `inside-elevation.ps1` first turns UAC on ("elevate without prompting", so the
run is unattended) and restarts the sandbox. After the restart, as an unelevated user, it:

1. installs flushr by pressing Enter through the installer, leaving *Run flushr* checked;
2. checks that the app started elevated, and that `CreateProcess` fails with error 740;
3. opens the Start menu and desktop shortcuts through Explorer;
4. replays the updater's handoff: an elevated process starts the installer with
   `/P /UPDATE /R /ARGS`, as `tauri-plugin-updater` does, and the app must come back elevated;
5. turns the consent prompt back on and checks that the desktop shortcut shows it.

Results, a screenshot per installer page and `uac-prompt.png` land in `target/sandbox-elevation/out`.
If a sandbox closed abnormally, the next one sometimes fails to start; start the `.wsb` again.

## Developer sources, elevated

The pnpm, Bun, conda and uv sources depend on running elevated: sizes come from the NTFS index,
and uv is started as the signed-in user, unelevated (ADR 0012). This scenario checks both:

```powershell
pwsh scripts/sandbox/dev.ps1            # builds flushr in release first
pwsh scripts/sandbox/dev.ps1 -NoBuild   # reuse target/release/flushr.exe
```

Like the elevation scenario, `inside-dev.ps1` first turns UAC on and restarts, then, as an
unelevated user:

1. seeds a pnpm store, a Bun cache and a conda `pkgs` folder whose files are partly hard-linked
   into a project and an environment, and builds a stand-in `uv.exe` (with the .NET Framework
   compiler) that records how it was started and deletes one unused cache file;
2. starts flushr elevated to scan through the NTFS index and by walking, and checks that the
   index scan counts only what deleting frees while the walk counts logical sizes;
3. scans the pnpm store with an idle project whose `node_modules` links it, and checks that the
   shared file is reported once for the two options, in the total and in a dry run of both;
4. runs a dry run and a real flush of the four options and checks the freed bytes, that the
   caches are empty, and that the project and the environment keep their linked files;
5. checks that uv ran unelevated, without a window, with `cache prune`, in the user's profile,
   and that its gain was measured.

Results land in `target/sandbox-dev/out`.
