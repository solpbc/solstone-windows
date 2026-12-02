# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc
$ErrorActionPreference = 'Stop'
$here = (Get-Item $PSScriptRoot).Parent.FullName
$kit = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10'
$version = "$env:WindowsSDKVersion".TrimEnd('\')
if (!$version) {
    $version = Get-ChildItem (Join-Path $kit 'UnionMetadata') -Directory |
        Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
        Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1 -ExpandProperty Name
}
$metadata = Get-Item (Join-Path $kit "UnionMetadata\$version\Windows.winmd")
$net = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
$work = Join-Path $env:TEMP ([Guid]::NewGuid().ToString('N'))
New-Item $work -ItemType Directory | Out-Null
try {
    $stage = Join-Path $work 'receiver'
    New-Item -ItemType Directory $stage | Out-Null
    & (Join-Path $here 'build.ps1') -Stage $stage -Version 1.0.0 -SdkLib (Join-Path $kit "Lib\$version")
    $refs = @($metadata.FullName, "$net\System.Runtime.dll", "$net\System.Runtime.WindowsRuntime.dll",
        "$net\System.Runtime.InteropServices.WindowsRuntime.dll", "$net\System.IO.Compression.dll", "$net\System.Web.Extensions.dll")
    $argsForCsc = @('/nologo','/target:exe','/platform:x64','/debug',"/out:$work\checks.exe")
    foreach ($ref in $refs) { $argsForCsc += "/reference:$ref" }
    & "$net\csc.exe" @argsForCsc "$here\ShareContent.cs" "$here\ShareHtml.cs" "$PSScriptRoot\ShareContentChecks.cs" "$here\ShareNote.cs" "$here\ShareStorage.cs" "$here\AppleJournalShare.cs" "$PSScriptRoot\ShareStorageChecks.cs"
    if ($LASTEXITCODE -ne 0) { throw 'Compilation failed' }
    & "$work\checks.exe"
    if ($LASTEXITCODE -ne 0) { throw 'Storage fixtures failed' }
} finally { Remove-Item -LiteralPath $work -Recurse -Force }
