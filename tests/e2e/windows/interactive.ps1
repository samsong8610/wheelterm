# WheelTerm Windows interactive GUI journeys (E2E-06 .. E2E-08).
# Dot-sourced from smoke.ps1 after Win32 helpers are loaded.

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
        return
    }

    $vaultPath = Join-Path $SandboxRoot 'secrets.vault.json'
    $crashDir = Join-Path $SandboxRoot 'logs\crashes'
    $firstRunHash = Get-FileSha256Hex -Path $FirstRunScreenshotPath
    $welcomeShot = Join-Path $ArtifactsDir 'wheelterm-windows-welcome.png'
    $paletteShot = Join-Path $ArtifactsDir 'wheelterm-windows-palette.png'
    $script:e2e06ModalDismissed = $false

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
            $probePalette = Join-Path ([System.IO.Path]::GetTempPath()) ("wheelterm-palette-probe-" + [guid]::NewGuid().ToString('n') + '.png')
            $openedVia = $null

            Send-WindowPaletteHotkey -WindowHandle $WindowHandle | Out-Null
            Start-Sleep -Milliseconds 900
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $probePalette
            $probeHash = Get-FileSha256Hex -Path $probePalette
            if ($probeHash -and ($probeHash -ne $welcomeHashFor07)) {
                $openedVia = 'Ctrl+Shift+P'
            }
            else {
                Write-Host '       [E2E-07] hotkey did not change pixels; trying status-bar Cmd+Palette chip'
                Invoke-StatusBarCmdPaletteClick -WindowHandle $WindowHandle | Out-Null
                Start-Sleep -Milliseconds 900
                Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $probePalette
                $probeHash = Get-FileSha256Hex -Path $probePalette
                if ($probeHash -and ($probeHash -ne $welcomeHashFor07)) {
                    $openedVia = 'status-bar Cmd+Palette (hotkey injection failed on runner)'
                }
            }

            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $paletteShot
            $paletteHash = Get-FileSha256Hex -Path $paletteShot
            Remove-Item -LiteralPath $probePalette -Force -ErrorAction SilentlyContinue
            Write-Host "       E2E-07 welcome SHA-256: $welcomeHashFor07"
            Write-Host "       E2E-07 palette SHA-256: $paletteHash"
            if ($openedVia) { Write-Host "       E2E-07 opened via: $openedVia" }

            $visualChanged = ($null -ne $paletteHash) -and ($paletteHash -ne $welcomeHashFor07)
            $hotkeyWorked = ($openedVia -eq 'Ctrl+Shift+P')
            Send-WindowEscapeKey -WindowHandle $WindowHandle
            Start-Sleep -Milliseconds 500
            $Process.Refresh()
            $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
            $healthy = (-not $Process.HasExited) -and ($crashCount -eq 0)

            if (-not $visualChanged) {
                $e2e07Detail = "command palette did not open (palette SHA-256 equals welcome: $paletteHash)"
            }
            elseif (-not $hotkeyWorked) {
                $e2e07Detail = "palette visible via status bar only — Ctrl+Shift+P did not change pixels on runner (sha=$paletteHash)"
            }
            elseif (-not $healthy) {
                $e2e07Detail = "after Escape: exited=$($Process.HasExited); crashes=$crashCount"
            }
            else {
                $e2e07Ok = $true
                $e2e07Detail = "palette via Ctrl+Shift+P (hash changed); Escape OK; sha=$paletteHash"
            }
        }
        Write-ScenarioResult -Id 'E2E-07' -Name 'Command palette (Ctrl+Shift+P) & Escape' -Pass:$e2e07Ok -Detail $e2e07Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-07' -Name 'Command palette (Ctrl+Shift+P) & Escape' -Pass:$false -Detail $_.Exception.Message
    }

    # E2E-08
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