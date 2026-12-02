# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc
param([Parameter(Mandatory)][string]$Stage, [Parameter(Mandatory)][version]$Version,
      [Parameter(Mandatory)][string]$SdkLib)
$ErrorActionPreference = 'Stop'
$kit = Split-Path (Split-Path $SdkLib -Parent) -Parent
$sdk = Split-Path $SdkLib -Leaf
$net = Join-Path ([Environment]::GetFolderPath('Windows')) 'Microsoft.NET\Framework64\v4.0.30319'
$metadata = Join-Path $kit "UnionMetadata\$sdk\Windows.winmd"
$makeappx = Join-Path $kit "bin\$sdk\x64\makeappx.exe"
$stage = [IO.Path]::GetFullPath($Stage)
$here = $PSScriptRoot
$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $references = @($metadata, "$net\System.Runtime.dll", "$net\System.Runtime.WindowsRuntime.dll",
        "$net\System.Runtime.InteropServices.WindowsRuntime.dll", "$net\System.Windows.Forms.dll",
        "System.IO.Compression.dll", "$net\System.Drawing.dll", "$net\System.Web.Extensions.dll")
    $argsForCsc = @('/nologo','/target:winexe','/platform:x64','/optimize+','/utf8output',
        "/win32manifest:$here\receiver.manifest", "/win32icon:$here\..\..\src-tauri\icons\icon.ico", "/out:$stage\solstone-share-target.exe")
    foreach ($reference in $references) { $argsForCsc += "/reference:$reference" }
    & "$net\csc.exe" @argsForCsc "$here\Custody.cs" "$here\ShareImages.cs" "$here\ShareHtml.cs" "$here\ShareContent.cs" "$here\AppleJournalShare.cs" "$here\ShareStorage.cs" "$here\ShareNote.cs" "$here\ShareTarget.cs"
    if ($LASTEXITCODE -ne 0) { throw 'Share Target compilation failed' }

    $manifest = [xml](Get-Content -Raw -LiteralPath "$here\AppxManifest.xml")
    $manifest.Package.Identity.Version = "$($Version.Major).$($Version.Minor).$($Version.Build).0"
    $manifest.Save("$work\AppxManifest.xml")
    $assets = Join-Path $work 'ShareAssets'
    New-Item -ItemType Directory -Path $assets | Out-Null
    Add-Type -AssemblyName System.Drawing
    $image = [Drawing.Image]::FromFile((Join-Path $here '..\..\src-tauri\icons\icon.png'))
    try {
        foreach ($asset in @(@('StoreLogo',50),@('Logo',150),@('SmallLogo',44))) {
            $bitmap = New-Object Drawing.Bitmap($image,[Drawing.Size]::new($asset[1],$asset[1]))
            try { $bitmap.Save((Join-Path $assets ($asset[0]+'.png')),[Drawing.Imaging.ImageFormat]::Png) }
            finally { $bitmap.Dispose() }
        }
    } finally { $image.Dispose() }
    $installedAssets = New-Item -ItemType Directory -Path (Join-Path $stage 'ShareAssets') -Force
    Get-ChildItem -LiteralPath $assets -File | Copy-Item -Destination $installedAssets.FullName -Force
    Copy-Item -LiteralPath "$here\registration.ps1" -Destination "$stage\solstone-share-registration.ps1"
    & $makeappx pack /o /d $work /p "$stage\solstone-share-target.msix" /nv
    if ($LASTEXITCODE -ne 0) { throw 'Share Target packaging failed' }
} finally { Remove-Item -LiteralPath $work -Recurse -Force }
