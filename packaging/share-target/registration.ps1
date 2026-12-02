# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc
param([Parameter(Mandatory)][ValidateSet('Register','Repair','Remove')][string]$Action)
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Version.Build -lt 19041) { exit 0 }

$name = 'SolPBC.Solstone.ShareTarget'
$publisher = 'CN=sol pbc, O=sol pbc, L=Commerce City, S=Colorado, C=US'
$root = [IO.Path]::GetFullPath($PSScriptRoot).TrimEnd('\')
$msix = 'solstone-share-target.msix'
$manager = [Windows.Management.Deployment.PackageManager,Windows.Management.Deployment,ContentType=WindowsRuntime]::new()

function Get-Registration {
    $installed = Get-AppxPackage -Name $name -Publisher $publisher
    if ($installed) {
        $entry = $manager.FindPackageForUser('', $installed.PackageFullName)
        [pscustomobject]@{
            FullName = $installed.PackageFullName
            Version = [version]$installed.Version
            ExternalPath = $entry.EffectiveExternalPath.TrimEnd('\')
        }
    }
}

$before = Get-Registration
if ($Action -eq 'Remove') {
    if ($before -and $before.ExternalPath -eq $root) {
        Remove-AppxPackage -Package $before.FullName
    }
    return
}
if ($Action -eq 'Repair' -and $before -and $before.ExternalPath -ne $root -and
    (Test-Path -LiteralPath (Join-Path $before.ExternalPath 'solstone-share-target.exe') -PathType Leaf) -and
    (Test-Path -LiteralPath (Join-Path $before.ExternalPath 'solstone-windows-app.exe') -PathType Leaf)) {
    return
}

$path = Join-Path $root $msix
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($path)
try {
    $reader = New-Object IO.StreamReader($archive.GetEntry('AppxManifest.xml').Open())
    try { $manifest = [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
} finally { $archive.Dispose() }
if ($manifest.Package.Identity.Name -ne $name -or $manifest.Package.Identity.Publisher -ne $publisher) {
    throw 'Unexpected Share Target package identity.'
}
$version = [version]$manifest.Package.Identity.Version
if ($before -and $before.Version -eq $version -and $before.ExternalPath -eq $root) { return }

# A same-version add can leave the old external root registered. Remove that
# registration only after locating its recovery package, when the old root exists.
$oldPackage = $null
$removed = $false
if ($before -and $before.Version -eq $version) {
    $oldPackage = Join-Path $before.ExternalPath $msix
    if ((Test-Path -LiteralPath (Join-Path $before.ExternalPath 'solstone-share-target.exe') -PathType Leaf) -and
        !(Test-Path -LiteralPath $oldPackage -PathType Leaf)) {
        throw 'The previous Share Target package is unavailable for recovery.'
    }
    # Validate a replacement before disturbing an otherwise usable registration.
    if ((Get-AuthenticodeSignature -LiteralPath $path).Status -ne 'Valid') {
        throw 'The replacement Share Target package signature is invalid.'
    }
    Remove-AppxPackage -Package $before.FullName
    $removed = $true
}
try {
    Add-AppxPackage -Path $path -ExternalLocation $root -ForceUpdateFromAnyVersion
    $after = Get-Registration
    if (!$after -or $after.Version -ne $version -or $after.ExternalPath -ne $root) {
        throw 'Windows did not register the selected Share Target location.'
    }
} catch {
    if ($removed -and (Test-Path -LiteralPath $oldPackage -PathType Leaf)) {
        Add-AppxPackage -Path $oldPackage -ExternalLocation $before.ExternalPath -ForceUpdateFromAnyVersion
    }
    throw
}
