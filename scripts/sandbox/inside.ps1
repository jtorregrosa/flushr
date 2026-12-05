# Runs inside Windows Sandbox (Windows PowerShell 5.1). Seeds known junk and a few traps,
# runs a dry run and a real flush of the System source (plus Chrome cache edits), checks what happened and writes
# C:\flushr\out\summary.json. Never run this on a real machine.
$ErrorActionPreference = 'Stop'

$bin = 'C:\flushr\bin\flushr.exe'
$out = 'C:\flushr\out'
$checks = New-Object System.Collections.Generic.List[object]

function Check([string] $name, [bool] $ok) {
    $checks.Add([pscustomobject]@{ name = $name; ok = $ok })
}

# Runs flushr, saves stdout to out\<name>.json and stderr to out\<name>.log, returns the exit code.
function Invoke-Flushr([string] $name, [string[]] $arguments) {
    $process = Start-Process -FilePath $bin -ArgumentList $arguments -NoNewWindow -Wait -PassThru `
        -RedirectStandardOutput "$out\$name.json" -RedirectStandardError "$out\$name.log"
    $code = $process.ExitCode
    Add-Content "$out\$name.log" "exit code: $code"
    if ($code -ne 0) { throw "flushr $($arguments -join ' ') exited with $code (see $name.log)" }
    return $code
}

function Write-Bytes([string] $path, [int] $size) {
    New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
    [IO.File]::WriteAllBytes($path, (New-Object byte[] $size))
}

try {
    $seed = Join-Path $env:TEMP 'flushr-seed'
    $precious = Join-Path $env:USERPROFILE 'Precious'

    # Junk that must go.
    Write-Bytes "$seed\a.tmp" 1000
    Write-Bytes "$seed\cache\b.dat" 2000
    Write-Bytes "$seed\cache\deep\c.dat" 3000
    Write-Bytes "$seed\readonly.tmp" 500
    Set-ItemProperty "$seed\readonly.tmp" -Name IsReadOnly -Value $true

    # Traps that must survive.
    Write-Bytes "$precious\keep.txt" 100
    cmd /c mklink /J "$seed\link" "$precious" | Out-Null
    Write-Bytes "$seed\repo\.git\config" 100
    Write-Bytes "$seed\held.tmp" 100
    $held = [IO.File]::Open("$seed\held.tmp", 'Open', 'Read', 'None')

    # Native facilities: a file in the Recycle Bin and text on the clipboard.
    Add-Type -AssemblyName Microsoft.VisualBasic
    Write-Bytes "$env:USERPROFILE\binned.txt" 4000
    [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile("$env:USERPROFILE\binned.txt", 'OnlyErrorDialogs', 'SendToRecycleBin')
    Set-Clipboard -Value 'flushr sandbox clipboard'
    $shell = New-Object -ComObject Shell.Application
    Check 'Recycle Bin seeded' ($shell.Namespace(10).Items().Count -ge 1)
    Check 'clipboard seeded' ([bool](Get-Clipboard))

    # App data edited in place: a fake Chrome profile whose Preferences hold cached hosts.
    $chrome = Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data'
    New-Item -ItemType Directory -Force -Path "$chrome\Default" | Out-Null
    $prefs = '{"net":{"http_server_properties":{"servers":[{"server":"https://example.com"}],"version":5}},"homepage":"https://flushr.test"}'
    [IO.File]::WriteAllText("$chrome\Default\Preferences", $prefs)

    $native = @('--option', 'system/recycle_bin', '--option', 'system/clipboard', '--option', 'google_chrome/cache')

    Invoke-Flushr 'scan-before' @('scan', '--json', '--cleaner', 'system') | Out-Null

    Invoke-Flushr 'dry-run' (@('flush', '--dry-run', '--cleaner', 'system', '--json') + $native) | Out-Null
    $dry = Get-Content "$out\dry-run.json" -Raw | ConvertFrom-Json
    Check 'dry run reports what it would free' ($dry.dryRun -and ($dry.options | Measure-Object -Property freed -Sum).Sum -ge 6500)
    Check 'dry run keeps every file' ((Test-Path "$seed\a.tmp") -and (Test-Path "$seed\cache\deep\c.dat"))
    Check 'dry run keeps the Recycle Bin and clipboard' (($shell.Namespace(10).Items().Count -ge 1) -and [bool](Get-Clipboard))
    Check 'dry run keeps Chrome Preferences' ((Get-Content "$chrome\Default\Preferences" -Raw) -eq $prefs)

    # A real flush exits with 1 when an item failed; the checks below judge the outcome.
    try { $flushExit = Invoke-Flushr 'flush' (@('flush', '--yes', '--cleaner', 'system', '--json') + $native) }
    catch { $flushExit = $_.ToString() }
    $held.Dispose()

    Check 'Recycle Bin emptied' ($shell.Namespace(10).Items().Count -eq 0)
    Check 'clipboard emptied' (-not [bool](Get-Clipboard))

    Check 'junk files deleted' (-not (Test-Path "$seed\a.tmp") -and -not (Test-Path "$seed\cache\deep\c.dat"))
    Check 'emptied folders deleted' (-not (Test-Path "$seed\cache"))
    Check 'read-only file deleted' (-not (Test-Path "$seed\readonly.tmp"))
    Check 'junction removed' (-not (Test-Path "$seed\link"))
    Check 'junction target intact' (Test-Path "$precious\keep.txt")
    Check '.git folder intact' (Test-Path "$seed\repo\.git\config")
    Check 'held-open file kept' (Test-Path "$seed\held.tmp")

    $edited = Get-Content "$chrome\Default\Preferences" -Raw | ConvertFrom-Json
    Check 'Chrome cached hosts removed' ($null -eq $edited.net.http_server_properties.servers)
    Check 'Chrome settings kept' (($edited.homepage -eq 'https://flushr.test') -and ($edited.net.http_server_properties.version -eq 5))
    Check 'no temporary edit files left' (-not (Get-ChildItem "$chrome\Default" -Filter '*.flushr-*.tmp'))

    $report = Get-Content "$out\flush.json" -Raw | ConvertFrom-Json
    $inUse = @($report.options | ForEach-Object { $_.skipped } | Where-Object { $_.reason.kind -eq 'inUse' })
    Check 'held-open file reported in use' ($inUse.Count -ge 1)

    Invoke-Flushr 'scan-after' @('scan', '--json', '--cleaner', 'system') | Out-Null

    $summary = [pscustomobject]@{
        flushExitCode = $flushExit
        freedBytes    = ($report.options | Measure-Object -Property freed -Sum).Sum
        refused       = @($report.refused).Count
        checks        = $checks
        passed        = -not ($checks | Where-Object { -not $_.ok })
    }
} catch {
    $summary = [pscustomobject]@{ error = $_.ToString(); checks = $checks; passed = $false }
}

$summary | ConvertTo-Json -Depth 5 | Set-Content "$out\summary.json"
shutdown.exe /s /t 5
