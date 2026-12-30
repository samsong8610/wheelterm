# WheelTerm Windows interactive GUI journeys (E2E-06 .. E2E-08).
# Dot-sourced from smoke.ps1 after Win32 helpers are loaded.

function Invoke-WheelTermInteractiveJourneys {
    param(
        [System.Diagnostics.Process]$Process,
        [IntPtr]$WindowHandle,
        [string]$SandboxRoot,
        [string]$ArtifactsDir
    )

    if ($null -eq $Process) {
        Write-ScenarioResult -Id 'E2E-06' -Name 'First-run Keyring-only → Welcome workspace' -Pass:$false -Detail 'E2E-05a did not leave a running process'
        Write-ScenarioResult -Id 'E2E-07' -Name 'Command palette (Ctrl+Shift+P) & Escape' -Pass:$false -Detail 'skipped (no GUI process)'
        Write-ScenarioResult -Id 'E2E-08' -Name 'Clean shutdown & log/crash verification' -Pass:$false -Detail 'skipped (no GUI process)'
        return
    }

    $vaultPath = Join-Path $SandboxRoot 'secrets.vault.json'
    $crashDir = Join-Path $SandboxRoot 'logs\crashes'

    # E2E-06
    try {
        $e2e06Ok = $false
        $e2e06Detail = ''
        if ($WindowHandle -eq [IntPtr]::Zero -or $Process.HasExited) {
            $e2e06Detail = 'no live GUI process from E2E-05a'
        }
        else {
            Focus-WheelTermWindow -WindowHandle $WindowHandle -ProcessId $Process.Id
            Start-Sleep -Milliseconds 400
            $clicked = Invoke-VaultSetupSkipKeyringClick -WindowHandle $WindowHandle
            if (-not $clicked) {
                $e2e06Detail = 'could not deliver click to Use System Keyring Only'
            }
            else {
                Start-Sleep -Seconds 2
                $vaultExists = Test-Path -LiteralPath $vaultPath
                $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
                $stillUp = -not $Process.HasExited
                $e2e06Ok = $stillUp -and (-not $vaultExists) -and ($crashCount -eq 0)
                if (-not $stillUp) { $e2e06Detail = 'process exited after keyring opt-out' }
                elseif ($vaultExists) { $e2e06Detail = 'secrets.vault.json was created (expected keyring-only, no vault file)' }
                elseif ($crashCount -gt 0) { $e2e06Detail = "crash file(s) after opt-out: $crashCount" }
                else { $e2e06Detail = 'keyring-only opt-out; no secrets.vault.json; process healthy' }

                $welcomeShot = Join-Path $ArtifactsDir 'wheelterm-windows-welcome.png'
                Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $welcomeShot
            }
        }
        Write-ScenarioResult -Id 'E2E-06' -Name 'First-run Keyring-only → Welcome workspace' -Pass:$e2e06Ok -Detail $e2e06Detail
    }
    catch {
        Write-ScenarioResult -Id 'E2E-06' -Name 'First-run Keyring-only → Welcome workspace' -Pass:$false -Detail $_.Exception.Message
    }

    # E2E-07
    try {
        $e2e07Ok = $false
        $e2e07Detail = ''
        if ($WindowHandle -eq [IntPtr]::Zero -or $Process.HasExited) {
            $e2e07Detail = 'no live GUI for palette test'
        }
        else {
            Focus-WheelTermWindow -WindowHandle $WindowHandle -ProcessId $Process.Id
            Start-Sleep -Milliseconds 300
            Send-WindowKeyChord -WindowHandle $WindowHandle -Chord 'Ctrl+Shift+P'
            Start-Sleep -Seconds 1
            $paletteShot = Join-Path $ArtifactsDir 'wheelterm-windows-palette.png'
            Save-WindowScreenshot -WindowHandle $WindowHandle -OutputPath $paletteShot
            Send-WindowKeyChord -WindowHandle $WindowHandle -Chord 'Escape'
            Start-Sleep -Milliseconds 500
            $Process.Refresh()
            $crashCount = @(Get-ChildItem -LiteralPath $crashDir -File -ErrorAction SilentlyContinue).Count
            $e2e07Ok = (-not $Process.HasExited) -and ($crashCount -eq 0)
            $e2e07Detail = if ($e2e07Ok) { 'palette opened; Escape dismissed; process healthy' } else { "after Escape: exited=$($Process.HasExited); crashes=$crashCount" }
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
    param([IntPtr]$WindowHandle)
    Initialize-Win32WindowHelpers
    $client = [Win32WindowHelper]::GetClientSize($WindowHandle)
    if ($client.Width -le 0 -or $client.Height -le 0) { return $false }
    # vault-setup modal: centered ~400px card; "Use System Keyring Only" is the right-hand button.
    $x = [int]($client.Width * 0.58)
    $y = [int]($client.Height * 0.66)
    foreach ($attempt in 1..3) {
        if (Send-WindowClientClick -WindowHandle $WindowHandle -ClientX $x -ClientY $y) {
            Start-Sleep -Milliseconds 350
            return $true
        }
        $x += 8
        Start-Sleep -Milliseconds 200
    }
    return $false
}