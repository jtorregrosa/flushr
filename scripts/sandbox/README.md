# Destructive tests in Windows Sandbox

Real flushes (not dry runs) are never run against a developer's own profile. They run in
[Windows Sandbox](https://learn.microsoft.com/windows/security/application-security/application-isolation/windows-sandbox/),
a disposable VM that is wiped when it closes.

One-time setup (admin PowerShell, then reboot; needs Windows Pro/Enterprise and virtualization on):

```powershell
Enable-WindowsOptionalFeature -Online -FeatureName Containers-DisposableClientVM -All
```

Run (the scripts land with the `flush-engine` change, together with `flushr flush`):

```powershell
cargo build --release -p flushr-cli
pwsh scripts/sandbox/run.ps1
```

`run.ps1` writes `flushr.wsb`, which maps `target/release` read-only into the sandbox and runs
`scripts/sandbox/inside.ps1`: it seeds known junk (temp files, a browser-like cache tree), runs
`flushr scan --json`, `flushr flush`, and a second scan, and writes the results to the mapped
`target/sandbox-out` folder for inspection.
