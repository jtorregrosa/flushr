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
