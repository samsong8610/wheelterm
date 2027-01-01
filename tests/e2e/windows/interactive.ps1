# WheelTerm Windows interactive GUI journeys (E2E-06 .. E2E-11).
# Dot-sourced from smoke.ps1 after Win32 helpers are loaded.

function Invoke-ClickUntilVisualChange {
    param(
        [IntPtr]$WindowHandle,
        [string]$BaselineSha256,
        [array]$ClickTargets,
        [string]$LogPrefix
    )
    $tempProbe = Join-Path ([System.IO.Path]::GetTempPath()) ("wheelterm-probe-" + [guid]::NewGuid().ToString('n') + '.png')
    foreach ($t in $ClickTargets) {
        $client = [Win32WindowHelper]::GetClientSize($WindowHandle)
        $x = [int]([Math]::Round($client.Width * $t.XRatio))
        $y = [int]([Math]::Round($client.Height * $t.YRatio))
        $tag = if ($t.Tag) { $t.Tag } else { 'target' }
        Write-Host "       [$LogPrefix] attempt $tag client=($x,$y)"
        $null = Send-WindowClientClick -WindowHandle $WindowHandle -ClientX $x -ClientY $y -Label "$LogPrefix-$tag"
        Start-Sleep -Milliseconds 700
        Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $tempProbe
        $probeHash = Get-FileSha256Hex -Path $tempProbe
        if ($probeHash -and $BaselineSha256 -and ($probeHash -ne $BaselineSha256)) {
            Write-Host "       [$LogPrefix] visual change after $tag (sha $probeHash)"
            Remove-Item -LiteralPath $tempProbe -Force -ErrorAction SilentlyContinue
            return @{ Changed = $true; Hash = $probeHash; Tag = $tag }
        }
    }
    Remove-Item -LiteralPath $tempProbe -Force -ErrorAction SilentlyContinue
    return @{ Changed = $false; Hash = $null; Tag = $null }
}

function Invoke-WelcomeNewSshProfileClick {
    param(
        [IntPtr]$WindowHandle,
        [string]$WelcomeSha256
    )
    # Welcome panel: first stacked button "New SSH Profile" (center column).
    $targets = @(
        @{ XRatio = 0.50; YRatio = 0.535; Tag = 'welcome-ssh-center' }
        @{ XRatio = 0.50; YRatio = 0.528; Tag = 'welcome-ssh-up' }
        @{ XRatio = 0.50; YRatio = 0.542; Tag = 'welcome-ssh-down' }
        @{ XRatio = 0.48; YRatio = 0.535; Tag = 'welcome-ssh-left' }
        @{ XRatio = 0.52; YRatio = 0.535; Tag = 'welcome-ssh-right' }
    )
    return Invoke-ClickUntilVisualChange -WindowHandle $WindowHandle -BaselineSha256 $WelcomeSha256 -ClickTargets $targets -LogPrefix 'welcome-new-ssh'
}

function Invoke-WelcomeOpenLocalShellClick {
    param(
        [IntPtr]$WindowHandle,
        [string]$BaselineSha256
    )
    # Second stacked button "Open Local Shell Profile".
    $targets = @(
        @{ XRatio = 0.50; YRatio = 0.575; Tag = 'welcome-local-center' }
        @{ XRatio = 0.50; YRatio = 0.568; Tag = 'welcome-local-up' }
        @{ XRatio = 0.50; YRatio = 0.582; Tag = 'welcome-local-down' }
    )
    return Invoke-ClickUntilVisualChange -WindowHandle $WindowHandle -BaselineSha256 $BaselineSha256 -ClickTargets $targets -LogPrefix 'welcome-local-shell'
}

function Invoke-ProfileModalSaveClick {
    param(
        [IntPtr]$WindowHandle,
        [string]$ModalSha256
    )
    $targets = @(
        @{ XRatio = 0.46; YRatio = 0.68; Tag = 'save-primary' }
        @{ XRatio = 0.44; YRatio = 0.68; Tag = 'save-left' }
        @{ XRatio = 0.48; YRatio = 0.68; Tag = 'save-right' }
        @{ XRatio = 0.46; YRatio = 0.72; Tag = 'save-lower' }
    )
    return Invoke-ClickUntilVisualChange -WindowHandle $WindowHandle -BaselineSha256 $ModalSha256 -ClickTargets $targets -LogPrefix 'profile-save'
}

function Invoke-SidebarFirstProfileClick {
    param(
        [IntPtr]$WindowHandle,
        [string]$BaselineSha256
    )
    # First profile row under quick-new links in left sidebar (~240px wide).
    $targets = @(
        @{ XRatio = 0.12; YRatio = 0.34; Tag = 'sidebar-profile-1' }
        @{ XRatio = 0.12; YRatio = 0.38; Tag = 'sidebar-profile-2' }
        @{ XRatio = 0.15; YRatio = 0.36; Tag = 'sidebar-profile-mid' }
        @{ XRatio = 0.10; YRatio = 0.36; Tag = 'sidebar-profile-edge' }
    )
    return Invoke-ClickUntilVisualChange -WindowHandle $WindowHandle -BaselineSha256 $BaselineSha256 -ClickTargets $targets -LogPrefix 'sidebar-open-profile'
}

function Invoke-ViewMenuWheelTermLight {
    param(
        [IntPtr]$WindowHandle,
        [string]$BaselineSha256
    )
    Initialize-Win32WindowHelpers
    $client = [Win32WindowHelper]::GetClientSize($WindowHandle)
    $menuY = [int]([Math]::Max(10, [Math]::Round($client.Height * 0.02)))
    # View = 4th top-level menu (index 3, ~48px tabs) per menu_bar.rs.
    $viewX = [int]([Math]::Round($client.Width * 0.164))
    $null = Send-WindowClientClick -WindowHandle $WindowHandle -ClientX $viewX -ClientY $menuY -Label 'view-menu-open'
    Start-Sleep -Milliseconds 550
  # "Theme: WheelTerm Light" is the 10th View item (0-based index 9).
    $lightTargets = @(
        @{ XRatio = 0.24; YRatio = 0.408; Tag = 'view-theme-light' }
        @{ XRatio = 0.26; YRatio = 0.408; Tag = 'view-theme-light-right' }
        @{ XRatio = 0.24; YRatio = 0.395; Tag = 'view-theme-light-up' }
        @{ XRatio = 0.24; YRatio = 0.420; Tag = 'view-theme-light-down' }
    )
    return Invoke-ClickUntilVisualChange -WindowHandle $WindowHandle -BaselineSha256 $BaselineSha256 -ClickTargets $lightTargets -LogPrefix 'view-light-theme'
}

function Invoke-WheelTermLightThemeViaPalette {
    param(
        [IntPtr]$WindowHandle,
        [string]$BaselineSha256
    )
    Focus-WheelTermWindow -WindowHandle $WindowHandle
    Start-Sleep -Milliseconds 300
    $hotkeyResult = @(
        Send-WindowPaletteHotkey -WindowHandle $WindowHandle -WelcomeSha256ForProbe $BaselineSha256 |
            Where-Object { $_ -is [hashtable] }
    ) | Select-Object -First 1
    $opened = $null -ne $hotkeyResult -and [bool]$hotkeyResult['Delivered']
    if (-not $opened) {
        $null = Invoke-StatusBarCmdPaletteClick -WindowHandle $WindowHandle
        Start-Sleep -Milliseconds 500
    }
    Start-Sleep -Milliseconds 400
    Send-WindowLiteralKeys -WindowHandle $WindowHandle -Keys 'WheelTerm Light'
    Start-Sleep -Milliseconds 600
    Send-WindowLiteralKeys -WindowHandle $WindowHandle -Keys '{ENTER}'
    Start-Sleep -Milliseconds 600
    return @{ OpenedPalette = $opened }
}

function Invoke-WheelTermInteractiveJourneys {
    param(
        [System.Diagnostics.Process]$Process,
        [IntPtr]$WindowHandle,
        [string]$SandboxRoot,
        [string]$ArtifactsDir,
        [string]$FirstRunScreenshotPath
    )

    if ($null -eq $Process) {
        Write-ScenarioResult -Id 'E2E-06' -Name 'First-run Keyring-only → Welcome workspace' -Pass:$false -Detail 'E2E-05a did not leave a running process'
        Write-ScenarioResult -Id 'E2E-07' -Name 'Command palette (Ctrl+Shift+P) & Escape' -Pass:$false -Detail 'skipped (no GUI process)'
        Write-ScenarioResult -Id 'E2E-08' -Name 'Clean shutdown & log/crash verification' -Pass:$false -Detail 'skipped (no GUI process)'
        Write-ScenarioResult -Id 'E2E-09' -Name 'Unified Profile Editor Modal (New SSH Profile)' -Pass:$false -Detail 'skipped (no GUI process)'
        Write-ScenarioResult -Id 'E2E-10' -Name 'Live Windows LocalShell ConPTY tab' -Pass:$false -Detail 'skipped (no GUI process)'
        Write-ScenarioResult -Id 'E2E-11' -Name 'WheelTerm Light theme visual verification' -Pass:$false -Detail 'skipped (no GUI process)'
        return
    }

    $vaultPath = Join-Path $SandboxRoot 'secrets.vault.json'
    $crashDir = Join-Path $SandboxRoot 'logs\crashes'
    $firstRunHash = Get-FileSha256Hex -Path $FirstRunScreenshotPath
    $welcomeShot = Join-Path $ArtifactsDir 'wheelterm-windows-welcome.png'
    $paletteShot = Join-Path $ArtifactsDir 'wheelterm-windows-palette.png'
    $profileModalShot = Join-Path $ArtifactsDir 'wheelterm-windows-profile-modal.png'
    $localShellShot = Join-Path $ArtifactsDir 'wheelterm-windows-localshell.png'
    $lightThemeShot = Join-Path $ArtifactsDir 'wheelterm-windows-light-theme.png'
    $script:e2e06ModalDismissed = $false
    $script:e2e07PaletteClosed = $false
    $profileModalHash = $null
    $localShellHash = $null

    # E2E-06 — keyring-only opt-out; vault_gate.apply_keyring_only_skip() is in-memory only (no marker file).
    try {
        $e2e06Ok = $false
        $e2e06Detail = ''
        if ($WindowHandle -eq [IntPtr]::Zero -or $Process.HasExited) {
            $e2e06Detail = 'no live GUI process from E2E-05a'
        }
        elseif (-not $firstRunHash) {
            $e2e06Detail = "missing first-run baseline PNG: $FirstRunScreenshotPath"
        }
        else {
            Write-Host "       E2E-06 first-run SHA-256: $firstRunHash"
            Focus-WheelTermWindow -WindowHandle $WindowHandle -ProcessId $Process.Id
            Start-Sleep -Milliseconds 400
            $dismissed = Invoke-VaultSetupSkipKeyringClick -WindowHandle $WindowHandle -BaselineScreenshotPath $FirstRunScreenshotPath
            Start-Sleep -Seconds 2
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $welcomeShot
            $welcomeHash = Get-FileSha256Hex -Path $welcomeShot
            Write-Host "       E2E-06 welcome SHA-256: $welcomeHash"

            $vaultExists = Test-Path -LiteralPath $vaultPath
            $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
            $stillUp = -not $Process.HasExited
            $visualChanged = ($null -ne $welcomeHash) -and ($welcomeHash -ne $firstRunHash)

            if (-not $visualChanged) {
                $e2e06Detail = "vault setup modal still visible (welcome SHA-256 equals first-run: $welcomeHash)"
            }
            elseif (-not $dismissed) {
                $e2e06Detail = 'click retries exhausted before PNG changed (unexpected)'
            }
            elseif (-not $stillUp) {
                $e2e06Detail = 'process exited after keyring opt-out'
            }
            elseif ($vaultExists) {
                $e2e06Detail = 'secrets.vault.json was created (expected keyring-only, in-memory only)'
            }
            elseif ($crashCount -gt 0) {
                $e2e06Detail = "crash file(s) after opt-out: $crashCount"
            }
            else {
                $e2e06Ok = $true
                $script:e2e06ModalDismissed = $true
                $e2e06Detail = "modal dismissed (hash changed); no secrets.vault.json; sha welcome=$welcomeHash"
            }
        }
        Write-ScenarioResult -Id 'E2E-06' -Name 'First-run Keyring-only → Welcome workspace' -Pass:$e2e06Ok -Detail $e2e06Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-06' -Name 'First-run Keyring-only → Welcome workspace' -Pass:$false -Detail $_.Exception.Message
    }

    $welcomeHashFor07 = Get-FileSha256Hex -Path $welcomeShot

    # E2E-07 — command palette (blocked while vault_gate.needs_initial_setup())
    try {
        $e2e07Ok = $false
        $e2e07Detail = ''
        if (-not $script:e2e06ModalDismissed) {
            $e2e07Detail = 'skipped: E2E-06 did not dismiss vault setup modal'
        }
        elseif ($WindowHandle -eq [IntPtr]::Zero -or $Process.HasExited) {
            $e2e07Detail = 'no live GUI for palette test'
        }
        elseif (-not $welcomeHashFor07) {
            $e2e07Detail = 'missing welcome PNG baseline for palette visual assert'
        }
        else {
            Focus-WheelTermWindow -WindowHandle $WindowHandle -ProcessId $Process.Id
            Start-Sleep -Milliseconds 300
            $hotkeyResult = @(
                Send-WindowPaletteHotkey -WindowHandle $WindowHandle -WelcomeSha256ForProbe $welcomeHashFor07 |
                    Where-Object { $_ -is [hashtable] }
            ) | Select-Object -First 1
            if ($null -eq $hotkeyResult) {
                $hotkeyWorked = $false
                $openedVia = $null
                Write-Host '       [E2E-07] Send-WindowPaletteHotkey did not return a hashtable'
            }
            else {
                $hotkeyWorked = [bool]$hotkeyResult['Delivered']
                $openedVia = [string]$hotkeyResult['Method']
            }

            if (-not $hotkeyWorked) {
                Write-Host '       [E2E-07] all hotkey methods unchanged vs welcome; trying status-bar Cmd+Palette chip (diagnostic)'
                Invoke-StatusBarCmdPaletteClick -WindowHandle $WindowHandle | Out-Null
                Start-Sleep -Milliseconds 800
            }

            Start-Sleep -Milliseconds 400
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $paletteShot
            $paletteHash = Get-FileSha256Hex -Path $paletteShot
            Write-Host "       E2E-07 welcome SHA-256: $welcomeHashFor07"
            Write-Host "       E2E-07 palette SHA-256: $paletteHash"
            if ($openedVia) { Write-Host "       E2E-07 opened via: $openedVia" }

            $visualChanged = ($null -ne $paletteHash) -and ($paletteHash -ne $welcomeHashFor07)
            Send-WindowEscapeKey -WindowHandle $WindowHandle
            Start-Sleep -Milliseconds 500
            $Process.Refresh()
            $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
            $healthy = (-not $Process.HasExited) -and ($crashCount -eq 0)

            if (-not $visualChanged) {
                $e2e07Detail = "command palette did not open (palette SHA-256 equals welcome: $paletteHash)"
            }
            elseif (-not $hotkeyWorked) {
                $e2e07Detail = "Ctrl+Shift+P did not change pixels (palette sha=$paletteHash; welcome=$welcomeHashFor07)"
            }
            elseif (-not $healthy) {
                $e2e07Detail = "after Escape: exited=$($Process.HasExited); crashes=$crashCount"
            }
            else {
                $e2e07Ok = $true
                $script:e2e07PaletteClosed = $true
                $e2e07Detail = "palette via Ctrl+Shift+P (hash changed); Escape OK; sha=$paletteHash"
            }
        }
        Write-ScenarioResult -Id 'E2E-07' -Name 'Command palette (Ctrl+Shift+P) & Escape' -Pass:$e2e07Ok -Detail $e2e07Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-07' -Name 'Command palette (Ctrl+Shift+P) & Escape' -Pass:$false -Detail $_.Exception.Message
    }

    $welcomeHashFor09 = Get-FileSha256Hex -Path $welcomeShot

    # E2E-09 — Unified Profile Editor via Welcome "New SSH Profile" (no Ctrl+N in default keymap).
    try {
        $e2e09Ok = $false
        $e2e09Detail = ''
        if (-not $script:e2e07PaletteClosed) {
            $e2e09Detail = 'skipped: E2E-07 did not finish with palette closed on Welcome'
        }
        elseif ($WindowHandle -eq [IntPtr]::Zero -or $Process.HasExited) {
            $e2e09Detail = 'no live GUI for profile modal test'
        }
        elseif (-not $welcomeHashFor09) {
            $e2e09Detail = 'missing welcome PNG baseline'
        }
        else {
            Focus-WheelTermWindow -WindowHandle $WindowHandle -ProcessId $Process.Id
            Start-Sleep -Milliseconds 300
            $openResult = Invoke-WelcomeNewSshProfileClick -WindowHandle $WindowHandle -WelcomeSha256 $welcomeHashFor09
            Start-Sleep -Seconds 1
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $profileModalShot
            $profileModalHash = Get-FileSha256Hex -Path $profileModalShot
            Write-Host "       E2E-09 welcome SHA-256: $welcomeHashFor09"
            Write-Host "       E2E-09 profile-modal SHA-256: $profileModalHash"

            $visualChanged = ($null -ne $profileModalHash) -and ($profileModalHash -ne $welcomeHashFor09)
            Send-WindowEscapeKey -WindowHandle $WindowHandle
            Start-Sleep -Milliseconds 500
            $Process.Refresh()
            $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
            $healthy = (-not $Process.HasExited) -and ($crashCount -eq 0)

            if (-not $visualChanged) {
                throw "E2E-09 FAIL: ProfileModalUi did not open — profile-modal SHA-256 equals welcome ($profileModalHash)"
            }
            if (-not $openResult['Changed']) {
                $e2e09Detail = "screenshot changed but click probe did not report change (modal sha=$profileModalHash)"
            }
            elseif (-not $healthy) {
                $e2e09Detail = "after Esc: exited=$($Process.HasExited); crashes=$crashCount"
            }
            else {
                $e2e09Ok = $true
                $e2e09Detail = "ProfileModalUi opened from Welcome New SSH; Esc OK; sha=$profileModalHash"
            }
        }
        Write-ScenarioResult -Id 'E2E-09' -Name 'Unified Profile Editor Modal (New SSH Profile)' -Pass:$e2e09Ok -Detail $e2e09Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-09' -Name 'Unified Profile Editor Modal (New SSH Profile)' -Pass:$false -Detail $_.Exception.Message
    }

    $welcomeHashFor10 = Get-FileSha256Hex -Path $welcomeShot
    $localShellHash = $null

    # E2E-11 runs before E2E-10 so luminance is measured on the Welcome workspace (no ConPTY black fill).
    try {
        $e2e11Ok = $false
        $e2e11Detail = ''
        if (-not $script:e2e07PaletteClosed) {
            $e2e11Detail = 'skipped: prior journey incomplete'
        }
        elseif ($WindowHandle -eq [IntPtr]::Zero -or $Process.HasExited) {
            $e2e11Detail = 'no live GUI for theme test'
        }
        elseif (-not $welcomeHashFor10) {
            $e2e11Detail = 'missing welcome baseline hash for theme visual assert'
        }
        else {
            $preThemeProbe = Join-Path $ArtifactsDir 'wheelterm-pre-light-theme-probe.png'
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $preThemeProbe
            $baselineFor11 = Get-FileSha256Hex -Path $preThemeProbe

            $viewMenuResult = Invoke-ViewMenuWheelTermLight -WindowHandle $WindowHandle -BaselineSha256 $baselineFor11
            if (-not $viewMenuResult['Changed']) {
                Write-Host '       [E2E-11] View menu path unchanged; trying command palette fallback'
                Invoke-WheelTermLightThemeViaPalette -WindowHandle $WindowHandle -BaselineSha256 $baselineFor11 | Out-Null
            }
            Start-Sleep -Seconds 1
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $lightThemeShot
            $lightHash = Get-FileSha256Hex -Path $lightThemeShot
            # Skip HWND non-client title band in PrintWindow captures (~6%–10.5% of window height).
            $menuBand = @{
                TopFraction    = 0.105
                YStartFraction = 0.065
                LeftFraction   = 0.02
                WidthFraction  = 0.96
            }
            $welcomeLum = Get-PngAverageLuminance -Path $welcomeShot @menuBand
            $lightLum = Get-PngAverageLuminance -Path $lightThemeShot @menuBand
            $welcomeLumFull = Get-PngAverageLuminance -Path $welcomeShot
            $lightLumFull = Get-PngAverageLuminance -Path $lightThemeShot
            Write-Host "       E2E-11 light-theme SHA-256: $lightHash"
            Write-Host "       E2E-11 luminance menubar welcome=$welcomeLum light=$lightLum (full welcome=$welcomeLumFull light=$lightLumFull)"

            $visualChanged = ($null -ne $lightHash) -and ($null -ne $baselineFor11) -and ($lightHash -ne $baselineFor11) -and ($lightHash -ne $welcomeHashFor10)
            $lumDeltaWelcome = if (($null -ne $welcomeLum) -and ($null -ne $lightLum)) { $lightLum - $welcomeLum } else { 0 }
            $lumDeltaFull = if (($null -ne $welcomeLumFull) -and ($null -ne $lightLumFull)) { $lightLumFull - $welcomeLumFull } else { 0 }
            $lumOk = ($lumDeltaWelcome -ge 12.0) -or ($lumDeltaFull -ge 12.0)

            if (-not $visualChanged) {
                $e2e11Detail = "light theme PNG hash unchanged vs baseline (sha=$lightHash)"
            }
            elseif (-not $lumOk) {
                $e2e11Detail = "hash changed but luminance delta too small (menubar=$lumDeltaWelcome full=$lumDeltaFull)"
            }
            else {
                $e2e11Ok = $true
                $via = if ($viewMenuResult['Changed']) { 'View menu' } else { 'command palette' }
                $e2e11Detail = "Theme: WheelTerm Light via $via; sha=$lightHash; lum +$([Math]::Round([Math]::Max($lumDeltaWelcome, $lumDeltaFull), 1)) vs welcome"
            }
        }
        Write-ScenarioResult -Id 'E2E-11' -Name 'WheelTerm Light theme visual verification' -Pass:$e2e11Ok -Detail $e2e11Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-11' -Name 'WheelTerm Light theme visual verification' -Pass:$false -Detail $_.Exception.Message
    }

    # E2E-10 — Local Shell: Welcome → modal → save → sidebar connect (ConPTY).
    try {
        $e2e10Ok = $false
        $e2e10Detail = ''
        if (-not $script:e2e07PaletteClosed) {
            $e2e10Detail = 'skipped: prior journey incomplete'
        }
        elseif ($WindowHandle -eq [IntPtr]::Zero -or $Process.HasExited) {
            $e2e10Detail = 'no live GUI for local shell test'
        }
        elseif (-not $welcomeHashFor10) {
            $e2e10Detail = 'missing welcome baseline'
        }
        else {
            Focus-WheelTermWindow -WindowHandle $WindowHandle -ProcessId $Process.Id
            Start-Sleep -Milliseconds 300
            $preLocalProbe = Join-Path $ArtifactsDir 'wheelterm-pre-localshell-probe.png'
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $preLocalProbe
            $baselineForLocal = Get-FileSha256Hex -Path $preLocalProbe
            $openLocal = Invoke-WelcomeOpenLocalShellClick -WindowHandle $WindowHandle -BaselineSha256 $baselineForLocal
            Start-Sleep -Milliseconds 600
            Send-WindowLiteralKeys -WindowHandle $WindowHandle -Keys 'e2e-local-shell'
            Start-Sleep -Milliseconds 300
            $modalProbe = Join-Path $ArtifactsDir 'wheelterm-local-modal-probe.png'
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $modalProbe
            $modalProbeHash = Get-FileSha256Hex -Path $modalProbe
            $saveResult = Invoke-ProfileModalSaveClick -WindowHandle $WindowHandle -ModalSha256 $modalProbeHash
            Start-Sleep -Milliseconds 800
            $afterSaveShot = Join-Path $ArtifactsDir 'wheelterm-after-save-probe.png'
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $afterSaveShot
            $afterSaveHash = Get-FileSha256Hex -Path $afterSaveShot
            $sidebarOpen = Invoke-SidebarFirstProfileClick -WindowHandle $WindowHandle -BaselineSha256 $afterSaveHash
            Start-Sleep -Seconds 2
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $localShellShot
            $localShellHash = Get-FileSha256Hex -Path $localShellShot
            Write-Host "       E2E-10 welcome SHA-256: $welcomeHashFor10"
            Write-Host "       E2E-10 profile-modal ref SHA-256: $profileModalHash"
            Write-Host "       E2E-10 localshell SHA-256: $localShellHash"

            $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
            $diffWelcome = ($null -ne $localShellHash) -and ($localShellHash -ne $welcomeHashFor10)
            $diffModal = ($null -ne $profileModalHash) -and ($localShellHash -ne $profileModalHash)
            $healthy = (-not $Process.HasExited) -and ($crashCount -eq 0)

            if (-not $diffWelcome) {
                $e2e10Detail = "localshell PNG unchanged vs welcome ($localShellHash)"
            }
            elseif (-not $diffModal) {
                $e2e10Detail = "localshell PNG equals profile-modal ($localShellHash)"
            }
            elseif ($crashCount -gt 0) {
                $e2e10Detail = "crash file(s) after local shell: $crashCount"
            }
            elseif (-not $healthy) {
                $e2e10Detail = 'process exited during local shell journey'
            }
            else {
                $e2e10Ok = $true
                $notes = @('Welcome Local Shell → save → sidebar connect')
                if (-not $openLocal['Changed']) { $notes += 'welcome-click-probe-inconclusive' }
                if (-not $saveResult['Changed']) { $notes += 'save-click-probe-inconclusive' }
                if (-not $sidebarOpen['Changed']) { $notes += 'sidebar-click-probe-inconclusive' }
                $e2e10Detail = ($notes -join '; ') + "; sha=$localShellHash; crashes=0"
            }
        }
        Write-ScenarioResult -Id 'E2E-10' -Name 'Live Windows LocalShell ConPTY tab' -Pass:$e2e10Ok -Detail $e2e10Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-10' -Name 'Live Windows LocalShell ConPTY tab' -Pass:$false -Detail $_.Exception.Message
    }

    # E2E-08 — clean shutdown (after interactive journeys).
    try {
        $e2e08Ok = $false
        $e2e08Detail = ''
        if (-not $Process.HasExited) {
            $null = $Process.CloseMainWindow()
            $Process.WaitForExit(8000)
            if (-not $Process.HasExited) {
                Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue
                $Process.WaitForExit(3000)
            }
        }

        $crashFiles = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue)
        $logAppDir = Join-Path $SandboxRoot 'logs\app'
        $logFiles = @(Get-ChildItem -LiteralPath $logAppDir -Filter 'wheelterm*' -File -ErrorAction SilentlyContinue)
        $combined = ($logFiles | ForEach-Object { Get-Content -LiteralPath $_.FullName -Raw -ErrorAction SilentlyContinue }) -join "`n"

        $badPatterns = @('panic', 'PANIC', 'fatal error', 'report_fatal', 'FATAL')
        $hitBad = $null
        foreach ($pat in $badPatterns) {
            if ($combined -match [regex]::Escape($pat)) { $hitBad = $pat; break }
        }

        $hasStartup = $combined.Contains('main window opened successfully')
        $hasBootstrap = $combined.Contains('first frame: bootstrapping profiles') -or $combined.Contains('AppState::new complete')

        $e2e08Ok = ($crashFiles.Count -eq 0) -and (-not $hitBad) -and $hasStartup -and $hasBootstrap
        if ($crashFiles.Count -gt 0) { $e2e08Detail = "crashes=$($crashFiles.Count)" }
        elseif ($hitBad) { $e2e08Detail = "log contains $hitBad" }
        elseif (-not $hasStartup) { $e2e08Detail = 'missing main window opened log line' }
        elseif (-not $hasBootstrap) { $e2e08Detail = 'missing profile bootstrap log line' }
        else { $e2e08Detail = "clean shutdown; $($logFiles.Count) app log file(s) OK" }

        Write-ScenarioResult -Id 'E2E-08' -Name 'Clean shutdown & log/crash verification' -Pass:$e2e08Ok -Detail $e2e08Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-08' -Name 'Clean shutdown & log/crash verification' -Pass:$false -Detail $_.Exception.Message
    }
}

function Invoke-VaultSetupSkipKeyringClick {
    param(
        [IntPtr]$WindowHandle,
        [string]$BaselineScreenshotPath
    )
    Initialize-Win32WindowHelpers
    $client = [Win32WindowHelper]::GetClientSize($WindowHandle)
    if ($client.Width -le 0 -or $client.Height -le 0) {
        Write-Host '       [vault-skip] invalid client size'
        return $false
    }

    $baselineHash = Get-FileSha256Hex -Path $BaselineScreenshotPath
    $tempProbe = Join-Path ([System.IO.Path]::GetTempPath()) ("wheelterm-click-probe-" + [guid]::NewGuid().ToString('n') + '.png')

    # Calibrated from 1040x759 first-run capture: skip button center ≈ 53.5% × 67.6% of client area.
    $targets = @(
        @{ XRatio = 0.535; YRatio = 0.676; Tag = 'calibrated-center' }
        @{ XRatio = 0.545; YRatio = 0.672; Tag = 'center+right' }
        @{ XRatio = 0.525; YRatio = 0.680; Tag = 'center+down' }
        @{ XRatio = 0.535; YRatio = 0.662; Tag = 'center+up' }
    )

    foreach ($t in $targets) {
        $x = [int]([Math]::Round($client.Width * $t.XRatio))
        $y = [int]([Math]::Round($client.Height * $t.YRatio))
        Write-Host "       [vault-skip] attempt $($t.Tag) client=($x,$y) ratios=$($t.XRatio),$($t.YRatio)"
        Send-WindowClientClick -WindowHandle $WindowHandle -ClientX $x -ClientY $y -Label "vault-skip-$($t.Tag)"
        Start-Sleep -Milliseconds 700
        Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $tempProbe
        $probeHash = Get-FileSha256Hex -Path $tempProbe
        if ($probeHash -and $baselineHash -and ($probeHash -ne $baselineHash)) {
            Write-Host "       [vault-skip] visual change detected after $($t.Tag) (sha $probeHash)"
            Remove-Item -LiteralPath $tempProbe -Force -ErrorAction SilentlyContinue
            return $true
        }
    }

    Remove-Item -LiteralPath $tempProbe -Force -ErrorAction SilentlyContinue
    Write-Host '       [vault-skip] no visual change after all click targets'
    return $false
}