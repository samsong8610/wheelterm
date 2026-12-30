# WheelTerm Windows black-box product acceptance smoke tests (E2E-01 .. E2E-05).
# Reusable on local Windows 11 and GitHub Actions windows-latest.
#Requires -Version 7.0

[CmdletBinding()]
param(
    [string]$ExePath = '',
    [string]$ArtifactsDir = 'e2e-artifacts\windows'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:Results = [System.Collections.Generic.List[object]]::new()
$script:FailCount = 0

function Resolve-DefaultExePath {
    $candidates = @(
        'target\x86_64-pc-windows-msvc\release\wheelterm.exe',
        'target\release\wheelterm.exe'
    )
    foreach ($c in $candidates) {
        if (Test-Path -LiteralPath $c) { return (Resolve-Path -LiteralPath $c).Path }
    }
    throw "wheelterm.exe not found. Build release GUI binary or pass -ExePath."
}

function Write-ScenarioResult {
    param([string]$Id, [string]$Name, [bool]$Pass, [string]$Detail = '')
    $status = if ($Pass) { 'PASS' } else { 'FAIL' }
    if (-not $Pass) { $script:FailCount++ }
    $row = [pscustomobject]@{ Scenario = $Id; Name = $Name; Status = $status; Detail = $Detail }
    $script:Results.Add($row)
    $color = if ($Pass) { 'Green' } else { 'Red' }
    Write-Host "[$status] $Id — $Name" -ForegroundColor $color
    if ($Detail) { Write-Host "       $Detail" }
}

function Invoke-WheelTerm {
    param(
        [string]$Exe,
        [string]$WorkingDirectory,
        [string[]]$ArgumentList
    )
    # GUI subsystem wheelterm.exe has no console; Start-Process stream redirection fails.
    # Native invocation lets PowerShell attach a console for CLI-only flags (--version, etc.).
    Push-Location -LiteralPath $WorkingDirectory
    try {
        $stdout = (& $Exe @ArgumentList 2>&1 | Out-String)
        $exitCode = if ($null -ne $LASTEXITCODE) { $LASTEXITCODE } else { 0 }
    }
    finally {
        Pop-Location
    }
    return [pscustomobject]@{
        ExitCode = $exitCode
        Stdout   = $stdout
        Stderr   = ''
        Combined = $stdout
    }
}

function Test-PathStrictInside {
    param([string]$ChildPath, [string]$ParentPath)
    $childFull = [System.IO.Path]::GetFullPath($ChildPath.Trim().TrimEnd('\', '/'))
    $parentFull = [System.IO.Path]::GetFullPath($ParentPath.Trim().TrimEnd('\', '/'))
    if ($childFull.Equals($parentFull, [StringComparison]::OrdinalIgnoreCase)) {
        return $true
    }
    $parentPrefix = $parentFull + [System.IO.Path]::DirectorySeparatorChar
    return $childFull.StartsWith($parentPrefix, [StringComparison]::OrdinalIgnoreCase)
}

function Assert-NoSensitivePatterns {
    param([string]$Text)
    $patterns = @('BEGIN RSA', 'BEGIN OPENSSH PRIVATE KEY', 'password=')
    foreach ($pat in $patterns) {
        if ($Text.Contains($pat)) { return $pat }
    }
    return $null
}

function New-SensitiveDecoys {
    param([string]$SandboxRoot)
    $decoys = @(
        @{ Rel = 'profiles.db'; Content = "SQLite decoy`n" },
        @{ Rel = 'secrets.vault.json'; Content = '{"note":"decoy"}' },
        @{ Rel = 'known_hosts'; Content = 'host.example ssh-ed25519 AAAAdecoy' },
        @{ Rel = 'logs\sessions\sensitive-session.log'; Content = 'session transcript decoy' },
        @{ Rel = 'id_test.key'; Content = "-----BEGIN OPENSSH PRIVATE KEY-----`ndecoy`n" },
        @{ Rel = 'client.pem'; Content = "-----BEGIN RSA PRIVATE KEY-----`ndecoy`n" }
    )
    foreach ($d in $decoys) {
        $full = Join-Path $SandboxRoot $d.Rel
        $dir = Split-Path -Parent $full
        if (-not (Test-Path -LiteralPath $dir)) {
            New-Item -ItemType Directory -Path $dir -Force | Out-Null
        }
        Set-Content -LiteralPath $full -Value $d.Content -Encoding utf8NoBOM
    }
    return $decoys | ForEach-Object { $_.Rel -replace '\\', '/' }
}

function Test-ZipExcludesSensitive {
    param(
        [string]$ZipPath,
        [string[]]$ForbiddenRelPaths,
        [string[]]$RequiredEntries
    )
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $names = @($zip.Entries | ForEach-Object { $_.FullName.Replace('\', '/') })
        foreach ($req in $RequiredEntries) {
            if ($names -notcontains $req) {
                return [pscustomobject]@{ Ok = $false; Detail = "missing required zip entry: $req" }
            }
        }
        foreach ($rel in $ForbiddenRelPaths) {
            $norm = $rel.Replace('\', '/')
            foreach ($n in $names) {
                if ($n -eq $norm -or $n.EndsWith("/$norm", [StringComparison]::OrdinalIgnoreCase)) {
                    return [pscustomobject]@{ Ok = $false; Detail = "SENSITIVE entry leaked into zip: $n" }
                }
                $base = Split-Path -Leaf $norm
                if ((Split-Path -Leaf $n) -eq $base) {
                    return [pscustomobject]@{ Ok = $false; Detail = "SENSITIVE basename leaked into zip: $n" }
                }
            }
        }
        return [pscustomobject]@{ Ok = $true; Detail = "zip entries: $($names.Count)" }
    }
    finally {
        $zip.Dispose()
    }
}

function Initialize-Win32WindowHelpers {
    if (-not ('Win32WindowHelper' -as [type])) {
        Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Win32WindowHelper {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, int nFlags);
}
"@
    }
}

function Find-ProcessMainWindow {
    param([int]$ProcessId)
    Initialize-Win32WindowHelpers
    $found = $null
    $cb = [Win32WindowHelper+EnumWindowsProc]{
        param($hWnd, $lParam)
        [uint32]$pid = 0
        [void][Win32WindowHelper]::GetWindowThreadProcessId($hWnd, [ref]$pid)
        if ($pid -ne $ProcessId) { return $true }
        if (-not [Win32WindowHelper]::IsWindowVisible($hWnd)) { return $true }
        $sb = New-Object System.Text.StringBuilder 512
        [void][Win32WindowHelper]::GetWindowText($hWnd, $sb, $sb.Capacity)
        $title = $sb.ToString()
        if ($title -like '*WheelTerm*') {
            $script:EnumFound = @{ Handle = $hWnd; Title = $title }
            return $false
        }
        return $true
    }
    $script:EnumFound = $null
    [void][Win32WindowHelper]::EnumWindows($cb, [IntPtr]::Zero)
    return $script:EnumFound
}

function Save-WindowScreenshot {
    param(
        [IntPtr]$WindowHandle,
        [string]$OutputPath
    )
    Add-Type -AssemblyName System.Drawing
    $dir = Split-Path -Parent $OutputPath
    if (-not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }

    $bounds = [System.Drawing.Rectangle]::new(0, 0, 1280, 720)
    $bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        if ($WindowHandle -ne [IntPtr]::Zero) {
            $printed = [Win32WindowHelper]::PrintWindow($WindowHandle, $graphics.GetHdc(), 2)
            $graphics.ReleaseHdc()
            if (-not $printed) {
                $graphics.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
            }
        }
        else {
            $graphics.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
        }
        $bmp.Save($OutputPath, [System.Drawing.Imaging.ImageFormat]::Png)
    }
    finally {
        $graphics.Dispose()
        $bmp.Dispose()
    }
}

# --- setup ---

if ([string]::IsNullOrWhiteSpace($ExePath)) {
    $ExePath = Resolve-DefaultExePath
}
else {
    if (-not (Test-Path -LiteralPath $ExePath)) { throw "ExePath not found: $ExePath" }
    $ExePath = (Resolve-Path -LiteralPath $ExePath).Path
}

$repoRoot = (Get-Location).Path
$sandbox = Join-Path ([System.IO.Path]::GetTempPath()) ("wheelterm-e2e-" + [guid]::NewGuid().ToString('n'))
New-Item -ItemType Directory -Path $sandbox -Force | Out-Null
Copy-Item -LiteralPath $ExePath -Destination (Join-Path $sandbox 'wheelterm.exe')
$sandboxExe = Join-Path $sandbox 'wheelterm.exe'
$expectedLogApp = Join-Path $sandbox 'logs\app'

Write-Host "WheelTerm Windows E2E smoke"
Write-Host "  Source exe : $ExePath"
Write-Host "  Sandbox    : $sandbox"
Write-Host "  Artifacts  : $ArtifactsDir"
Write-Host ''

# E2E-01
try {
    $r = Invoke-WheelTerm -Exe $sandboxExe -WorkingDirectory $sandbox -ArgumentList @('--version')
    $ok = ($r.ExitCode -eq 0) -and ($r.Combined -match 'wheelterm') -and ($r.Combined -match 'x86_64-pc-windows-msvc')
    $detail = if ($ok) { 'version metadata OK' } else { "exit=$($r.ExitCode); output: $($r.Combined.Trim())" }
    Write-ScenarioResult -Id 'E2E-01' -Name 'CLI Version Metadata (--version)' -Pass:$ok -Detail $detail
}
catch {
    Write-ScenarioResult -Id 'E2E-01' -Name 'CLI Version Metadata (--version)' -Pass:$false -Detail $_.Exception.Message
}

# E2E-02
try {
    $r = Invoke-WheelTerm -Exe $sandboxExe -WorkingDirectory $sandbox -ArgumentList @('--log-dir')
    $resolved = $r.Stdout.Trim()
    $inside = (Test-PathStrictInside -ChildPath $resolved -ParentPath $expectedLogApp)
    $ok = ($r.ExitCode -eq 0) -and $inside
    $detail = if ($ok) { "log-dir=$resolved" } else { "exit=$($r.ExitCode); log-dir='$resolved'; expected under '$expectedLogApp'" }
    Write-ScenarioResult -Id 'E2E-02' -Name 'Portable Data & Log Layout (--log-dir)' -Pass:$ok -Detail $detail
}
catch {
    Write-ScenarioResult -Id 'E2E-02' -Name 'Portable Data & Log Layout (--log-dir)' -Pass:$false -Detail $_.Exception.Message
}

# E2E-03
try {
    $r = Invoke-WheelTerm -Exe $sandboxExe -WorkingDirectory $sandbox -ArgumentList @('--doctor')
    $hit = Assert-NoSensitivePatterns -Text $r.Combined
    $ok = ($r.ExitCode -eq 0) -and ($r.Combined -match '(?i)\bos:\s*windows\b') -and ($r.Combined -match 'data_root_writable:\s*true') -and (-not $hit)
    $detail = if ($ok) { 'doctor report OK (windows, writable, redacted)' } elseif ($hit) { "sensitive pattern found: $hit" } else { "exit=$($r.ExitCode); snippet: $($r.Combined.Substring(0, [Math]::Min(400, $r.Combined.Length)))" }
    Write-ScenarioResult -Id 'E2E-03' -Name 'Environment Self-Check (--doctor) & Redaction' -Pass:$ok -Detail $detail
}
catch {
    Write-ScenarioResult -Id 'E2E-03' -Name 'Environment Self-Check (--doctor) & Redaction' -Pass:$false -Detail $_.Exception.Message
}

# E2E-04
try {
    $forbidden = New-SensitiveDecoys -SandboxRoot $sandbox
    $r = Invoke-WheelTerm -Exe $sandboxExe -WorkingDirectory $sandbox -ArgumentList @('--export-diagnostics')
    $zipPath = $r.Stdout.Trim()
    if (-not (Test-Path -LiteralPath $zipPath)) {
        $candidates = Get-ChildItem -LiteralPath $sandbox -Filter 'wheelterm-diagnostics-*.zip' -ErrorAction SilentlyContinue
        if ($candidates) { $zipPath = $candidates[0].FullName }
    }
    if ($r.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $zipPath)) {
        Write-ScenarioResult -Id 'E2E-04' -Name 'Sanitized Diagnostics Bundle (--export-diagnostics)' -Pass:$false -Detail "exit=$($r.ExitCode); zip not found; stdout=$($r.Stdout.Trim())"
    }
    else {
        $zipTest = Test-ZipExcludesSensitive -ZipPath $zipPath -ForbiddenRelPaths $forbidden -RequiredEntries @('version.txt', 'doctor.txt')
        Write-ScenarioResult -Id 'E2E-04' -Name 'Sanitized Diagnostics Bundle (--export-diagnostics)' -Pass:$zipTest.Ok -Detail $zipTest.Detail
    }
}
catch {
    Write-ScenarioResult -Id 'E2E-04' -Name 'Sanitized Diagnostics Bundle (--export-diagnostics)' -Pass:$false -Detail $_.Exception.Message
}

# E2E-05
try {
    $crashDir = Join-Path $sandbox 'logs\crashes'
    if (Test-Path -LiteralPath $crashDir) {
        Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue | Remove-Item -Force
    }

    $startGui = @{
        FilePath           = $sandboxExe
        WorkingDirectory   = $sandbox
        PassThru           = $true
        WindowStyle        = 'Normal'
    }
    if ($env:GPUI_DISABLE_DIRECT_COMPOSITION) {
        $startGui['Environment'] = @{ GPUI_DISABLE_DIRECT_COMPOSITION = $env:GPUI_DISABLE_DIRECT_COMPOSITION }
    }

    $proc = Start-Process @startGui
    $deadline = (Get-Date).AddSeconds(25)
    $e2e05Ok = $false
    $e2e05Detail = ''
    $windowHandle = [IntPtr]::Zero
    $windowTitle = ''

    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500

        $crashFiles = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue)
        if ($crashFiles.Count -gt 0) {
            foreach ($cf in $crashFiles) {
                Write-Host "--- crash log: $($cf.FullName) ---"
                Get-Content -LiteralPath $cf.FullName -ErrorAction SilentlyContinue | Write-Host
            }
            $e2e05Detail = "crash log(s) created under logs/crashes ($($crashFiles.Count) file(s))"
            break
        }

        if ($proc.HasExited) {
            $appLogs = Get-ChildItem -LiteralPath (Join-Path $sandbox 'logs\app') -ErrorAction SilentlyContinue
            Write-Host '--- process exited early; logs/app ---'
            foreach ($lf in $appLogs) { Write-Host "=== $($lf.Name) ==="; Get-Content -LiteralPath $lf.FullName -ErrorAction SilentlyContinue | Write-Host }
            Write-Host '--- logs/crashes ---'
            foreach ($cf in (Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue)) {
                Write-Host "=== $($cf.Name) ==="; Get-Content -LiteralPath $cf.FullName -ErrorAction SilentlyContinue | Write-Host
            }
            $e2e05Detail = "GUI process exited early with code $($proc.ExitCode)"
            break
        }

        $logAppDir = Join-Path $sandbox 'logs\app'
        $logFiles = @(Get-ChildItem -LiteralPath $logAppDir -Filter 'wheelterm*' -File -ErrorAction SilentlyContinue)
        $successLog = $null
        foreach ($lf in $logFiles) {
            $content = Get-Content -LiteralPath $lf.FullName -Raw -ErrorAction SilentlyContinue
            if ($content -and $content.Contains('main window opened successfully')) {
                $successLog = $lf
                break
            }
        }

        $proc.Refresh()
        if ($proc.MainWindowHandle -ne 0 -and $proc.MainWindowTitle -like '*WheelTerm*') {
            $windowHandle = $proc.MainWindowHandle
            $windowTitle = $proc.MainWindowTitle
        }
        else {
            $enum = Find-ProcessMainWindow -ProcessId $proc.Id
            if ($enum) {
                $windowHandle = $enum.Handle
                $windowTitle = $enum.Title
            }
        }

        if ($successLog -and $windowHandle -ne [IntPtr]::Zero) {
            $e2e05Ok = $true
            $e2e05Detail = "window='$windowTitle'; log=$($successLog.Name)"
            break
        }
    }

    if (-not $e2e05Ok -and -not $e2e05Detail) {
        $e2e05Detail = 'timeout waiting for main window + startup log line (see artifacts logs)'
    }

    $shotPath = Join-Path $ArtifactsDir 'wheelterm-windows-startup.png'
    try {
        Initialize-Win32WindowHelpers
        Save-WindowScreenshot -WindowHandle $windowHandle -OutputPath $shotPath
    }
    catch {
        Write-Host "Screenshot warning: $($_.Exception.Message)"
    }

    if (-not $proc.HasExited) {
        $null = $proc.CloseMainWindow()
        $proc.WaitForExit(5000)
        if (-not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
    }

    $destLogs = Join-Path $ArtifactsDir 'logs'
    if (Test-Path -LiteralPath (Join-Path $sandbox 'logs')) {
        if (Test-Path -LiteralPath $destLogs) { Remove-Item -LiteralPath $destLogs -Recurse -Force }
        Copy-Item -LiteralPath (Join-Path $sandbox 'logs') -Destination $destLogs -Recurse -Force
    }

    Write-ScenarioResult -Id 'E2E-05' -Name 'Real GUI Launch, Window, Portable Logs & Screenshot' -Pass:$e2e05Ok -Detail $e2e05Detail
}
catch {
    Write-ScenarioResult -Id 'E2E-05' -Name 'Real GUI Launch, Window, Portable Logs & Screenshot' -Pass:$false -Detail $_.Exception.Message
}

Write-Host ''
Write-Host '=== Summary ==='
$script:Results | Format-Table -AutoSize | Out-String | Write-Host

try {
    Remove-Item -LiteralPath $sandbox -Recurse -Force -ErrorAction SilentlyContinue
}
catch {
    Write-Host "Note: could not remove sandbox $sandbox"
}

if ($script:FailCount -gt 0) {
    Write-Host "FAILED ($script:FailCount scenario(s))" -ForegroundColor Red
    exit 1
}

Write-Host 'ALL PASSED' -ForegroundColor Green
exit 0