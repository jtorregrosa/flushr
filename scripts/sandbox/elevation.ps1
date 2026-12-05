# Builds the installer and checks, inside Windows Sandbox, that the always-elevated release build
# starts from the installer, the updater relaunch and its shortcuts (ADR 0010).
# Usage: pwsh scripts/sandbox/elevation.ps1 [-NoBuild] [-TimeoutMinutes 15]
[CmdletBinding()]
param(
    [switch] $NoBuild,
    [int] $TimeoutMinutes = 15
)
$ErrorActionPreference = 'Stop'

$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$stage = Join-Path $root 'target\sandbox-elevation'
$binDir = Join-Path $stage 'bin'
$outDir = Join-Path $stage 'out'
$wsb = Join-Path $stage 'flushr-elevation.wsb'

if (-not (Get-Command WindowsSandbox.exe -ErrorAction SilentlyContinue)) {
    throw 'Windows Sandbox is not enabled. See scripts/sandbox/README.md.'
}
if (Get-Process WindowsSandbox, WindowsSandboxClient, WindowsSandboxRemoteSession -ErrorAction SilentlyContinue) {
    throw 'A Windows Sandbox is already running; close it first (only one can run at a time).'
}

if (-not $NoBuild) {
    pnpm build
    if ($LASTEXITCODE -ne 0) { throw 'pnpm build failed' }
}
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$setup = Get-ChildItem (Join-Path $target 'release\bundle\nsis') -Filter '*-setup.exe' |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $setup) { throw "No installer in $target\release\bundle\nsis; run without -NoBuild." }

Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $binDir, $outDir | Out-Null
Copy-Item $setup.FullName $binDir

@"
<Configuration>
  <Networking>Disable</Networking>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>$binDir</HostFolder>
      <SandboxFolder>C:\flushr\bin</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
    <MappedFolder>
      <HostFolder>$PSScriptRoot</HostFolder>
      <SandboxFolder>C:\flushr\scripts</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
    <MappedFolder>
      <HostFolder>$outDir</HostFolder>
      <SandboxFolder>C:\flushr\out</SandboxFolder>
      <ReadOnly>false</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand>
    <Command>powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\flushr\scripts\inside-elevation.ps1</Command>
  </LogonCommand>
</Configuration>
"@ | Set-Content -Path $wsb -Encoding utf8

Write-Host "Testing $($setup.Name) in Windows Sandbox ($wsb)..."
Start-Process -FilePath $wsb

$summary = Join-Path $outDir 'summary.json'
$deadline = (Get-Date).AddMinutes($TimeoutMinutes)
while (-not (Test-Path $summary)) {
    if ((Get-Date) -gt $deadline) { throw "No summary after $TimeoutMinutes minutes; see $outDir." }
    Start-Sleep -Seconds 5
}
Start-Sleep -Seconds 1

$result = Get-Content $summary -Raw | ConvertFrom-Json
$result.checks | Format-Table name, ok, detail -AutoSize | Out-String -Width 200 | Write-Host
if ($result.error) { Write-Host "Error inside the sandbox: $($result.error)" }
Write-Host "Results and screenshots: $outDir"
if (-not $result.passed) { exit 1 }
