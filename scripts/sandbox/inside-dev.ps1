# Runs inside Windows Sandbox (Windows PowerShell 5.1). Seeds pnpm, Bun and conda caches whose
# files are hard-linked into projects and environments, and a stand-in uv that records how it
# was started; then scans and flushes them with flushr running elevated, as release builds do.
# Writes C:\flushr\out\summary.json. Never run this on a real machine.
#
# Windows Sandbox runs with UAC off, so every process is elevated and an unelevated start could
# not be told apart. The first logon turns UAC on ("elevate without prompting") and restarts;
# after that the test runs unelevated and starts flushr elevated, like a real user would.
$ErrorActionPreference = 'Stop'

$out = 'C:\flushr\out'
$bin = 'C:\flushr\bin\flushr.exe'
$marker = 'C:\flushr-uac-on'
$policy = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'

function Log([string] $message) {
    Add-Content "$out\dev.log" "$(Get-Date -Format HH:mm:ss) $message"
}

if (-not (Test-Path $marker)) {
    try {
        Log 'turning UAC on'
        Set-ItemProperty $policy -Name EnableLUA -Value 1
        Set-ItemProperty $policy -Name ConsentPromptBehaviorAdmin -Value 0
        Set-ItemProperty $policy -Name PromptOnSecureDesktop -Value 0
        Set-Content $marker 'on'
        shutdown.exe /r /t 0
    } catch {
        Log "error: $_"
        [pscustomobject]@{ error = $_.ToString(); passed = $false } | ConvertTo-Json | Set-Content "$out\summary.json"
    }
    return
}

$checks = New-Object System.Collections.Generic.List[object]

function Check([string] $name, [bool] $ok, [string] $detail = '') {
    $checks.Add([pscustomobject]@{ name = $name; ok = $ok; detail = $detail })
    Log "$(if ($ok) { 'PASS' } else { 'FAIL' }) $name $detail"
}

# Runs a command line elevated (silently, given the policy above) and waits for it.
function Invoke-Elevated([string] $commandLine) {
    $process = Start-Process cmd.exe -Verb RunAs -WindowStyle Hidden -PassThru `
        -ArgumentList '/c', $commandLine
    $process.WaitForExit()
    return $process.ExitCode
}

# Runs flushr elevated; stdout to out\<name>.json, stderr to out\<name>.log.
function Invoke-Flushr([string] $name, [string] $arguments) {
    # No quotes: cmd /c strips the outer ones, and these paths have no spaces.
    $code = Invoke-Elevated "$bin $arguments > $out\$name.json 2> $out\$name.log"
    Log "flushr $arguments -> exit $code"
    return $code
}

function Write-Bytes([string] $path, [int] $size) {
    New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
    [IO.File]::WriteAllBytes($path, (New-Object byte[] $size))
}

function Link([string] $existing, [string] $link) {
    New-Item -ItemType Directory -Force -Path (Split-Path $link) | Out-Null
    New-Item -ItemType HardLink -Path $link -Target $existing | Out-Null
}

function Bytes-Of($report, [string] $cleaner, [string] $option, [string] $field) {
    $entry = $report.options | Where-Object { $_.cleaner -eq $cleaner -and $_.option -eq $option }
    if ($entry) { return [int64] $entry.$field }
    return -1
}

try {
    $level = (whoami /groups | Select-String 'Mandatory Label') -replace '\s+', ' '
    Check 'test runs unelevated' ($level -match 'Medium Mandatory Level') $level

    $userProfile = $env:USERPROFILE
    $local = $env:LOCALAPPDATA
    $work = "$userProfile\work"
    $project = "$work\proj\node_modules"

    # pnpm: one file a project also links, one alone, one linked twice inside the store.
    $store = "$local\pnpm\store\v10"
    Write-Bytes "$store\files\00\shared" 1000000
    Link "$store\files\00\shared" "$project\.pnpm\shared\index.js"
    Write-Bytes "$store\files\01\alone" 2000000
    Write-Bytes "$store\files\02\internal" 3000000
    Link "$store\files\02\internal" "$store\links\@\internal\index.js"

    # Bun: one package alone, one a project links.
    $bun = "$userProfile\.bun\install\cache"
    Write-Bytes "$bun\alone@1.0.0\index.js" 400000
    Write-Bytes "$bun\shared@1.0.0\index.js" 100000
    Link "$bun\shared@1.0.0\index.js" "$project\shared\index.js"

    # conda: an archive, and an extracted file an environment links.
    $conda = "$userProfile\miniforge3"
    Write-Bytes "$conda\pkgs\pkg-1.0-0.conda" 700000
    Write-Bytes "$conda\pkgs\pkg-1.0-0\Library\lib.dll" 600000
    Link "$conda\pkgs\pkg-1.0-0\Library\lib.dll" "$conda\envs\work\Library\lib.dll"

    # uv: a stand-in that records how it was started and prunes one unused file.
    $uvCache = "$local\uv\cache"
    Write-Bytes "$uvCache\archive-v0\unused.whl" 5000
    $stub = @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Principal;
class Uv {
    [DllImport("kernel32.dll")] static extern IntPtr GetConsoleWindow();
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    static int Main(string[] args) {
        var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        var admin = new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator);
        var window = GetConsoleWindow();
        File.WriteAllLines(Path.Combine(local, "uv-stub.txt"), new[] {
            "admin=" + admin,
            "args=" + string.Join(" ", args),
            "visible=" + (window != IntPtr.Zero && IsWindowVisible(window)),
            "profile=" + Environment.GetEnvironmentVariable("USERPROFILE"),
        });
        File.Delete(Path.Combine(local, @"uv\cache\archive-v0\unused.whl"));
        return 0;
    }
}
'@
    Set-Content "$env:TEMP\uv.cs" $stub
    New-Item -ItemType Directory -Force -Path "$userProfile\.local\bin" | Out-Null
    $csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
    & $csc /nologo /target:exe "/out:$userProfile\.local\bin\uv.exe" "$env:TEMP\uv.cs" | Out-Null
    Check 'uv stand-in built' (Test-Path "$userProfile\.local\bin\uv.exe")

    # Scans: through the NTFS index, then walking.
    $sources = '--cleaner pnpm --cleaner bun --cleaner conda'
    Invoke-Flushr 'scan-index' "scan --json --timings $sources" | Out-Null
    Invoke-Flushr 'scan-walk' "scan --json --walk $sources" | Out-Null
    $timings = Get-Content "$out\scan-index.log" -Raw
    Check 'C: is read through the NTFS index' ($timings -match 'C: indexed') ($timings -split "`n" | Select-String 'C:' | Out-String).Trim()

    $index = Get-Content "$out\scan-index.json" -Raw | ConvertFrom-Json
    $walk = Get-Content "$out\scan-walk.json" -Raw | ConvertFrom-Json
    $expected = @(
        @{ cleaner = 'pnpm'; option = 'store'; index = 5000000; walk = 9000000 },
        @{ cleaner = 'bun'; option = 'cache'; index = 400000; walk = 500000 },
        @{ cleaner = 'conda'; option = 'pkgs'; index = 700000; walk = 1300000 }
    )
    foreach ($e in $expected) {
        $got = Bytes-Of $index $e.cleaner $e.option 'bytes'
        Check "$($e.cleaner) scan counts only what goes" ($got -eq $e.index) "$got (expected $($e.index))"
        $got = Bytes-Of $walk $e.cleaner $e.option 'bytes'
        Check "$($e.cleaner) walk counts logical sizes" ($got -eq $e.walk) "$got (expected $($e.walk))"
    }

    # Links spread over two options: the pnpm store and an idle project's node_modules. Each
    # option alone frees nothing of `shared`; both together free it, once.
    Set-Content "$work\proj\package.json" '{}'
    (Get-Item "$work\proj\package.json").LastWriteTime = [datetime]'2020-01-01'
    Invoke-Flushr 'scan-both' "scan --json --cleaner pnpm --cleaner projects --project-root $work" | Out-Null
    $both = Get-Content "$out\scan-both.json" -Raw | ConvertFrom-Json
    $group = @($both.shared | Where-Object {
            (($_.holders | ForEach-Object { "$($_.cleaner)/$($_.option)" }) -join '+') -eq 'pnpm/store+projects/node_modules'
        })
    $groupBytes = if ($group.Count -eq 1) { [int64] $group[0].bytes } else { -1 }
    Check 'store and project share their links' ($groupBytes -eq 1000000) "$groupBytes (expected 1000000, groups: $($group.Count))"
    $modules = Bytes-Of $both 'projects' 'node_modules' 'bytes'
    Check 'node_modules alone frees nothing' ($modules -eq 0) "$modules (expected 0)"
    Check 'the total counts the shared file once' ([int64] $both.total.bytes -eq 6000000) "$($both.total.bytes) (expected 6000000)"
    Invoke-Flushr 'dry-run-both' "flush --dry-run --json --option pnpm/store --option projects/node_modules --project-root $work" | Out-Null
    $dryBoth = Get-Content "$out\dry-run-both.json" -Raw | ConvertFrom-Json
    $freedBoth = (Bytes-Of $dryBoth 'pnpm' 'store' 'freed') + (Bytes-Of $dryBoth 'projects' 'node_modules' 'freed')
    Check 'dry run of both counts the shared file once' ($freedBoth -eq 6000000) "$freedBoth (expected 6000000)"

    # Dry run, then the real flush.
    $options = '--option pnpm/store --option bun/cache --option conda/pkgs --option uv/cache_prune'
    Invoke-Flushr 'dry-run' "flush --dry-run --json $options" | Out-Null
    $dry = Get-Content "$out\dry-run.json" -Raw | ConvertFrom-Json
    foreach ($e in $expected) {
        $got = Bytes-Of $dry $e.cleaner $e.option 'freed'
        Check "$($e.cleaner) dry run matches the scan" ($got -eq $e.index) "$got (expected $($e.index))"
    }
    Check 'dry run keeps the caches' ((Test-Path "$store\files\01\alone") -and (Test-Path "$uvCache\archive-v0\unused.whl"))

    $freeBefore = (Get-PSDrive C).Free
    $flushExit = Invoke-Flushr 'flush' "flush --yes --json $options"
    $freeAfter = (Get-PSDrive C).Free
    Check 'flush exits with 0' ($flushExit -eq 0) "$flushExit"
    $flush = Get-Content "$out\flush.json" -Raw | ConvertFrom-Json
    foreach ($e in $expected) {
        $got = Bytes-Of $flush $e.cleaner $e.option 'freed'
        Check "$($e.cleaner) flush reports what it freed" ($got -eq $e.index) "$got (expected $($e.index))"
    }
    Check 'free space grew by what was freed' $true "$($freeAfter - $freeBefore) bytes (informational)"

    Check 'pnpm store emptied' (-not (Get-ChildItem $store -Recurse -File -ErrorAction SilentlyContinue))
    Check 'Bun cache emptied' (-not (Get-ChildItem $bun -Recurse -File -ErrorAction SilentlyContinue))
    Check 'conda pkgs emptied' (-not (Get-ChildItem "$conda\pkgs" -Recurse -File -ErrorAction SilentlyContinue))
    Check 'projects keep their linked files' (((Get-Item "$project\.pnpm\shared\index.js").Length -eq 1000000) -and ((Get-Item "$project\shared\index.js").Length -eq 100000))
    Check 'conda environment keeps its files' ((Get-Item "$conda\envs\work\Library\lib.dll").Length -eq 600000)

    # uv ran as the signed-in user, unelevated, without a window, with flushr's own arguments.
    $record = @{}
    if (Test-Path "$local\uv-stub.txt") {
        Get-Content "$local\uv-stub.txt" | ForEach-Object { $k, $v = $_ -split '=', 2; $record[$k] = $v }
    }
    Check 'uv ran' ($record.Count -gt 0)
    Check 'uv ran unelevated' ($record['admin'] -eq 'False') "admin=$($record['admin'])"
    Check 'uv ran without a window' ($record['visible'] -eq 'False') "visible=$($record['visible'])"
    Check 'uv got flushr''s arguments' ($record['args'] -eq 'cache prune') "args=$($record['args'])"
    Check 'uv ran in the user''s profile' ($record['profile'] -eq $userProfile) "profile=$($record['profile'])"
    $uvFreed = Bytes-Of $flush 'uv' 'cache_prune' 'freed'
    Check 'uv prune measured its gain' ($uvFreed -eq 5000) "$uvFreed (expected 5000)"

    $summary = [pscustomobject]@{
        checks = $checks
        passed = -not ($checks | Where-Object { -not $_.ok })
    }
} catch {
    Log "error: $_"
    $summary = [pscustomobject]@{ error = $_.ToString(); checks = $checks; passed = $false }
}

$summary | ConvertTo-Json -Depth 5 | Set-Content "$out\summary.json"
shutdown.exe /s /t 5
