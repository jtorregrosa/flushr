<#
.SYNOPSIS
    Regenerate the app icons in crates/flushr-app/icons/ from the brand SVGs.

.DESCRIPTION
    Renders docs/design/brand/icon.svg with `tauri icon` for the large sizes and the
    hand-fitted icon-16/24/32.svg at their own size, so the small frames stay on the
    pixel grid instead of being scaled down. Writes icon.ico with PNG frames
    16, 24, 32 (hand-fitted) and 48, 64, 256 (from icon.svg), then replaces the icons
    tauri.conf.json lists, plus icon.png. Review the git diff afterwards.

.EXAMPLE
    pwsh scripts/brand-icons.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$brand = Join-Path $root 'docs/design/brand'
$target = Join-Path $root 'crates/flushr-app/icons'
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("flushr-icons-" + [guid]::NewGuid())

function Invoke-TauriIcon([string] $Svg, [int[]] $Sizes, [string] $Out) {
    $sizeArgs = foreach ($s in $Sizes) { '-p'; "$s" }
    & pnpm --dir (Join-Path $root 'ui') --silent tauri icon $Svg -o $Out @sizeArgs | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "tauri icon failed for $Svg" }
}

# ICO with PNG-compressed frames: ICONDIR, one ICONDIRENTRY per frame, then the PNG bytes.
function Write-Ico([string] $Path, [string[]] $Pngs) {
    $frames = foreach ($p in $Pngs) { , [System.IO.File]::ReadAllBytes($p) }
    $stream = [System.IO.MemoryStream]::new()
    $w = [System.IO.BinaryWriter]::new($stream)
    $w.Write([uint16] 0); $w.Write([uint16] 1); $w.Write([uint16] $frames.Count)
    $offset = 6 + 16 * $frames.Count
    foreach ($png in $frames) {
        # PNG IHDR width and height are big-endian at bytes 16..23.
        $width = ([int] $png[16] -shl 24) -bor ([int] $png[17] -shl 16) -bor ([int] $png[18] -shl 8) -bor [int] $png[19]
        $height = ([int] $png[20] -shl 24) -bor ([int] $png[21] -shl 16) -bor ([int] $png[22] -shl 8) -bor [int] $png[23]
        if ($width -gt 256 -or $height -gt 256) { throw "ICO frames are at most 256 px, got ${width}x${height}" }
        $w.Write([byte] ($width % 256)); $w.Write([byte] ($height % 256))
        $w.Write([byte] 0); $w.Write([byte] 0)
        $w.Write([uint16] 1); $w.Write([uint16] 32)
        $w.Write([uint32] $png.Length); $w.Write([uint32] $offset)
        $offset += $png.Length
    }
    foreach ($png in $frames) { $w.Write($png) }
    $w.Flush()
    [System.IO.File]::WriteAllBytes($Path, $stream.ToArray())
    $w.Dispose()
}

New-Item -ItemType Directory -Path $work | Out-Null
try {
    Invoke-TauriIcon (Join-Path $brand 'icon.svg') @(48, 64, 128, 256, 512) (Join-Path $work 'large')
    foreach ($s in 16, 24, 32) {
        Invoke-TauriIcon (Join-Path $brand "icon-$s.svg") @($s) (Join-Path $work "small-$s")
    }

    $large = Join-Path $work 'large'
    $small = { param($s) Join-Path $work "small-$s/${s}x${s}.png" }

    Write-Ico (Join-Path $work 'icon.ico') @(
        (& $small 16), (& $small 24), (& $small 32),
        (Join-Path $large '48x48.png'), (Join-Path $large '64x64.png'), (Join-Path $large '256x256.png')
    )

    $outputs = [ordered]@{
        '32x32.png'      = (& $small 32)
        '128x128.png'    = (Join-Path $large '128x128.png')
        '128x128@2x.png' = (Join-Path $large '256x256.png')
        'icon.png'       = (Join-Path $large '512x512.png')
        'icon.ico'       = (Join-Path $work 'icon.ico')
    }
    foreach ($name in $outputs.Keys) {
        Copy-Item -LiteralPath $outputs[$name] -Destination (Join-Path $target $name) -Force
    }
    Remove-Item -LiteralPath (Join-Path $target 'source.png') -ErrorAction SilentlyContinue

    Write-Host "Wrote $($outputs.Count) icons to $target"
}
finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
