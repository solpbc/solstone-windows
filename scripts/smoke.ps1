# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

# FlaUI smoke against the *installed* observer. Runs on the Windows build box only
# (live target). Three stages:
#   1. Build + publish the net48 FlaUI driver (Accessibility.dll in the publish
#      layout; see ../harness/README.md).
#   2. Launch the installed app in interactive Session 1.
#   3. Run the deterministic health/render driver directly in this script's own
#      session, then run the FlaUI/UIA Tier 1 pass separately as advisory.
#
# Run the script itself in the signed-in user's interactive session (an
# Interactive scheduled task), never over SSH: the app refuses /healthz from a
# Session 0 client, so the gate would fail a healthy build.
#
# The deterministic gate is the health oracle (Tier 0): poll /healthz until
# the selected readiness predicate passes, then require the per-view
# render beacon (Tier R). Tier 1 drives native chrome by AutomationId, but it is
# advisory and never decides SMOKE_OK/SMOKE_FAIL.
#
# Native proof runs on a shared box, so it puts back what it changes, pass or
# fail: it records the HKCU Run\Solstone login item and any running app before
# launch, then stops the instance it started, relaunches what was running (via a
# Session-1 task, as the launch itself is), and restores the login item. A fresh
# install must leave that item unchanged until explicit owner opt-in.
# The Uninstall entry and shortcuts that Setup.exe repoints, and the
# solstone: URL scheme the launched app registers, are not this script's:
# xtask brackets setup and smoke with
# scripts\native-proof-host-state.ps1, which puts those back. The app's data root
# (config, logs, segments) follows LOCALAPPDATA, and xtask runs this script with
# LOCALAPPDATA set to the proof root. The launch carries that value into the
# Session-1 task, which would otherwise start with the signed-in user's own and
# write into their real %LocalAppData%\Solstone.
#
# -FreshState: require ready/all-off with the first setup step intact. Native
# package proof selects this automatically; requires the full explicit proof
# argument set so it cannot silently use an existing owner's installed app.
#
# -FailInject: after the app reaches observing, stop the Windows Audio service so
# the (required) system-audio source faults, then assert the observer honestly
# leaves observing. Needs privilege to stop the service; if unavailable, the
# driver's --selftest still proves the drop-detection logic.
#
# ASCII-only by policy: Windows PowerShell 5.1 reads non-BOM .ps1 in the system
# codepage, so smart punctuation can corrupt and break parsing.

param(
    [switch]$FailInject,
    [switch]$FreshState,
    [int]$TimeoutSecs = 90,
    [int]$Tier1TimeoutSecs = 15,
    [switch]$SelftestOnly,
    [string]$AppExe,
    [string]$ExpectedVersion,
    [string]$ExpectedSha256,
    [switch]$DisableInstalledFallback,
    [string]$DotnetPath
)

$ErrorActionPreference = "Stop"

$ProofArgumentNames = @("AppExe", "ExpectedVersion", "ExpectedSha256", "DisableInstalledFallback")
$ProofArgumentCount = @($ProofArgumentNames | Where-Object { $PSBoundParameters.ContainsKey($_) }).Count
if ($ProofArgumentCount -ne 0 -and $ProofArgumentCount -ne $ProofArgumentNames.Count) {
    throw "native-proof smoke requires -AppExe, -ExpectedVersion, -ExpectedSha256, and -DisableInstalledFallback together"
}
$NativeProofMode = ($ProofArgumentCount -eq $ProofArgumentNames.Count)
if ($NativeProofMode -and [string]::IsNullOrWhiteSpace($DotnetPath)) {
    throw "native-proof smoke requires the resolver-selected -DotnetPath"
}
if ($NativeProofMode -and $SelftestOnly) {
    throw "native-proof smoke cannot use -SelftestOnly"
}

# The package proof uses a fresh isolated root. It must not manufacture consent
# merely to satisfy the observing or login-registration checks.
$ProveFreshState = [bool]$FreshState
if ($FreshState -and -not $NativeProofMode) {
    throw "-FreshState requires the explicit native-proof argument set and isolated root"
}
if ($ProveFreshState -and $FailInject) {
    throw "fresh all-off proof cannot use -FailInject; opt in to a source in a separate owner scenario"
}

$Root = Split-Path -Parent $PSScriptRoot
$Driver = Join-Path $Root "harness\driver\Driver.csproj"
$Contract = Join-Path $Root "automation-contract.json"
$Publish = Join-Path $Root "harness\driver\bin\publish"
$ContractJson = Get-Content -LiteralPath $Contract -Raw -Encoding UTF8 | ConvertFrom-Json
. (Join-Path $PSScriptRoot 'lib\health-pipe.ps1')
$ResolvedHealth = Resolve-SolstoneHealthEndpoint $ContractJson.endpoints.health
. (Join-Path $PSScriptRoot 'lib\smoke-fresh-gate.ps1')
$SegmentsRoot = Join-Path $env:LOCALAPPDATA 'Solstone\segments'

# Native proof uses only the resolver-selected dotnet. Default operator smoke
# retains its PATH/default-location discovery when no explicit path is supplied.
if (-not [string]::IsNullOrWhiteSpace($DotnetPath)) {
    if (-not [IO.Path]::IsPathRooted($DotnetPath) -or -not (Test-Path -LiteralPath $DotnetPath -PathType Leaf)) {
        throw "selected dotnet path is not one absolute file"
    }
    $Dotnet = $DotnetPath
} else {
    $Dotnet = "dotnet"
    if (-not (Get-Command dotnet -ErrorAction SilentlyContinue)) {
        $cand = "C:\Program Files\dotnet\dotnet.exe"
        if (Test-Path $cand) { $Dotnet = $cand } else { throw "dotnet SDK not found on PATH or at $cand" }
    }
}

Write-Host "=== build + publish the net48 driver ==="
& $Dotnet publish $Driver -c Release -o $Publish
if ($LASTEXITCODE -ne 0) { throw "driver publish failed" }
$DriverExe = Join-Path $Publish "solstone-driver.exe"
if (-not (Test-Path $DriverExe)) { throw "driver exe not found at $DriverExe" }

# Stage 0: pure-logic selftest (no live target) - proves the driver + its
# contract-parse / token-match / fail-inject decision logic.
Write-Host "=== driver --selftest (pure logic) ==="
& $DriverExe --selftest
if ($LASTEXITCODE -ne 0) { throw "driver --selftest failed ($LASTEXITCODE)" }
if ($SelftestOnly) { Write-Host "SMOKE_SELFTEST_OK"; exit 0 }

# The app answers /healthz only to a client it can confirm runs as its own
# account, and a Session 0 process (an SSH or service context) reads as another
# account. Run from there, the gate would fail a healthy build, so refuse first.
# Run this script as an Interactive scheduled task in the signed-in session.
if ((Get-Process -Id $PID).SessionId -eq 0) {
    throw "smoke must run in the signed-in user's interactive session, not Session 0 (SSH or a service): the app refuses /healthz from a client it cannot confirm as its own account. Run it as an Interactive scheduled task."
}

# Native proof accepts exactly one explicit app and verifies its identity before
# launch. It cannot enter the recursive installed-app fallback.
if ($NativeProofMode) {
    if (-not [IO.Path]::IsPathRooted($AppExe) -or -not (Test-Path -LiteralPath $AppExe -PathType Leaf)) {
        throw "native-proof AppExe is not one absolute file"
    }
    if ($ExpectedVersion -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$') {
        throw "native-proof ExpectedVersion is not canonical SemVer"
    }
    if ($ExpectedSha256 -notmatch '^[0-9a-f]{64}$') {
        throw "native-proof ExpectedSha256 must be 64 lowercase hex"
    }
    $ObservedSha256 = (Get-FileHash -LiteralPath $AppExe -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ObservedSha256 -ne $ExpectedSha256) {
        throw "native-proof explicit app SHA-256 does not match the finalized baseline"
    }
    # GetFullPath folds separators, so a joined path's forward slash still compares.
    $IsolatedApp = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA "Solstone\current\solstone-windows-app.exe"))
    if (-not [IO.Path]::GetFullPath($AppExe).Equals($IsolatedApp, [StringComparison]::OrdinalIgnoreCase) -or $env:LOCALAPPDATA -match '[%"]') {
        throw "native-proof AppExe is not the installed app under this script's LOCALAPPDATA; run the smoke through xtask's isolated proof root"
    }
} else {
    # Locate the installed app (Velopack per-user layout). This legacy discovery
    # remains available only to the default operator smoke.
    $AppExe = Join-Path $env:LOCALAPPDATA "Solstone\current\solstone-windows-app.exe"
    if (-not (Test-Path $AppExe)) {
        $found = Get-ChildItem (Join-Path $env:LOCALAPPDATA "Solstone") -Recurse -Filter "solstone-windows-app.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($found) { $AppExe = $found.FullName } else { throw "installed app not found under $env:LOCALAPPDATA\Solstone - run make package + install Setup.exe first" }
    }
}
Write-Host "app: $AppExe"

# Helper: register + fire a low-privilege scheduled task into the interactive
# Session 1 (the validated mechanism; an SSH/Session-0 process cannot start a GUI
# or drive UIA in Session 1 directly).
# Not `$args`: that is PowerShell's automatic variable, and a parameter by that
# name arrives empty, which silently dropped every argument passed here.
function Invoke-InSession1([string]$name, [string]$exe, [string]$arguments) {
    $start = (Get-Date).AddMinutes(5)
    $startDate = $start.ToString("MM/dd/yyyy", [System.Globalization.CultureInfo]::InvariantCulture)
    $startTime = $start.ToString("HH:mm", [System.Globalization.CultureInfo]::InvariantCulture)
    schtasks /Create /TN $name /TR "`"$exe`" $arguments" /SC ONCE /ST $startTime /SD $startDate /RL LIMITED /IT /F | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "could not create smoke task $name" }
    schtasks /Run /TN $name | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "could not start smoke task $name" }
}
function Remove-Task([string]$name) { schtasks /Delete /TN $name /F 2>$null | Out-Null }
function ConvertTo-PsSingleQuoted([string]$value) { return "'" + $value.Replace("'", "''") + "'" }

$RunSubKey = "Software\Microsoft\Windows\CurrentVersion\Run"
$RunValueName = "Solstone"
function Get-RunValue {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($RunSubKey)
    if ($null -eq $key) { return $null }
    try {
        if (@($key.GetValueNames()) -notcontains $RunValueName) { return $null }
        return [pscustomobject]@{
            Data = $key.GetValue($RunValueName, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            Kind = $key.GetValueKind($RunValueName)
        }
    } finally { $key.Dispose() }
}
function Set-RunValue($value) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($RunSubKey)
    try {
        if ($null -eq $value) { $key.DeleteValue($RunValueName, $false) }
        else { $key.SetValue($RunValueName, $value.Data, $value.Kind) }
    } finally { $key.Dispose() }
}
function Get-AppProcesses { return @(Get-CimInstance Win32_Process -Filter "Name = 'solstone-windows-app.exe'") }
function Measure-HealthOwner {
    if ($ResolvedHealth.Transport -eq 'named_pipe') {
        $probe = Invoke-SolstoneHealthRequest -Endpoint $ResolvedHealth -TimeoutMs 2000
        return Get-SmokeHealthPipeOwner -AppExe $AppExe -ServerPid $probe.ServerPid -Processes @(Get-AppProcesses)
    }
    Get-SmokeHealthOwner -AppExe $AppExe -Port $ResolvedHealth.Port -Processes @(Get-AppProcesses) -Listeners @(Get-NetTCPConnection -State Listen -ErrorAction Stop)
}
function Assert-HealthOwner {
    if ((Measure-HealthOwner) -ne $script:CandidatePid) { throw 'smoke health owner changed during the gate' }
}

# Native proof: record what the cleanup below puts back.
if ($NativeProofMode) {
    $OriginalRunValue = Get-RunValue
    $OriginalApps = @(Get-AppProcesses | Where-Object { $_.ExecutablePath } | ForEach-Object {
        [pscustomobject]@{ Exe = $_.ExecutablePath; CommandLine = $_.CommandLine }
    })
}
$SmokeExit = 0
$SmokeSkipped = $false
$SmokeFailure = $null
$AppReached = $false
try {
if ($ProveFreshState) { Assert-SmokeNoMedia $SegmentsRoot }
# Launch the observer in Session 1 with --open-view settings so the Settings
# webview actually opens -- the Tier-R render gate then polls /healthz for the
# per-view render beacon (views.settings == rendered). The single-instance mutex
# makes a second launch a no-op, so the harness must own a clean slate: any prior
# instance is killed below before launch (a stray holder would swallow the arg and
# the gate would time out, indistinguishable from a render failure).
Write-Host "=== ensure no prior instance holds the single-instance mutex ==="
# Get-Process|Stop-Process, NOT taskkill: under $ErrorActionPreference='Stop' a
# native command's stderr (taskkill's "process not found" when none is running)
# becomes a terminating NativeCommandError and aborts the smoke.
Get-Process solstone-windows-app -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2
Write-Host "=== launch observer in Session 1 (--open-view settings) ==="
$AppLaunchCmd = Join-Path $env:TEMP "solstone-smoke-app.cmd"
if (Test-Path $AppLaunchCmd) { Remove-Item $AppLaunchCmd -Force }
$AppLaunchLines = @("@echo off")
if ($NativeProofMode) {
    $AppLaunchLines += "set `"LOCALAPPDATA=$env:LOCALAPPDATA`""
}
$AppLaunchLines += "`"$AppExe`" --open-view settings"
Set-Content -Path $AppLaunchCmd -Value $AppLaunchLines -Encoding ASCII
Invoke-InSession1 "solstone-smoke-app" $AppLaunchCmd ""

if ($NativeProofMode) {
    $deadline = (Get-Date).AddSeconds($TimeoutSecs)
    $CandidatePid = $null
    do {
        try { $CandidatePid = Measure-HealthOwner } catch { $OwnerFailure = $_ }
        if ($null -ne $CandidatePid) { break }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    if ($null -eq $CandidatePid) { throw "candidate never owned health listener: $OwnerFailure" }
    Assert-HealthOwner
    $Readiness = (Invoke-SolstoneHealthRequest -Endpoint $ResolvedHealth -TimeoutMs 5000 -ExpectedPid $CandidatePid).Content | ConvertFrom-Json
    Assert-HealthOwner
    $ProveFreshState = Select-SmokeFreshState -Setup $Readiness.setup -RequestedFresh ([bool]$FreshState)
    if ($ProveFreshState -and $FailInject) { throw 'fresh all-off proof cannot use fail injection' }
}

$HealthDriverArgs = if ($ResolvedHealth.Transport -eq 'named_pipe') {
    @("--health-pipe", $ResolvedHealth.PipeName)
} else {
    @("--health-url", $ResolvedHealth.Url)
}
$GateArgs = @(
    "--contract", $Contract
) + $HealthDriverArgs + @(
    "--timeout-secs", "$TimeoutSecs",
    "--render-view", "settings",
    "--skip-tier1"
)
if ($ProveFreshState) { $GateArgs += "--fresh-state" }
if ($FailInject) {
    # Wait for observing, then kill system audio (stop the audio service), then
    # run the driver in --fail-inject mode to assert the honest drop.
    Write-Host "=== fail-inject: waiting for observing, then stopping Windows Audio ==="
    & $DriverExe @GateArgs
    if ($LASTEXITCODE -ne 0) { throw "precondition (reach observing + render) failed ($LASTEXITCODE)" }
    try { Stop-Service -Name Audiosrv -Force -ErrorAction Stop; Write-Host "stopped Audiosrv" }
    catch {
        # Exit 3 = SKIPPED, distinct from pass (0) and fail (1): a validation mode
        # that could not inject must not report green.
        $SmokeExit = 3
        $SmokeSkipped = $true
        throw "could not stop Audiosrv ($_): live fail-injection needs privilege; SKIPPED (exit 3) -- selftest covers the decision logic"
    }
    $GateArgs += "--fail-inject"
}

# Run the load-bearing gate directly in this script's session, which the check
# above keeps out of Session 0, so the gate can use the actual driver process
# exit instead of racing Task Scheduler's transient Last Result (0x00041301 =
# still running).
Write-Host "=== run health/render gate ==="
& $DriverExe @GateArgs
$GateExit = $LASTEXITCODE

# Restore audio if we stopped it.
if ($FailInject) { try { Start-Service -Name Audiosrv } catch {} }

if ($GateExit -ne 0) {
    $SmokeExit = $GateExit
    throw "gate exit $GateExit"
}

$AppReached = $true
if ($NativeProofMode) {
    Assert-HealthOwner
    if ($ProveFreshState) { Assert-SmokeNoMedia $SegmentsRoot }
    # Open About through the real secondary-launch path and require its exit.
    # A second render gate must still see fresh all-off state in that response.
    $AboutResult = Join-Path $env:TEMP 'solstone-smoke-about.exit'
    $AboutCmd = Join-Path $env:TEMP 'solstone-smoke-about.cmd'
    if (Test-Path -LiteralPath $AboutResult) { Remove-Item -LiteralPath $AboutResult -Force }
    $AboutLines = @('@echo off', "set `"LOCALAPPDATA=$env:LOCALAPPDATA`"", "`"$AppExe`" --open-view about", "echo %errorlevel% > `"$AboutResult`"")
    Set-Content -LiteralPath $AboutCmd -Value $AboutLines -Encoding ASCII
    Invoke-InSession1 'solstone-smoke-about' $AboutCmd ''
    $deadline = (Get-Date).AddSeconds($TimeoutSecs)
    while (-not (Test-Path -LiteralPath $AboutResult) -and (Get-Date) -lt $deadline) { Start-Sleep -Seconds 1 }
    if (-not (Test-Path -LiteralPath $AboutResult) -or (Get-Content -LiteralPath $AboutResult -Raw).Trim() -cne '0') {
        throw 'About secondary launch did not exit successfully'
    }
    Assert-HealthOwner
    $AboutArgs = @('--contract', $Contract) + $HealthDriverArgs + @('--timeout-secs', $TimeoutSecs, '--render-view', 'about', '--skip-tier1')
    if ($ProveFreshState) { $AboutArgs += '--fresh-state' }
    & $DriverExe @AboutArgs
    if ($LASTEXITCODE -ne 0) { throw "About fresh/render gate failed ($LASTEXITCODE)" }
    Assert-HealthOwner
    if ($ProveFreshState) { Assert-SmokeNoMedia $SegmentsRoot }
    $VersionGate = Join-Path $PSScriptRoot "lib\smoke-version-gate.ps1"
    . $VersionGate
    try {
        $HealthResponse = Invoke-SolstoneHealthRequest -Endpoint $ResolvedHealth -TimeoutMs 5000 -ExpectedPid $CandidatePid
    } catch {
        throw "native-proof launched app /healthz was unreachable after the health/render gate passed; inspect the launched Session-1 app and retry"
    }
    Assert-NativeProofHealthVersion -Body ([string]$HealthResponse.Content) -ExpectedVersion $ExpectedVersion

    # A fresh owner has not opted into sign-in startup. Preserve any unrelated
    # registration exactly; do not demand or create a login item for this copy.
    $RunValue = Get-RunValue
    if ($ProveFreshState) {
        if (-not (Test-SmokeRunValueEqual $OriginalRunValue $RunValue)) {
            throw 'native-proof fresh launch changed the sign-in registration before owner opt-in'
        }
    } else {
        $ExpectedRunCommand = '"' + $AppExe + '" --from-autostart'
        if ($null -eq $RunValue -or $RunValue.Data -cne $ExpectedRunCommand) {
            throw 'native-proof legacy launch did not register its installed login item'
        }
    }
}

if (-not $FailInject) {
    Write-Host "=== run Tier 1 FlaUI advisory in Session 1 ==="
    $Tier1Log = Join-Path $env:TEMP "solstone-smoke-tier1.log"
    $Tier1Err = Join-Path $env:TEMP "solstone-smoke-tier1.err"
    $Tier1Result = Join-Path $env:TEMP "solstone-smoke-tier1.exit"
    $Tier1Script = Join-Path $env:TEMP "solstone-smoke-tier1.ps1"
    foreach ($path in @($Tier1Log, $Tier1Err, $Tier1Result, $Tier1Script)) {
        if (Test-Path $path) { Remove-Item $path -Force }
    }

    # Each concatenated line is parenthesized: unparenthesized, a multi-line @()
    # splits 'a' + (b) + 'c' into three elements, so the script never parsed.
    $Tier1Lines = @(
        '$ErrorActionPreference = "Continue"',
        ('$p = Start-Process -FilePath ' + (ConvertTo-PsSingleQuoted $DriverExe) + ' -ArgumentList @("--contract",' + (ConvertTo-PsSingleQuoted $Contract) + ',"--tier1-only","--tier1-timeout-secs",' + (ConvertTo-PsSingleQuoted "$Tier1TimeoutSecs") + ') -Wait -PassThru -RedirectStandardOutput ' + (ConvertTo-PsSingleQuoted $Tier1Log) + ' -RedirectStandardError ' + (ConvertTo-PsSingleQuoted $Tier1Err)),
        ('("exit={0}" -f $p.ExitCode) | Set-Content -Path ' + (ConvertTo-PsSingleQuoted $Tier1Result) + ' -Encoding ASCII')
    )
    Set-Content -Path $Tier1Script -Value $Tier1Lines -Encoding ASCII
    Invoke-InSession1 "solstone-smoke-tier1" "powershell.exe" "-NoProfile -ExecutionPolicy Bypass -File `"$Tier1Script`""

    $deadline = (Get-Date).AddSeconds($Tier1TimeoutSecs + 20)
    while ((Get-Date) -lt $deadline -and -not (Test-Path $Tier1Result)) {
        Start-Sleep -Seconds 1
    }

    if (Test-Path $Tier1Log) { Write-Host "--- tier1 advisory log ---"; Get-Content $Tier1Log; Write-Host "--- end tier1 advisory log ---" }
    if (Test-Path $Tier1Err) {
        $err = Get-Content $Tier1Err
        if ($err) { Write-Host "--- tier1 advisory stderr ---"; $err; Write-Host "--- end tier1 advisory stderr ---" }
    }
    if (Test-Path $Tier1Result) {
        $tier1Exit = Get-Content $Tier1Result | Select-Object -First 1
        if ($tier1Exit -ne "exit=0") { Write-Warning "Tier 1 advisory did not pass ($tier1Exit); health/render gate already passed" }
    } else {
        Write-Warning "Tier 1 advisory did not finish before the advisory timeout; health/render gate already passed"
        schtasks /End /TN "solstone-smoke-tier1" 2>$null | Out-Null
    }
    Remove-Task "solstone-smoke-tier1"
}
} catch {
    $SmokeFailure = "$_"
    if ($SmokeExit -eq 0) { $SmokeExit = 1 }
}

# Cleanup runs pass or fail. Remove-Task is best-effort (the task may never
# have been created); the native-proof restore is checked.
$ErrorActionPreference = "Continue"
schtasks /End /TN "solstone-smoke-tier1" 2>$null | Out-Null
Remove-Task "solstone-smoke-tier1"
Remove-Task "solstone-smoke-app"
Remove-Task "solstone-smoke-about"
if ($FailInject) { try { Start-Service -Name Audiosrv } catch {} }
if ($NativeProofMode) {
    $CleanupErrors = @()
    # The proof root is fresh per run, so its path identifies our instance exactly.
    $Launched = @(Get-AppProcesses | Where-Object { $_.ExecutablePath -and ([string]$_.ExecutablePath).Equals($AppExe, [StringComparison]::OrdinalIgnoreCase) })
    foreach ($p in $Launched) { Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue }
    $deadline = (Get-Date).AddSeconds(15)
    while ((Get-Date) -lt $deadline -and @(Get-AppProcesses | Where-Object { $_.ProcessId -in $Launched.ProcessId }).Count -gt 0) {
        Start-Sleep -Seconds 1
    }
    if ($AppReached -and $Launched.Count -eq 0) {
        # The gate saw the app serving /healthz, so an empty match is a failed lookup, not a clean exit.
        $CleanupErrors += "could not identify the launched app by its path to stop it"
    }
    if (@(Get-AppProcesses | Where-Object { $_.ProcessId -in $Launched.ProcessId -or ([string]$_.ExecutablePath).Equals($AppExe, [StringComparison]::OrdinalIgnoreCase) }).Count -gt 0) {
        $CleanupErrors += "the launched app did not exit"
    }
    try { if ($ProveFreshState) { Assert-SmokeNoMedia $SegmentsRoot } } catch { $CleanupErrors += "$_" }
    try {
        if ($ProveFreshState -and -not (Test-SmokeRunValueEqual $OriginalRunValue (Get-RunValue))) {
            $CleanupErrors += 'fresh app changed the sign-in registration before shutdown'
        }
    } catch { $CleanupErrors += "could not inspect sign-in registration after shutdown: $_" }
    $i = 0
    foreach ($app in $OriginalApps) {
        $i++
        $appArgs = if ($app.CommandLine -match '^\s*(?:"[^"]*"|\S+)\s*(?<rest>.*)$') { $Matches.rest } else { "" }
        try { Invoke-InSession1 "solstone-smoke-relaunch-$i" $app.Exe $appArgs }
        catch { $CleanupErrors += "could not relaunch $($app.Exe): $_" }
    }
    if ($OriginalApps.Count -gt 0) {
        Start-Sleep -Seconds 5
        for ($j = 1; $j -le $i; $j++) { Remove-Task "solstone-smoke-relaunch-$j" }
        foreach ($app in $OriginalApps) {
            if (@(Get-AppProcesses | Where-Object { $_.ExecutablePath -eq $app.Exe }).Count -eq 0) {
                $CleanupErrors += "relaunched $($app.Exe) is not running"
            }
        }
    }
    # Restore the login item last, after any relaunched copy has re-ensured its own.
    try { Set-RunValue $OriginalRunValue } catch { $CleanupErrors += "could not restore HKCU Run\${RunValueName}: $_" }
    $RestoredRunValue = Get-RunValue
    if (-not (Test-SmokeRunValueEqual $OriginalRunValue $RestoredRunValue)) {
        $CleanupErrors += "HKCU Run\$RunValueName did not return to its original value"
    }
    if ($CleanupErrors.Count -gt 0) {
        $CleanupMessage = "native-proof cleanup failed: " + ($CleanupErrors -join "; ")
        $SmokeFailure = if ($null -eq $SmokeFailure) { $CleanupMessage } else { "$SmokeFailure; $CleanupMessage" }
        $SmokeExit = 1
        $SmokeSkipped = $false
    }
}

if ($null -ne $SmokeFailure) {
    if ($SmokeSkipped) { Write-Warning $SmokeFailure } else { Write-Host "SMOKE_FAIL ($SmokeFailure)" }
    exit $SmokeExit
}
Write-Host "SMOKE_OK"
exit 0
