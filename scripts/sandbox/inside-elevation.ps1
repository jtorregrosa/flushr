# Runs inside Windows Sandbox (Windows PowerShell 5.1). Installs the release build of flushr,
# which requires administrator rights (ADR 0010), and checks every way it gets started:
# the installer's "Run flushr" box, the updater's relaunch and the shortcuts.
# Writes C:\flushr\out\summary.json. Never run this on a real machine.
#
# Windows Sandbox runs with UAC off, which would hide the very failure this looks for, so the
# first logon turns UAC on and restarts. "Elevate without prompting" keeps the run unattended
# while keeping the split token: unelevated processes still get ERROR_ELEVATION_REQUIRED from
# CreateProcess, exactly as on a normal machine. The last check turns the prompt back on.
$ErrorActionPreference = 'Stop'

$out = 'C:\flushr\out'
$marker = 'C:\flushr-uac-on'
$policy = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
$app = 'flushr-app'

function Log([string] $message) {
    Add-Content "$out\elevation.log" "$(Get-Date -Format HH:mm:ss) $message"
}

if (-not (Test-Path $marker)) {
    try {
        Log 'turning UAC on'
        Set-ItemProperty $policy -Name EnableLUA -Value 1
        Set-ItemProperty $policy -Name ConsentPromptBehaviorAdmin -Value 0
        Set-ItemProperty $policy -Name PromptOnSecureDesktop -Value 0
        Set-Content $marker 'on'
        Log 'restarting the sandbox'
        shutdown.exe /r /t 0
    } catch {
        Log "error: $_"
        [pscustomobject]@{ error = $_.ToString(); passed = $false } | ConvertTo-Json | Set-Content "$out\summary.json"
    }
    return
}

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$checks = New-Object System.Collections.Generic.List[object]

function Check([string] $name, [bool] $ok, [string] $detail = '') {
    $checks.Add([pscustomobject]@{ name = $name; ok = $ok; detail = $detail })
    Log "$(if ($ok) { 'PASS' } else { 'FAIL' }) $name $detail"
}

function Save-Screen([string] $name) {
    $bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bitmap = New-Object Drawing.Bitmap $bounds.Width, $bounds.Height
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($bounds.Location, [Drawing.Point]::Empty, $bounds.Size)
    $bitmap.Save("$out\$name.png", [Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $bitmap.Dispose()
}

# Runs a script block's text elevated (silently, given the policy above) and returns its output.
function Invoke-Elevated([string] $code) {
    $id = [guid]::NewGuid()
    $script = "$env:TEMP\flushr-elevated-$id.ps1"
    $result = "$env:TEMP\flushr-elevated-$id.txt"
    Set-Content $script "& { $code } *>&1 | Out-String | Set-Content '$result'"
    # Not -Wait: it also waits for every descendant, such as an app the script started.
    $process = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -PassThru `
        -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $script
    $process.WaitForExit()
    if (Test-Path $result) { return (Get-Content $result -Raw).Trim() }
    return ''
}

$elevationCheck = @'
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Elevation {
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr token, int cls, out int value, int length, out int returned);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    public static string Of(int pid) {
        IntPtr process = OpenProcess(0x1000, false, pid);
        if (process == IntPtr.Zero) return "unknown";
        IntPtr token;
        if (!OpenProcessToken(process, 8, out token)) { CloseHandle(process); return "unknown"; }
        int elevated, returned;
        bool ok = GetTokenInformation(token, 20, out elevated, 4, out returned);
        CloseHandle(token);
        CloseHandle(process);
        return ok ? (elevated != 0 ? "elevated" : "unelevated") : "unknown";
    }
}
"@
(Get-Process flushr-app -ErrorAction SilentlyContinue | ForEach-Object { [Elevation]::Of($_.Id) }) -join ','
'@

# Waits for flushr to be running and reports how it runs: 'elevated', 'unelevated' or 'not running'.
function Wait-App([int] $seconds = 20) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $deadline) {
        if (Get-Process $app -ErrorAction SilentlyContinue) {
            Start-Sleep -Seconds 3
            return (Invoke-Elevated $elevationCheck)
        }
        Start-Sleep -Milliseconds 500
    }
    return 'not running'
}

function Stop-App {
    if (Get-Process $app -ErrorAction SilentlyContinue) {
        Invoke-Elevated "Stop-Process -Name $app -Force" | Out-Null
        Start-Sleep -Seconds 2
    }
}

try {
    $setup = (Get-ChildItem 'C:\flushr\bin' -Filter '*-setup.exe' | Select-Object -First 1).FullName
    $exe = "$env:LOCALAPPDATA\flushr\$app.exe"
    $level = (whoami /groups | Select-String 'Mandatory Label') -replace '\s+', ' '
    Check 'UAC is on' ((Get-ItemProperty $policy).EnableLUA -eq 1)
    Check 'test runs unelevated' ($level -match 'Medium Mandatory Level') $level

    # 1. Interactive install, pressing Enter through every page; "Run flushr" is checked by default.
    $installer = Start-Process $setup -PassThru
    $shell = New-Object -ComObject WScript.Shell
    for ($page = 0; $page -lt 40 -and -not $installer.HasExited; $page++) {
        Start-Sleep -Seconds 2
        Save-Screen "installer-$page"
        if ($shell.AppActivate($installer.Id)) {
            Start-Sleep -Milliseconds 300
            $shell.SendKeys('{ENTER}')
        }
    }
    Check 'installer finished' $installer.HasExited
    Check 'app installed' (Test-Path $exe) $exe
    $state = Wait-App
    Check 'installer "Run flushr" starts flushr elevated' ($state -eq 'elevated') $state
    Save-Screen 'after-install'
    Stop-App

    # The root cause, for the record: CreateProcess cannot start it from an unelevated process.
    $info = New-Object Diagnostics.ProcessStartInfo $exe
    $info.UseShellExecute = $false
    try {
        [Diagnostics.Process]::Start($info) | Out-Null
        $code = 'started'
    } catch {
        $code = "$($_.Exception.InnerException.NativeErrorCode)"
    }
    Check 'CreateProcess from an unelevated process fails with 740' ($code -eq '740') $code
    Stop-App

    # 2. Shortcuts, opened the way Explorer and the Start menu open them (ShellExecute).
    $shortcuts = [ordered]@{
        'Start menu' = Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter 'flushr.lnk' |
            Select-Object -First 1 -ExpandProperty FullName
        'desktop'    = "$env:USERPROFILE\Desktop\flushr.lnk"
    }
    foreach ($entry in $shortcuts.GetEnumerator()) {
        $lnk = $entry.Value
        if (-not $lnk -or -not (Test-Path $lnk)) {
            Check "$($entry.Key) shortcut starts flushr elevated" $false 'shortcut missing'
            continue
        }
        Start-Process explorer.exe -ArgumentList "`"$lnk`""
        $state = Wait-App
        Check "$($entry.Key) shortcut starts flushr elevated" ($state -eq 'elevated') $state
        Stop-App
    }

    # 3. Updater relaunch. tauri-plugin-updater, running inside the elevated app, starts the new
    # installer with ShellExecuteW("open", setup, "/P /UPDATE /R /ARGS") and exits.
    $relaunch = Invoke-Elevated @"
`$p = Start-Process '$setup' -ArgumentList '/P', '/UPDATE', '/R', '/ARGS' -PassThru
`$p.WaitForExit(120000) | Out-Null
`$p.ExitCode
"@
    Log "update installer exit code: $relaunch"
    $state = Wait-App 30
    Check 'updater relaunch starts flushr elevated' ($state -eq 'elevated') $state
    Save-Screen 'after-update'
    Stop-App

    # 4. With the default prompt back on, a shortcut asks for consent.
    Invoke-Elevated "Set-ItemProperty '$policy' -Name ConsentPromptBehaviorAdmin -Value 5" | Out-Null
    Start-Process explorer.exe -ArgumentList "`"$($shortcuts['desktop'])`""
    $deadline = (Get-Date).AddSeconds(15)
    while (-not (Get-Process consent -ErrorAction SilentlyContinue) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
    }
    Start-Sleep -Seconds 2
    Save-Screen 'uac-prompt'
    Check 'desktop shortcut shows the UAC prompt' ([bool](Get-Process consent -ErrorAction SilentlyContinue))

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
