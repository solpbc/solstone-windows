# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

Add-Type -AssemblyName System.Drawing -ErrorAction Stop

function Assert-CaptureImage($path, $theme) {
    $image = [Drawing.Bitmap]::FromFile($path)
    try {
        if ($image.RawFormat.Guid -ne [Drawing.Imaging.ImageFormat]::Png.Guid -or
            $image.Width -lt 100 -or $image.Height -lt 100) { throw "invalid PNG: $path" }
        # Sample inside the client area, away from the frame and caption.
        # The About background changes with the hour. Even its deepest light
        # ground (~0.49) is brighter than the daytime dark ground (~0.19).
        $light = 0
        $dark = 0
        for ($i = 5; $i -lt 95; $i += 2) {
            for ($j = 12; $j -lt 95; $j += 2) {
                $pixel = $image.GetPixel([int]($image.Width*$i/100), [int]($image.Height*$j/100))
                if ($pixel.GetBrightness() -gt 0.35) { $light++ } else { $dark++ }
            }
        }
        if (!$light -or !$dark -or (($light -gt $dark) -ne ($theme -eq 'light'))) {
            throw "blank or unexpected $theme image: $path"
        }
    } finally { $image.Dispose() }
}

function Save-View($app, $exe, $endpoint, $view, $path, $timeout) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $why = 'no rendered view'
    do {
        $app.Refresh()
        if ($app.HasExited) { throw "app exited before rendering $view" }
        $handle = $app.MainWindowHandle
        try {
            if ($app.Path -ne $exe) { throw "unexpected app process for $view" }
            if ($endpoint.Transport -eq 'tcp') {
                $listeners = @(Get-NetTCPConnection -LocalPort $endpoint.Port -State Listen)
                if (!$listeners.Count -or @($listeners | Where-Object OwningProcess -ne $app.Id).Count) {
                    throw 'wrong health listener'
                }
            }
            $report = Invoke-SolstoneHealthRequest -Endpoint $endpoint -TimeoutMs 2000 -ExpectedPid $app.Id
            $state = ($report.Content | ConvertFrom-Json).views.$view
            if ($state -is [string] -and $state -ceq 'rendered') {
                if ($handle -ne [IntPtr]::Zero) { break }
                $why = 'no visible window'
            }
        } catch { $why = "$_" }
        Start-Sleep -Milliseconds 300
    } while ($timer.Elapsed.TotalSeconds -lt $timeout)
    if ($timer.Elapsed.TotalSeconds -ge $timeout) { throw "$view timed out: $why" }

    if (![CaptureWindow]::SetWindowPos($handle, [IntPtr](-1), 0, 0, 0, 0, 3)) { throw "cannot raise $view" }
    [void][CaptureWindow]::SetForegroundWindow($handle)
    Start-Sleep -Milliseconds 900
    $app.Refresh()
    if ($app.HasExited -or $app.MainWindowHandle -ne $handle) { throw "lost $view window" }
    $rect = New-Object Drawing.Rectangle
    if (![CaptureWindow]::GetWindowRect($handle, [ref]$rect)) { throw "cannot measure $view" }
    # GetWindowRect writes right and bottom into the last two fields.
    $rect.Width -= $rect.X
    $rect.Height -= $rect.Y
    if (![Windows.Forms.SystemInformation]::VirtualScreen.Contains($rect)) {
        throw "$view is outside the desktop"
    }
    if (![CaptureWindow]::Visible($handle, $rect)) { throw "$view is covered" }
    $image = New-Object Drawing.Bitmap($rect.Width, $rect.Height)
    try {
        $graphics = [Drawing.Graphics]::FromImage($image)
        try { $graphics.CopyFromScreen($rect.Location, [Drawing.Point]::Empty, $image.Size) }
        finally { $graphics.Dispose() }
        if ($app.HasExited -or ![CaptureWindow]::Visible($handle, $rect)) { throw "lost $view during capture" }
        $image.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $image.Dispose() }
}

function Invoke-ViewCapture($exe, $stage, $theme, $timeout) {
    $ErrorActionPreference = 'Stop'
    try {
        Add-Type -AssemblyName System.Windows.Forms
        Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class CaptureWindow {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out System.Drawing.Rectangle r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int height, uint flags);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(System.Drawing.Point point);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint flags);
  // Keyboard focus can remain on the shell even when the app is on top.
  public static bool Visible(IntPtr h, System.Drawing.Rectangle rect) {
    for (int x = 1; x <= 9; x++)
      for (int y = 1; y <= 9; y++) {
        var p = new System.Drawing.Point(rect.Left + x * rect.Width / 10, rect.Top + y * rect.Height / 10);
        if (GetAncestor(WindowFromPoint(p), 2) != h) return false;
      }
    return true;
  }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
        [void][CaptureWindow]::SetProcessDPIAware()
        . "$PSScriptRoot\health-pipe.ps1"
        $contract = Get-Content "$PSScriptRoot\..\..\automation-contract.json" -Raw -Encoding UTF8 | ConvertFrom-Json
        $endpoint = Resolve-SolstoneHealthEndpoint $contract.endpoints.health
        foreach ($view in 'settings','about') {
            $path = "$stage\$view-$theme.png"
            $app = Start-Process -FilePath $exe -ArgumentList '--open-view',$view -PassThru
            try {
                Save-View $app $exe $endpoint $view $path $timeout
                Assert-CaptureImage $path $theme
            } finally {
                if (!$app.HasExited) {
                    $app.Kill()
                    if (!$app.WaitForExit(5000)) { throw 'capture app did not exit' }
                }
                $app.Dispose()
            }
        }
    } catch {
        Set-Content -LiteralPath "$stage\failure" -Value "$_"
        throw
    }
}
