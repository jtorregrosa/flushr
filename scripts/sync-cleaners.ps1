<#
.SYNOPSIS
    Refresh the vendored CleanerML rules from the flushr fork.

.DESCRIPTION
    Downloads `cleaners/*.xml` from https://github.com/jtorregrosa/flushr-old at the given ref,
    replaces `crates/flushr-cleanerml/cleaners/` and rewrites its `UPSTREAM` file.
    Review the git diff and run `cargo insta test -p flushr-cleanerml` afterwards.

.PARAMETER Ref
    Commit SHA (preferred), tag or branch of jtorregrosa/flushr-old.

.EXAMPLE
    pwsh scripts/sync-cleaners.ps1 -Ref d6606acb0e389f1a2f036410a831c5989f8dfbcf
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^[A-Za-z0-9._/-]+$')]
    [string] $Ref
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repo = 'jtorregrosa/flushr-old'
$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root 'crates/flushr-cleanerml/cleaners'

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("flushr-sync-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
try {
    # Resolve the ref to a full commit and its date.
    $commitInfo = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/commits/$Ref" `
        -Headers @{ 'User-Agent' = 'flushr-sync'; 'Accept' = 'application/vnd.github+json' }
    $sha = $commitInfo.sha
    $date = ([datetime]$commitInfo.commit.committer.date).ToUniversalTime().ToString('yyyy-MM-dd')

    $zip = Join-Path $work 'src.zip'
    Invoke-WebRequest -Uri "https://codeload.github.com/$repo/zip/$sha" -OutFile $zip -UseBasicParsing
    $extract = Join-Path $work 'src'
    Expand-Archive -Path $zip -DestinationPath $extract

    $srcDir = Get-ChildItem -Path $extract -Directory | Select-Object -First 1
    $cleaners = Join-Path $srcDir.FullName 'cleaners'
    $files = @(Get-ChildItem -Path $cleaners -Filter '*.xml' -File)
    if ($files.Count -eq 0) { throw "No cleaners/*.xml found at $repo@$sha" }

    if (Test-Path $target) { Remove-Item -Recurse -Force $target }
    New-Item -ItemType Directory -Path $target | Out-Null
    foreach ($f in $files) { Copy-Item -Path $f.FullName -Destination $target }

    $upstream = @(
        "repository: https://github.com/$repo"
        "commit: $sha"
        "date: $date"
        "path: cleaners/*.xml"
        "license: GPL-3.0-or-later (BleachBit authors)"
    ) -join "`n"
    [System.IO.File]::WriteAllText((Join-Path $target 'UPSTREAM'), $upstream + "`n")

    Write-Host "Synced $($files.Count) cleaner files from $repo@$sha ($date)."
    Write-Host 'Next: review `git diff`, then run `cargo insta test -p flushr-cleanerml --review`.'
}
finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
