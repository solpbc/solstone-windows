# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

# The caller owns theme changes and publication, even on task timeout.
param(
    [ValidateRange(1, 3600)][int]$TimeoutSecs = 90,
    [string]$OutputDir = "",
    [string]$AppExe = ""
)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\lib\screenshot.ps1"
if (!$OutputDir) { $OutputDir = "$PSScriptRoot\..\target\screenshots" }
$OutputDir = (New-Item -Path $OutputDir -ItemType Directory -Force).FullName
$done = Join-Path $OutputDir 'DONE'
if (Test-Path -LiteralPath $done -PathType Container) { throw "expected a file at $done" }
if (Test-Path -LiteralPath $done) { Remove-Item -LiteralPath $done -Force }

if (!$PSBoundParameters.ContainsKey('AppExe')) {
    $installed = Join-Path $env:LOCALAPPDATA 'Solstone'
    $AppExe = Join-Path $installed 'current\solstone-windows-app.exe'
    if (!(Test-Path -LiteralPath $AppExe -PathType Leaf)) {
        $AppExe = (Get-ChildItem -LiteralPath $installed -File -Recurse -Filter 'solstone-windows-app.exe' |
            Select-Object -First 1).FullName
    }
}
if (!$AppExe -or !(Test-Path -LiteralPath $AppExe -PathType Leaf)) {
    throw "app exe not found - pass -AppExe <path> or install the app first"
}
$AppExe = (Get-Item -LiteralPath $AppExe).FullName
Write-Host "screenshot: app = $AppExe"

function Invoke-CaptureTask($theme) {
    $task = "solstone-screenshot-$([guid]::NewGuid())"
    $library = "$PSScriptRoot\lib\screenshot.ps1"
    $command = ". '$($library.Replace("'","''"))'`r`nInvoke-ViewCapture '$($AppExe.Replace("'","''"))' '$($stage.Replace("'","''"))' $theme $TimeoutSecs"
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command))
    $action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-WindowStyle Hidden -NoProfile -ExecutionPolicy Bypass -EncodedCommand $encoded"
    $principal = New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Limited
    Register-ScheduledTask -TaskName $task -Action $action -Principal $principal | Out-Null
    try {
        Start-ScheduledTask -TaskName $task
        $timer = [Diagnostics.Stopwatch]::StartNew()
        do {
            Start-Sleep -Milliseconds 500
            if ((Get-ScheduledTask -TaskName $task).State -eq 'Ready') {
                $info = Get-ScheduledTaskInfo -TaskName $task
                if ($info.LastRunTime.Year -le 2000 -or $info.LastTaskResult -in 0x41301,0x41303,0x41325) { continue }
                if ($info.LastTaskResult -ne 0 -or (Test-Path -LiteralPath "$stage\failure")) {
                    $why = Get-Content -LiteralPath "$stage\failure" -ErrorAction SilentlyContinue
                    throw "$theme screenshot task failed ($($info.LastTaskResult)) $why"
                }
                return
            }
        } while ($timer.Elapsed.TotalSeconds -lt (2 * $TimeoutSecs + 30))
        throw "$theme screenshot task timed out"
    } finally {
        Stop-ScheduledTask -TaskName $task
        $timer = [Diagnostics.Stopwatch]::StartNew()
        while ((Get-ScheduledTask -TaskName $task).State -in 'Running','Queued') {
            if ($timer.Elapsed.TotalSeconds -gt 10) { throw "could not stop $task" }
            Start-Sleep -Milliseconds 200
        }
        Unregister-ScheduledTask -TaskName $task -Confirm:$false
    }
}

$stage = (New-Item -ItemType Directory -Path (Join-Path $OutputDir ([guid]::NewGuid()))).FullName
try {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\Microsoft\Windows\CurrentVersion\Themes\Personalize')
    $saved = @{}
    try {
        foreach ($name in 'AppsUseLightTheme','SystemUsesLightTheme') {
            $saved[$name] = if ($key.GetValueNames() -contains $name) {
                @{ Value = $key.GetValue($name, $null, 'DoNotExpandEnvironmentNames'); Kind = $key.GetValueKind($name) }
            }
        }
        foreach ($theme in 'light','dark') {
            foreach ($name in $saved.Keys) { $key.SetValue($name, [int]($theme -eq 'light'), 'DWord') }
            Invoke-CaptureTask $theme
        }
    } finally {
        $failures = @()
        foreach ($name in $saved.Keys) {
            try {
                $old = $saved[$name]
                if (!$old) { $key.DeleteValue($name, $false) }
                else { $key.SetValue($name, $old.Value, $old.Kind) }
            } catch { $failures += "$name $_" }
        }
        $key.Dispose()
        if ($failures) { throw "theme restore failed: $failures" }
    }
    $images = foreach ($theme in 'light','dark') {
        foreach ($view in 'settings','about') {
            $file = "$view-$theme.png"
            Assert-CaptureImage "$stage\$file" $theme
            if (Test-Path -LiteralPath "$OutputDir\$file" -PathType Container) { throw "expected a file at $OutputDir\$file" }
            @{ File = $file; Theme = $theme }
        }
    }
    foreach ($image in $images) {
        $file = $image.File
        Move-Item -LiteralPath "$stage\$file" -Destination "$OutputDir\$file" -Force
        Assert-CaptureImage "$OutputDir\$file" $image.Theme
        Write-Host "$OutputDir\$file"
    }
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
Set-Content -LiteralPath $done -Value 'ok' -Encoding ASCII
Write-Host "SCREENSHOT_OK"
