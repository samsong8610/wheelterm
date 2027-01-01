# WheelTerm Windows black-box product acceptance smoke tests (E2E-01 .. E2E-11).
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

function New-WheelTermSandbox {
    param([string]$SourceExe)
    $sandbox = Join-Path ([System.IO.Path]::GetTempPath()) ("wheelterm-e2e-" + [guid]::NewGuid().ToString('n'))
    New-Item -ItemType Directory -Path $sandbox -Force | Out-Null
    Copy-Item -LiteralPath $SourceExe -Destination (Join-Path $sandbox 'wheelterm.exe')
    return @{
        Root = $sandbox
        Exe  = Join-Path $sandbox 'wheelterm.exe'
    }
}

function Invoke-WheelTerm {
    param(
        [string]$Exe,
        [string]$WorkingDirectory,
        [string[]]$ArgumentList
    )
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

[StructLayout(LayoutKind.Sequential)]
public struct WinRect {
    public int Left, Top, Right, Bottom;
    public int Width { get { return Math.Max(0, Right - Left); } }
    public int Height { get { return Math.Max(0, Bottom - Top); } }
}

[StructLayout(LayoutKind.Sequential)]
public struct WinPoint {
    public int X, Y;
}

[StructLayout(LayoutKind.Sequential)]
public struct WinSize {
    public int Width, Height;
}

public static class Win32WindowHelper {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    public const int PW_RENDERFULLCONTENT = 2;
    public const uint WM_KEYDOWN = 0x0100;
    public const uint WM_KEYUP = 0x0101;
    public const uint WM_LBUTTONDOWN = 0x0201;
    public const uint WM_LBUTTONUP = 0x0202;
    public const uint INPUT_MOUSE = 0;
    public const uint INPUT_KEYBOARD = 1;
    public const uint MOUSEEVENTF_ABSOLUTE = 0x8000;
    public const uint MOUSEEVENTF_MOVE = 0x0001;
    public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
    public const uint MOUSEEVENTF_LEFTUP = 0x0004;
    public const uint KEYEVENTF_KEYUP = 0x0002;
    public const uint KEYEVENTF_SCANCODE = 0x0008;
    public const uint MAPVK_VK_TO_VSC = 0;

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
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out WinRect lpRect);
    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr hWnd, out WinRect lpRect);
    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr hWnd, ref WinPoint lpPoint);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")]
    public static extern IntPtr SetFocus(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")]
    public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern bool ScreenToClient(IntPtr hWnd, ref WinPoint lpPoint);
    [DllImport("user32.dll")]
    public static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);
    [DllImport("user32.dll")]
    public static extern uint MapVirtualKey(uint uCode, uint uMapType);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")]
    public static extern void mouse_event(uint dwFlags, int dx, int dy, uint dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")]
    public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")]
    public static extern int GetSystemMetrics(int nIndex);

    public const int SM_CXSCREEN = 0;
    public const int SM_CYSCREEN = 1;
    public const byte VK_LCONTROL = 0xA2;
    public const byte VK_LSHIFT = 0xA0;
    public const byte VK_P = 0x50;
    public const byte VK_ESCAPE = 0x1B;
    public const int SW_RESTORE = 9;

    public static void PrepareWindowForSyntheticInput(IntPtr hWnd) {
        if (hWnd == IntPtr.Zero) return;
        ShowWindow(hWnd, SW_RESTORE);
        uint pidUnused;
        uint foreThread = GetWindowThreadProcessId(hWnd, out pidUnused);
        uint curThread = GetCurrentThreadId();
        if (foreThread != curThread) {
            AttachThreadInput(curThread, foreThread, true);
        }
        SetForegroundWindow(hWnd);
        BringWindowToTop(hWnd);
        SetFocus(hWnd);
        if (foreThread != curThread) {
            AttachThreadInput(curThread, foreThread, false);
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct INPUT {
        public uint type;
        public InputUnion U;
    }

    [StructLayout(LayoutKind.Explicit)]
    public struct InputUnion {
        [FieldOffset(0)] public MOUSEINPUT mi;
        [FieldOffset(0)] public KEYBDINPUT ki;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MOUSEINPUT {
        public int dx;
        public int dy;
        public uint mouseData;
        public uint dwFlags;
        public uint time;
        public IntPtr dwExtraInfo;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct KEYBDINPUT {
        public ushort wVk;
        public ushort wScan;
        public uint dwFlags;
        public uint time;
        public IntPtr dwExtraInfo;
    }

    public static WinSize GetClientSize(IntPtr hWnd) {
        WinRect r;
        if (!GetClientRect(hWnd, out r)) return new WinSize { Width = 0, Height = 0 };
        return new WinSize { Width = r.Width, Height = r.Height };
    }

    public static IntPtr MakeLParam(int x, int y) {
        return new IntPtr((y << 16) | (x & 0xFFFF));
    }

    public static bool TryGetWindowRects(IntPtr hWnd, out WinRect windowRect, out WinRect clientRect) {
        windowRect = default(WinRect);
        clientRect = default(WinRect);
        if (hWnd == IntPtr.Zero) return false;
        return GetWindowRect(hWnd, out windowRect) && GetClientRect(hWnd, out clientRect);
    }
}
"@
    }
}

function Get-FileSha256Hex {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-PngAverageLuminance {
    param(
        [string]$Path,
        [double]$TopFraction = 1.0,
        [double]$LeftFraction = 0.0,
        [double]$WidthFraction = 1.0,
        [double]$YStartFraction = 0.0
    )
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    Add-Type -AssemblyName System.Drawing
    $bmp = [System.Drawing.Bitmap]::FromFile((Resolve-Path -LiteralPath $Path).Path)
    try {
        $w = $bmp.Width
        $h = $bmp.Height
        if ($w -le 0 -or $h -le 0) { return $null }
        $yStart = [int]([Math]::Floor($h * [Math]::Max(0.0, $YStartFraction)))
        $yEnd = if ($TopFraction -ge 1.0) { $h } else { [int]([Math]::Ceiling($h * [Math]::Min(1.0, $TopFraction))) }
        if ($yEnd -le $yStart) { $yEnd = [Math]::Min($h, $yStart + 1) }
        $xStart = [int]([Math]::Floor($w * [Math]::Max(0.0, $LeftFraction)))
        $xEnd = [int]([Math]::Ceiling($w * [Math]::Min(1.0, $LeftFraction + $WidthFraction)))
        if ($xEnd -le $xStart) { $xEnd = [Math]::Min($w, $xStart + 1) }
        $regionW = $xEnd - $xStart
        $regionH = $yEnd - $yStart
        $stepX = [Math]::Max(1, [int]($regionW / 32))
        $stepY = [Math]::Max(1, [int]($regionH / 16))
        $sum = 0.0
        $count = 0
        for ($y = $yStart; $y -lt $yEnd; $y += $stepY) {
            for ($x = $xStart; $x -lt $xEnd; $x += $stepX) {
                $c = $bmp.GetPixel($x, $y)
                if ($c.A -lt 8) { continue }
                $sum += (0.299 * $c.R) + (0.587 * $c.G) + (0.114 * $c.B)
                $count++
            }
        }
        if ($count -eq 0) { return $null }
        return $sum / $count
    }
    finally {
        $bmp.Dispose()
    }
}

function Send-WindowLiteralKeys {
    param(
        [IntPtr]$WindowHandle,
        [string]$Keys
    )
    Initialize-Win32WindowHelpers
    if ($WindowHandle -ne [IntPtr]::Zero) {
        [void][Win32WindowHelper]::SetForegroundWindow($WindowHandle)
        Start-Sleep -Milliseconds 120
    }
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
}

function Get-WindowGeometryLogLine {
    param([IntPtr]$WindowHandle)
    Initialize-Win32WindowHelpers
    $wr = New-Object WinRect
    $cr = New-Object WinRect
    if (-not [Win32WindowHelper]::TryGetWindowRects($WindowHandle, [ref]$wr, [ref]$cr)) {
        return 'window geometry unavailable'
    }
    $smX = [Win32WindowHelper]::GetSystemMetrics([Win32WindowHelper]::SM_CXSCREEN)
    $smY = [Win32WindowHelper]::GetSystemMetrics([Win32WindowHelper]::SM_CYSCREEN)
    return (
        "hwnd=$WindowHandle window=[$($wr.Left),$($wr.Top)]-[$($wr.Right),$($wr.Bottom)] " +
        "($($wr.Width)x$($wr.Height)) client=$($cr.Width)x$($cr.Height) " +
        "screenMetrics=${smX}x${smY}"
    )
}

function Find-ProcessMainWindow {
    param([int]$ProcessId)
    Initialize-Win32WindowHelpers
    $script:EnumFound = $null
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
    [void][Win32WindowHelper]::EnumWindows($cb, [IntPtr]::Zero)
    return $script:EnumFound
}

function Get-PrimaryScreenSize {
    Add-Type -AssemblyName System.Windows.Forms
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    return @{ Width = $b.Width; Height = $b.Height }
}

function Save-WindowScreenshot {
    param(
        [IntPtr]$WindowHandle,
        [string]$OutputPath
    )
    Initialize-Win32WindowHelpers
    Add-Type -AssemblyName System.Drawing
    $dir = Split-Path -Parent $OutputPath
    if (-not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }

    $width = 0
    $height = 0
    if ($WindowHandle -ne [IntPtr]::Zero) {
        $wr = New-Object WinRect
        if ([Win32WindowHelper]::GetWindowRect($WindowHandle, [ref]$wr)) {
            $width = $wr.Width
            $height = $wr.Height
        }
    }
    if ($width -le 0 -or $height -le 0) {
        $screen = Get-PrimaryScreenSize
        $width = $screen.Width
        $height = $screen.Height
    }

    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        if ($WindowHandle -ne [IntPtr]::Zero) {
            $printed = [Win32WindowHelper]::PrintWindow($WindowHandle, $graphics.GetHdc(), [Win32WindowHelper]::PW_RENDERFULLCONTENT)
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

function Focus-WheelTermWindow {
    param(
        [IntPtr]$WindowHandle,
        [int]$ProcessId
    )
    Initialize-Win32WindowHelpers
    if ($WindowHandle -eq [IntPtr]::Zero) {
        $enum = Find-ProcessMainWindow -ProcessId $ProcessId
        if ($enum) { $WindowHandle = $enum.Handle }
    }
    if ($WindowHandle -ne [IntPtr]::Zero) {
        [void][Win32WindowHelper]::SetForegroundWindow($WindowHandle)
    }
}

function Send-WindowClientClick {
    param(
        [IntPtr]$WindowHandle,
        [int]$ClientX,
        [int]$ClientY,
        [string]$Label = 'click'
    )
    Initialize-Win32WindowHelpers
    if ($WindowHandle -eq [IntPtr]::Zero) { return $false }

    Write-Host "       [$Label] $(Get-WindowGeometryLogLine -WindowHandle $WindowHandle)"
    Write-Host "       [$Label] target client=($ClientX,$ClientY)"

    [void][Win32WindowHelper]::SetForegroundWindow($WindowHandle)
    Start-Sleep -Milliseconds 150

    $pt = New-Object WinPoint
    $pt.X = $ClientX
    $pt.Y = $ClientY
    [void][Win32WindowHelper]::ClientToScreen($WindowHandle, [ref]$pt)
    Write-Host "       [$Label] screen=($($pt.X),$($pt.Y))"

    # 1) SetCursorPos + mouse_event (most reliable on windows-latest GUI runners)
    [void][Win32WindowHelper]::SetCursorPos($pt.X, $pt.Y)
    Start-Sleep -Milliseconds 40
    [Win32WindowHelper]::mouse_event(
        [Win32WindowHelper]::MOUSEEVENTF_LEFTDOWN,
        0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
    [Win32WindowHelper]::mouse_event(
        [Win32WindowHelper]::MOUSEEVENTF_LEFTUP,
        0, 0, 0, [UIntPtr]::Zero)

    # 2) WM_LBUTTON* directly on the hwnd (GPUI often receives these)
    $lp = [Win32WindowHelper]::MakeLParam($ClientX, $ClientY)
    $mkL = [IntPtr]::new(1)
    [void][Win32WindowHelper]::SendMessage($WindowHandle, [Win32WindowHelper]::WM_LBUTTONDOWN, $mkL, $lp)
    [void][Win32WindowHelper]::SendMessage($WindowHandle, [Win32WindowHelper]::WM_LBUTTONUP, [IntPtr]::Zero, $lp)

    # 3) SendInput normalized to GetSystemMetrics (fallback)
    $smX = [Win32WindowHelper]::GetSystemMetrics([Win32WindowHelper]::SM_CXSCREEN)
    $smY = [Win32WindowHelper]::GetSystemMetrics([Win32WindowHelper]::SM_CYSCREEN)
    $absX = [int](($pt.X * 65535) / [Math]::Max(1, ($smX - 1)))
    $absY = [int](($pt.Y * 65535) / [Math]::Max(1, ($smY - 1)))
    $down = New-Object Win32WindowHelper+INPUT
    $down.type = [Win32WindowHelper]::INPUT_MOUSE
    $down.U.mi.dx = $absX
    $down.U.mi.dy = $absY
    $down.U.mi.dwFlags = [Win32WindowHelper]::MOUSEEVENTF_ABSOLUTE -bor [Win32WindowHelper]::MOUSEEVENTF_MOVE -bor [Win32WindowHelper]::MOUSEEVENTF_LEFTDOWN
    $up = New-Object Win32WindowHelper+INPUT
    $up.type = [Win32WindowHelper]::INPUT_MOUSE
    $up.U.mi.dx = $absX
    $up.U.mi.dy = $absY
    $up.U.mi.dwFlags = [Win32WindowHelper]::MOUSEEVENTF_ABSOLUTE -bor [Win32WindowHelper]::MOUSEEVENTF_MOVE -bor [Win32WindowHelper]::MOUSEEVENTF_LEFTUP
    $sent = [Win32WindowHelper]::SendInput(2, @($down, $up), [System.Runtime.InteropServices.Marshal]::SizeOf([type][Win32WindowHelper+INPUT]))
    Write-Host "       [$Label] SendInput events=$sent normalized=($absX,$absY)"
    return $true
}

function Send-WindowKeyChord {
    param(
        [IntPtr]$WindowHandle,
        [string]$Chord
    )
    Initialize-Win32WindowHelpers
    if ($WindowHandle -ne [IntPtr]::Zero) {
        [void][Win32WindowHelper]::SetForegroundWindow($WindowHandle)
        Start-Sleep -Milliseconds 100
    }

    $vkMap = @{
        'Ctrl'     = 0x11
        'Control'  = 0x11
        'Shift'    = 0x10
        'Alt'      = 0x12
        'Escape'   = 0x1B
        'Esc'      = 0x1B
        'Enter'    = 0x0D
        'P'        = 0x50
    }

    function New-KeyInput([ushort]$vk, [bool]$up) {
        $i = New-Object Win32WindowHelper+INPUT
        $i.type = [Win32WindowHelper]::INPUT_KEYBOARD
        $i.U.ki.wVk = $vk
        if ($up) { $i.U.ki.dwFlags = [Win32WindowHelper]::KEYEVENTF_KEYUP }
        return $i
    }

    $parts = $Chord -split '\+' | ForEach-Object { $_.Trim() }
    $inputs = [System.Collections.Generic.List[Win32WindowHelper+INPUT]]::new()

    if ($Chord -eq 'Escape' -or $Chord -eq 'Esc') {
        $inputs.Add((New-KeyInput 0x1B $false))
        $inputs.Add((New-KeyInput 0x1B $true))
    }
    else {
        $modifiers = @()
        $key = $null
        foreach ($p in $parts) {
            if ($vkMap.ContainsKey($p)) {
                if ($p -in @('Ctrl', 'Control', 'Shift', 'Alt')) { $modifiers += $vkMap[$p] }
                else { $key = $vkMap[$p] }
            }
            elseif ($p.Length -eq 1) {
                $key = [ushort][char]::ToUpperInvariant($p[0])
            }
        }
        foreach ($m in $modifiers) { $inputs.Add((New-KeyInput $m $false)) }
        if ($null -ne $key) { $inputs.Add((New-KeyInput $key $false)) }
        if ($null -ne $key) { $inputs.Add((New-KeyInput $key $true)) }
        [array]::Reverse($modifiers)
        foreach ($m in $modifiers) { $inputs.Add((New-KeyInput $m $true)) }
    }

    if ($inputs.Count -gt 0) {
        $n = [Win32WindowHelper]::SendInput([uint32]$inputs.Count, $inputs.ToArray(), [System.Runtime.InteropServices.Marshal]::SizeOf([type][Win32WindowHelper+INPUT]))
        Write-Host "       [keychord $Chord] SendInput events=$n"
    }
}

function New-ScanKeyInput {
    param([byte]$Vk, [bool]$KeyUp)
    $scan = [ushort][Win32WindowHelper]::MapVirtualKey([uint32]$Vk, [Win32WindowHelper]::MAPVK_VK_TO_VSC)
    $i = New-Object Win32WindowHelper+INPUT
    $i.type = [Win32WindowHelper]::INPUT_KEYBOARD
    $i.U.ki.wVk = 0
    $i.U.ki.wScan = $scan
    $flags = [Win32WindowHelper]::KEYEVENTF_SCANCODE
    if ($KeyUp) { $flags = $flags -bor [Win32WindowHelper]::KEYEVENTF_KEYUP }
    $i.U.ki.dwFlags = $flags
    return $i
}

function Send-WindowPaletteHotkey {
    param(
        [IntPtr]$WindowHandle,
        [string]$WelcomeSha256ForProbe = ''
    )
    Initialize-Win32WindowHelpers
    if ($WindowHandle -eq [IntPtr]::Zero) { return ,@{ Delivered = $false; Method = $null } }

    [Win32WindowHelper]::PrepareWindowForSyntheticInput($WindowHandle)
    Start-Sleep -Milliseconds 120

    $client = [Win32WindowHelper]::GetClientSize($WindowHandle)
    $fx = [int]($client.Width * 0.50)
    $fy = [int]($client.Height * 0.42)
    Write-Host "       [palette-hotkey] focus click client=($fx,$fy) $(Get-WindowGeometryLogLine -WindowHandle $WindowHandle)"
    $null = Send-WindowClientClick -WindowHandle $WindowHandle -ClientX $fx -ClientY $fy -Label 'palette-focus'
    Start-Sleep -Milliseconds 200
    [Win32WindowHelper]::PrepareWindowForSyntheticInput($WindowHandle)
    Start-Sleep -Milliseconds 100

    $probePath = Join-Path ([System.IO.Path]::GetTempPath()) ("wheelterm-hotkey-probe-" + [guid]::NewGuid().ToString('n') + '.png')
    $tryMethods = [System.Collections.Generic.List[scriptblock]]::new()
    $tryMethods.Add({
        Add-Type -AssemblyName System.Windows.Forms
        [System.Windows.Forms.SendKeys]::SendWait('^+p')
        Write-Host '       [palette-hotkey] SendKeys::SendWait(^+p)'
    })
    $tryMethods.Add({
        [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_LCONTROL, 0, 0, [UIntPtr]::Zero)
        [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_LSHIFT, 0, 0, [UIntPtr]::Zero)
        [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_P, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 40
        [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_P, 0, [Win32WindowHelper]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)
        [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_LSHIFT, 0, [Win32WindowHelper]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)
        [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_LCONTROL, 0, [Win32WindowHelper]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)
        Write-Host '       [palette-hotkey] keybd_event LCtrl+LShift+P'
    })
    $tryMethods.Add({
        $scInputs = @(
            (New-ScanKeyInput ([Win32WindowHelper]::VK_LCONTROL) $false),
            (New-ScanKeyInput ([Win32WindowHelper]::VK_LSHIFT) $false),
            (New-ScanKeyInput ([Win32WindowHelper]::VK_P) $false),
            (New-ScanKeyInput ([Win32WindowHelper]::VK_P) $true),
            (New-ScanKeyInput ([Win32WindowHelper]::VK_LSHIFT) $true),
            (New-ScanKeyInput ([Win32WindowHelper]::VK_LCONTROL) $true)
        )
        $n = [Win32WindowHelper]::SendInput([uint32]$scInputs.Count, $scInputs, [System.Runtime.InteropServices.Marshal]::SizeOf([type][Win32WindowHelper+INPUT]))
        Write-Host "       [palette-hotkey] SendInput scan-code events=$n"
    })
    $tryMethods.Add({ Send-WindowKeyChord -WindowHandle $WindowHandle -Chord 'Ctrl+Shift+P' })

    $methodNames = @('SendKeys', 'keybd_event', 'SendInput-scan', 'SendInput-vk')
    $result = @{ Delivered = $false; Method = $null }
    $idx = 0
    foreach ($m in $tryMethods) {
        [Win32WindowHelper]::PrepareWindowForSyntheticInput($WindowHandle)
        $null = & $m
        Start-Sleep -Milliseconds 600
        if ($WelcomeSha256ForProbe) {
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $probePath
            $probe = Get-FileSha256Hex -Path $probePath
            Write-Host "       [palette-hotkey] probe after $($methodNames[$idx]) sha=$probe"
            if ($probe -and ($probe -ne $WelcomeSha256ForProbe)) {
                $result = @{ Delivered = $true; Method = "Ctrl+Shift+P via $($methodNames[$idx])" }
                break
            }
        }
        $idx++
        Send-WindowEscapeKey -WindowHandle $WindowHandle | Out-Null
        Start-Sleep -Milliseconds 350
    }

    Remove-Item -LiteralPath $probePath -Force -ErrorAction SilentlyContinue
    return ,$result
}

function Invoke-StatusBarCmdPaletteClick {
    param([IntPtr]$WindowHandle)
    Initialize-Win32WindowHelpers
    $client = [Win32WindowHelper]::GetClientSize($WindowHandle)
    if ($client.Width -le 0 -or $client.Height -le 0) { return $false }
    # status-bar #cmd-palette chip (right side of bottom bar, ~28px tall).
    $x = [int]([Math]::Round($client.Width * 0.885))
    $y = [int]([Math]::Round($client.Height * 0.985))
    Write-Host "       [palette-statusbar] click client=($x,$y)"
    Send-WindowClientClick -WindowHandle $WindowHandle -ClientX $x -ClientY $y -Label 'cmd-palette-chip'
    return $true
}

function Send-WindowEscapeKey {
    param([IntPtr]$WindowHandle)
    Initialize-Win32WindowHelpers
    [void][Win32WindowHelper]::SetForegroundWindow($WindowHandle)
    Start-Sleep -Milliseconds 80
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
    [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_ESCAPE, 0, 0, [UIntPtr]::Zero)
    [Win32WindowHelper]::keybd_event([Win32WindowHelper]::VK_ESCAPE, 0, [Win32WindowHelper]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)
    Send-WindowKeyChord -WindowHandle $WindowHandle -Chord 'Escape'
}

function Get-GuiStartParams {
    param([string]$SandboxExe, [string]$SandboxRoot)
    $startGui = @{
        FilePath         = $SandboxExe
        WorkingDirectory = $SandboxRoot
        PassThru         = $true
        WindowStyle      = 'Normal'
    }
    if ($env:GPUI_DISABLE_DIRECT_COMPOSITION) {
        $startGui['Environment'] = @{ GPUI_DISABLE_DIRECT_COMPOSITION = $env:GPUI_DISABLE_DIRECT_COMPOSITION }
    }
    return $startGui
}

function Wait-WheelTermGuiWindow {
    param(
        [System.Diagnostics.Process]$Process,
        [string]$SandboxRoot,
        [int]$TimeoutSeconds = 25,
        [switch]$RequireStartupLog
    )
    $crashDir = Join-Path $SandboxRoot 'logs\crashes'
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    $windowHandle = [IntPtr]::Zero
    $windowTitle = ''
    $detail = ''

    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500

        $crashFiles = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue)
        if ($crashFiles.Count -gt 0) {
            foreach ($cf in $crashFiles) {
                Write-Host "--- crash log: $($cf.FullName) ---"
                Get-Content -LiteralPath $cf.FullName -ErrorAction SilentlyContinue | Write-Host
            }
            return @{ Ok = $false; Detail = "crash log(s) ($($crashFiles.Count))"; Handle = [IntPtr]::Zero; Title = '' }
        }

        $Process.Refresh()
        if ($Process.HasExited) {
            return @{ Ok = $false; Detail = "process exited (code $($Process.ExitCode))"; Handle = [IntPtr]::Zero; Title = '' }
        }

        $successLog = $null
        if ($RequireStartupLog) {
            $logAppDir = Join-Path $SandboxRoot 'logs\app'
            $logFiles = @(Get-ChildItem -LiteralPath $logAppDir -Filter 'wheelterm*' -File -ErrorAction SilentlyContinue)
            foreach ($lf in $logFiles) {
                $content = Get-Content -LiteralPath $lf.FullName -Raw -ErrorAction SilentlyContinue
                if ($content -and $content.Contains('main window opened successfully')) {
                    $successLog = $lf
                    break
                }
            }
        }

        if ($Process.MainWindowHandle -ne 0 -and $Process.MainWindowTitle -like '*WheelTerm*') {
            $windowHandle = $Process.MainWindowHandle
            $windowTitle = $Process.MainWindowTitle
        }
        else {
            $enum = Find-ProcessMainWindow -ProcessId $Process.Id
            if ($enum) {
                $windowHandle = $enum.Handle
                $windowTitle = $enum.Title
            }
        }

        $windowOk = ($windowHandle -ne [IntPtr]::Zero) -and ($windowTitle -like '*WheelTerm*')
        if ($windowOk) {
            if (-not $RequireStartupLog -or $successLog) {
                $logNote = if ($successLog) { "; log=$($successLog.Name)" } else { '' }
                return @{ Ok = $true; Detail = "window='$windowTitle'$logNote"; Handle = $windowHandle; Title = $windowTitle }
            }
        }
    }

    return @{ Ok = $false; Detail = 'timeout waiting for WheelTerm window'; Handle = [IntPtr]::Zero; Title = '' }
}

function Stop-WheelTermProcess {
    param([System.Diagnostics.Process]$Process)
    if ($null -eq $Process -or $Process.HasExited) { return }
    $null = $Process.CloseMainWindow()
    $Process.WaitForExit(5000)
    if (-not $Process.HasExited) {
        Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue
    }
}

function Copy-SandboxLogsToArtifacts {
    param([string]$SandboxRoot, [string]$ArtifactsDir)
    $destLogs = Join-Path $ArtifactsDir 'logs'
    $srcLogs = Join-Path $SandboxRoot 'logs'
    if (Test-Path -LiteralPath $srcLogs) {
        if (Test-Path -LiteralPath $destLogs) { Remove-Item -LiteralPath $destLogs -Recurse -Force }
        Copy-Item -LiteralPath $srcLogs -Destination $destLogs -Recurse -Force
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

$artifactsFull = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($ArtifactsDir)
if (-not (Test-Path -LiteralPath $artifactsFull)) {
    New-Item -ItemType Directory -Path $artifactsFull -Force | Out-Null
}

Write-Host 'WheelTerm Windows E2E smoke'
Write-Host "  Source exe : $ExePath"
Write-Host "  Artifacts  : $artifactsFull"
Write-Host ''

$sandboxCli = New-WheelTermSandbox -SourceExe $ExePath
$sandboxExe = $sandboxCli.Exe
$sandbox = $sandboxCli.Root
$expectedLogApp = Join-Path $sandbox 'logs\app'

Write-Host "  CLI sandbox: $sandbox"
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

try {
    Remove-Item -LiteralPath $sandbox -Recurse -Force -ErrorAction SilentlyContinue
}
catch { }

# E2E-04 — isolated sandbox with sensitive decoys
$sandboxDiag = New-WheelTermSandbox -SourceExe $ExePath
try {
    $forbidden = New-SensitiveDecoys -SandboxRoot $sandboxDiag.Root
    $r = Invoke-WheelTerm -Exe $sandboxDiag.Exe -WorkingDirectory $sandboxDiag.Root -ArgumentList @('--export-diagnostics')
    $zipPath = $r.Stdout.Trim()
    if (-not (Test-Path -LiteralPath $zipPath)) {
        $candidates = Get-ChildItem -LiteralPath $sandboxDiag.Root -Filter 'wheelterm-diagnostics-*.zip' -ErrorAction SilentlyContinue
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
finally {
    try { Remove-Item -LiteralPath $sandboxDiag.Root -Recurse -Force -ErrorAction SilentlyContinue } catch { }
}

# E2E-05a — fresh sandbox (no secrets.vault.json)
$sandboxFresh = New-WheelTermSandbox -SourceExe $ExePath
$interactiveProc = $null
$interactiveHwnd = [IntPtr]::Zero
$firstRunShot = Join-Path $artifactsFull 'wheelterm-windows-first-run.png'
try {
    $crashDir = Join-Path $sandboxFresh.Root 'logs\crashes'
    if (Test-Path -LiteralPath $crashDir) {
        Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue | Remove-Item -Force
    }

    $startFresh = Get-GuiStartParams -SandboxExe $sandboxFresh.Exe -SandboxRoot $sandboxFresh.Root
    $interactiveProc = Start-Process @startFresh
    $wait = Wait-WheelTermGuiWindow -Process $interactiveProc -SandboxRoot $sandboxFresh.Root -RequireStartupLog
    $interactiveHwnd = $wait.Handle

    Start-Sleep -Seconds 5
    $interactiveProc.Refresh()
    $alive5 = -not $interactiveProc.HasExited
    $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
    $vaultAbsent = -not (Test-Path -LiteralPath (Join-Path $sandboxFresh.Root 'secrets.vault.json'))

    $e2e05aOk = $wait.Ok -and $alive5 -and ($crashCount -eq 0) -and $vaultAbsent -and ($wait.Title -like '*WheelTerm*')
    $e2e05aDetail = if (-not $wait.Ok) { $wait.Detail } elseif (-not $alive5) { 'process did not stay alive 5s' } elseif ($crashCount -gt 0) { "crashes=$crashCount" } elseif (-not $vaultAbsent) { 'secrets.vault.json present on fresh sandbox' } else { $wait.Detail }

    try {
        Save-WindowScreenshot -WindowHandle $interactiveHwnd -OutputPath $firstRunShot
    }
    catch {
        Write-Host "Screenshot warning (first-run): $($_.Exception.Message)"
    }

    Write-ScenarioResult -Id 'E2E-05a' -Name 'GUI fresh first-run (vault setup overlay)' -Pass:$e2e05aOk -Detail $e2e05aDetail
}
catch {
    Write-ScenarioResult -Id 'E2E-05a' -Name 'GUI fresh first-run (vault setup overlay)' -Pass:$false -Detail $_.Exception.Message
}

# E2E-05b — existing vault sandbox
$sandboxLocked = New-WheelTermSandbox -SourceExe $ExePath
try {
    Set-Content -LiteralPath (Join-Path $sandboxLocked.Root 'secrets.vault.json') -Value '{"version":1,"salt":"ZGVjb3k=","ciphertext":"ZGVjb3k="}' -Encoding utf8NoBOM
    $crashDirLocked = Join-Path $sandboxLocked.Root 'logs\crashes'
    $startLocked = Get-GuiStartParams -SandboxExe $sandboxLocked.Exe -SandboxRoot $sandboxLocked.Root
    $lockedProc = Start-Process @startLocked
    $waitLocked = Wait-WheelTermGuiWindow -Process $lockedProc -SandboxRoot $sandboxLocked.Root -RequireStartupLog
    Start-Sleep -Seconds 5
    $lockedProc.Refresh()
    $crashLocked = @(Get-ChildItem -LiteralPath $crashDirLocked -File -ErrorAction SilentlyContinue).Count
    $e2e05bOk = $waitLocked.Ok -and (-not $lockedProc.HasExited) -and ($crashLocked -eq 0)
    $e2e05bDetail = if (-not $waitLocked.Ok) { $waitLocked.Detail } elseif ($lockedProc.HasExited) { 'process exited within 5s' } elseif ($crashLocked -gt 0) { "crashes=$crashLocked" } else { $waitLocked.Detail }

    $lockedShot = Join-Path $artifactsFull 'wheelterm-windows-locked.png'
    try {
        Save-WindowScreenshot -WindowHandle $waitLocked.Handle -OutputPath $lockedShot
    }
    catch {
        Write-Host "Screenshot warning (locked): $($_.Exception.Message)"
    }

    Stop-WheelTermProcess -Process $lockedProc
    Write-ScenarioResult -Id 'E2E-05b' -Name 'GUI existing vault (WheelTerm Locked overlay)' -Pass:$e2e05bOk -Detail $e2e05bDetail
}
catch {
    Write-ScenarioResult -Id 'E2E-05b' -Name 'GUI existing vault (WheelTerm Locked overlay)' -Pass:$false -Detail $_.Exception.Message
}
finally {
    try { Remove-Item -LiteralPath $sandboxLocked.Root -Recurse -Force -ErrorAction SilentlyContinue } catch { }
}

# E2E-06 .. E2E-11 — interactive journeys on fresh-sandbox process
. (Join-Path $PSScriptRoot 'interactive.ps1')
try {
    Invoke-WheelTermInteractiveJourneys -Process $interactiveProc -WindowHandle $interactiveHwnd -SandboxRoot $sandboxFresh.Root -ArtifactsDir $artifactsFull -FirstRunScreenshotPath $firstRunShot
}
catch {
    Write-ScenarioResult -Id 'E2E-06' -Name 'First-run Keyring-only → Welcome workspace' -Pass:$false -Detail $_.Exception.Message
    Write-ScenarioResult -Id 'E2E-07' -Name 'Command palette (Ctrl+Shift+P) & Escape' -Pass:$false -Detail 'skipped due to interactive journey error'
    Write-ScenarioResult -Id 'E2E-08' -Name 'Clean shutdown & log/crash verification' -Pass:$false -Detail 'skipped due to interactive journey error'
    Write-ScenarioResult -Id 'E2E-09' -Name 'Unified Profile Editor Modal (New SSH Profile)' -Pass:$false -Detail 'skipped due to interactive journey error'
    Write-ScenarioResult -Id 'E2E-10' -Name 'Live Windows LocalShell ConPTY tab' -Pass:$false -Detail 'skipped due to interactive journey error'
    Write-ScenarioResult -Id 'E2E-11' -Name 'WheelTerm Light theme visual verification' -Pass:$false -Detail 'skipped due to interactive journey error'
}

Copy-SandboxLogsToArtifacts -SandboxRoot $sandboxFresh.Root -ArtifactsDir $artifactsFull

try {
    Remove-Item -LiteralPath $sandboxFresh.Root -Recurse -Force -ErrorAction SilentlyContinue
}
catch {
    Write-Host "Note: could not remove fresh sandbox $($sandboxFresh.Root)"
}

Write-Host ''
Write-Host '=== Summary ==='
$script:Results | Format-Table -AutoSize | Out-String | Write-Host

if ($script:FailCount -gt 0) {
    Write-Host "FAILED ($script:FailCount scenario(s))" -ForegroundColor Red
    exit 1
}

Write-Host 'ALL PASSED' -ForegroundColor Green
exit 0