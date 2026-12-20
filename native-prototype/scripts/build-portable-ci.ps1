#Requires -Version 7.0
<#
.SYNOPSIS
  将已构建的主程序、lhm-bridge 发布目录和仓库内资源组装为便携 ZIP 及 SHA-256 文件。

.DESCRIPTION
  只读取显式传入的 ExePath、BridgeDir 以及仓库受跟踪资源，不构建 EXE/桥，不运行程序。
  输出文件布局与安装载荷一致（含许可清单与 x64 vcruntime140.dll），供 CI 构建溯源与便携使用。
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ExePath,

    [Parameter(Mandatory = $true)]
    [string]$BridgeDir,

    [string]$OutputDir = (Join-Path $PSScriptRoot '..\.runtime\ci-dist'),

    [string]$VcRuntimeDll = (Join-Path $env:SystemRoot 'System32\vcruntime140.dll')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Copy-FileEnsured([string]$Source, [string]$DestDir) {
    if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) { throw "缺少源文件: $Source" }
    if (-not (Test-Path -LiteralPath $DestDir -PathType Container)) {
        New-Item -ItemType Directory -Path $DestDir -Force | Out-Null
    }
    Copy-Item -LiteralPath $Source -Destination (Join-Path $DestDir (Split-Path -Leaf $Source)) -Force
}

function Copy-TreeFiltered([string]$SourceDir, [string]$DestDir, [string]$ExcludeRelative = '') {
    if (-not (Test-Path -LiteralPath $SourceDir -PathType Container)) { throw "缺少源目录: $SourceDir" }
    $sourceRoot = (Resolve-Path -LiteralPath $SourceDir).Path
    foreach ($file in Get-ChildItem -LiteralPath $sourceRoot -Recurse -File -Force) {
        $relative = [IO.Path]::GetRelativePath($sourceRoot, $file.FullName) -replace '\\', '/'
        if ($ExcludeRelative -and $relative -eq $ExcludeRelative) { continue }
        $dest = Join-Path $DestDir $relative
        $destParent = Split-Path -Parent $dest
        if (-not (Test-Path -LiteralPath $destParent -PathType Container)) {
            New-Item -ItemType Directory -Path $destParent -Force | Out-Null
        }
        Copy-Item -LiteralPath $file.FullName -Destination $dest -Force
    }
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$appRoot = Join-Path $repoRoot 'native-prototype'
$resolvedExe = (Resolve-Path -LiteralPath $ExePath).Path
$resolvedBridge = (Resolve-Path -LiteralPath $BridgeDir).Path
$vcPath = (Resolve-Path -LiteralPath $VcRuntimeDll).Path
if (-not [Environment]::Is64BitProcess) { throw '必须在 64 位 PowerShell 中运行，才能取得 x64 vcruntime140.dll。' }
if (-not (Test-Path -LiteralPath (Join-Path $resolvedBridge 'lhm-bridge.exe') -PathType Leaf)) {
    throw "BridgeDir 中找不到 lhm-bridge.exe: $resolvedBridge"
}

$version = '0.0.0'
$cargoToml = Join-Path $appRoot 'Cargo.toml'
$versionLine = Get-Content -LiteralPath $cargoToml | Where-Object { $_ -match '^version\s*=\s*"([^"]+)"' } | Select-Object -First 1
if ($versionLine -and $versionLine -match '^version\s*=\s*"([^"]+)"') { $version = $Matches[1] }

$outRoot = [IO.Path]::GetFullPath($OutputDir)
if (-not (Test-Path -LiteralPath $outRoot -PathType Container)) {
    New-Item -ItemType Directory -Path $outRoot -Force | Out-Null
}
$zipName = "NanoStat-$version-portable-win-x64.zip"
$zipPath = Join-Path $outRoot $zipName
$shaPath = Join-Path $outRoot ($zipName + '.sha256')
if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
if (Test-Path -LiteralPath $shaPath) { Remove-Item -LiteralPath $shaPath -Force }

$stage = Join-Path ([IO.Path]::GetTempPath()) ("nanostat-portable-" + [guid]::NewGuid().ToString('N'))
try {
    New-Item -ItemType Directory -Path $stage -Force | Out-Null

    Copy-Item -LiteralPath $resolvedExe -Destination (Join-Path $stage 'nanostat-native-prototype.exe') -Force
    Copy-Item -Path (Join-Path $resolvedBridge '*') -Destination $stage -Recurse -Force
    Copy-FileEnsured $vcPath $stage
    Copy-FileEnsured (Join-Path $appRoot 'assets\app.ico') $stage
    Copy-FileEnsured (Join-Path $appRoot 'NOTICE.md') $stage

    $toolsStage = Join-Path $stage 'tools'
    foreach ($name in @('PresentMon-2.6.0-x64.exe', 'PresentMon-LICENSE.txt', 'PresentMon-THIRD-PARTY.txt')) {
        Copy-FileEnsured (Join-Path $repoRoot "native\app\tools\$name") $toolsStage
    }

    $licensesSrc = Join-Path $appRoot 'licenses'
    $licensesStage = Join-Path $stage 'licenses'
    New-Item -ItemType Directory -Path $licensesStage -Force | Out-Null
    foreach ($file in Get-ChildItem -LiteralPath $licensesSrc -File -Force) {
        Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $licensesStage $file.Name) -Force
    }
    Copy-TreeFiltered (Join-Path $licensesSrc 'rust') (Join-Path $licensesStage 'rust')
    Copy-TreeFiltered (Join-Path $licensesSrc 'net10-dependencies') (Join-Path $licensesStage 'net10-dependencies') '.gitattributes'
    foreach ($name in @('LICENSE.TXT', 'THIRD-PARTY-NOTICES.TXT')) {
        Copy-FileEnsured (Join-Path $licensesSrc "net10-hostpack\$name") (Join-Path $licensesStage 'net10-hostpack')
    }
    Copy-FileEnsured (Join-Path $licensesSrc 'bridge-materials\hidsharp\2.6.4\LICENSE.txt') (Join-Path $licensesStage 'bridge-materials\hidsharp\2.6.4')

    $stagedFiles = @(Get-ChildItem -LiteralPath $stage -Recurse -File -Force)
    $licenseCount = @(Get-ChildItem -LiteralPath $licensesStage -Recurse -File -Force).Count
    if ($licenseCount -ne 675) { throw "许可文件数异常: 期望 675，实际 $licenseCount" }
    if ($stagedFiles.Count -ne 885) { throw "便携载荷文件数异常: 期望 885，实际 $($stagedFiles.Count)" }

    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $stream = [IO.File]::Open($zipPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
    try {
        $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create, $true)
        try {
            foreach ($file in $stagedFiles) {
                $entryName = [IO.Path]::GetRelativePath($stage, $file.FullName) -replace '\\', '/'
                $entry = $archive.CreateEntry($entryName, [IO.Compression.CompressionLevel]::Optimal)
                $inputStream = [IO.File]::OpenRead($file.FullName)
                $outputStream = $entry.Open()
                try { $inputStream.CopyTo($outputStream) }
                finally { $outputStream.Dispose(); $inputStream.Dispose() }
            }
        }
        finally { $archive.Dispose() }
    }
    finally { $stream.Dispose() }

    $hash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash
    Set-Content -LiteralPath $shaPath -Value "$hash  $zipName" -Encoding ASCII
    $zipOut = $zipPath -replace '\\', '/'
    $shaOut = $shaPath -replace '\\', '/'
    if ($env:GITHUB_OUTPUT) {
        Add-Content -LiteralPath $env:GITHUB_OUTPUT -Value "zip=$zipOut`nsha256_file=$shaOut`nsha256=$hash`n"
    }
    Write-Host "便携包: $zipPath"
    Write-Host "大小:   $((Get-Item -LiteralPath $zipPath).Length) 字节"
    Write-Host "SHA256: $hash"
    Write-Host "校验:   $shaPath"
}
finally {
    if (Test-Path -LiteralPath $stage) {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
}