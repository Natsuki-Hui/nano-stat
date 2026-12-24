#Requires -Version 5.1
<#
.SYNOPSIS
  从已装配的安装载荷生成 NanoStat 的 Inno Setup 安装包与 SHA-256 校验文件。

.DESCRIPTION
  安装脚本会先卸载旧的原生版（保留用户配置），再安装到 %LOCALAPPDATA%\NanoStatNative。
  本脚本不构建 EXE，也不修改载荷；请先用 cargo build 和发布流程准备好 PayloadDir。
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$PayloadDir,

    [string]$OutputDir = (Join-Path $PSScriptRoot '..\dist'),

    [string]$Revision = 'r166',

    [string]$OutputBaseName = '',

    [string]$IsccPath = '',

    [string]$VcRuntimeDll = (Join-Path $env:SystemRoot 'System32\vcruntime140.dll')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Resolve-FullPath([string]$Path) {
    return [System.IO.Path]::GetFullPath($Path)
}

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$sourceRoot = Resolve-FullPath (Join-Path $scriptDir '..')
$issFile = Join-Path $sourceRoot 'installer\NanoStat.iss'
$payloadRoot = Resolve-FullPath $PayloadDir
$outRoot = Resolve-FullPath $OutputDir
$vcDll = Resolve-FullPath $VcRuntimeDll

if (-not (Test-Path -LiteralPath $payloadRoot -PathType Container)) {
    throw "PayloadDir 不存在: $payloadRoot"
}
if (-not (Test-Path -LiteralPath $issFile -PathType Leaf)) {
    throw "找不到 Inno Setup 脚本: $issFile"
}
if (-not (Test-Path -LiteralPath $vcDll -PathType Leaf)) {
    throw "找不到 vcruntime140.dll: $vcDll"
}

$requiredPayload = @(
    'nanostat-native-prototype.exe',
    'lhm-bridge.exe',
    'NOTICE.md',
    'licenses\RELEASE-CLEARANCE.json',
    'licenses\THIRD-PARTY-RUST.md',
    'licenses\MSVC-RUNTIME-NOTICE.txt',
    'licenses\rust\SOURCES.json',
    'tools\PresentMon-2.6.0-x64.exe',
    'tools\PresentMon-LICENSE.txt'
)
foreach ($relative in $requiredPayload) {
    $candidate = Join-Path $payloadRoot $relative
    if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
        throw "安装载荷缺少文件: $relative"
    }
}

$clearancePath = Join-Path $payloadRoot 'licenses\RELEASE-CLEARANCE.json'
$clearance = Get-Content -LiteralPath $clearancePath -Raw -Encoding UTF8 | ConvertFrom-Json
if ($clearance.decision -ne 'license-cleared') {
    throw "RELEASE-CLEARANCE.json 的 decision 不是 license-cleared，拒绝打包。"
}
if ($clearance.rust.blockers -ne 0) {
    throw "Rust 许可库存仍有阻塞项，拒绝打包。"
}

$exePath = Join-Path $payloadRoot 'nanostat-native-prototype.exe'
$exeInfo = Get-Item -LiteralPath $exePath
$exeHash = (Get-FileHash -LiteralPath $exePath -Algorithm SHA256).Hash
if ($clearance.PSObject.Properties.Name -contains 'release_build' -and
    $clearance.release_build.PSObject.Properties.Name -contains 'executable') {
    $expectedHash = [string]$clearance.release_build.executable.sha256
    if ($expectedHash -and ($expectedHash.ToUpperInvariant() -ne $exeHash.ToUpperInvariant())) {
        throw "载荷 EXE 哈希与 RELEASE-CLEARANCE.json 不一致。`n期望: $expectedHash`n实际: $exeHash"
    }
}

if (-not $IsccPath) {
    $candidates = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            $IsccPath = $candidate
            break
        }
    }
    if (-not $IsccPath) {
        $command = Get-Command iscc.exe -ErrorAction SilentlyContinue
        if ($command) { $IsccPath = $command.Source }
    }
}
if (-not $IsccPath -or -not (Test-Path -LiteralPath $IsccPath -PathType Leaf)) {
    throw '找不到 ISCC.exe，请安装 Inno Setup 6 或用 -IsccPath 指定。'
}
$IsccPath = Resolve-FullPath $IsccPath

if (-not (Test-Path -LiteralPath $outRoot -PathType Container)) {
    New-Item -ItemType Directory -Path $outRoot -Force | Out-Null
}

$version = '1.5.0'
$cargoToml = Join-Path $sourceRoot 'Cargo.toml'
if (Test-Path -LiteralPath $cargoToml -PathType Leaf) {
    $versionLine = Get-Content -LiteralPath $cargoToml | Where-Object { $_ -match '^version\s*=\s*"([^"]+)"' } | Select-Object -First 1
    if ($versionLine -and $versionLine -match '^version\s*=\s*"([^"]+)"') {
        $version = $Matches[1]
    }
}
if (-not $OutputBaseName) {
    $OutputBaseName = "NanoStat-Setup-$version"
}
if ($OutputBaseName -notmatch '^[A-Za-z0-9._-]+$') {
    throw "OutputBaseName 只能包含字母、数字、点、下划线和连字符: $OutputBaseName"
}
if ($Revision -notmatch '^[A-Za-z0-9._-]+$') {
    throw "Revision 只能包含字母、数字、点、下划线和连字符: $Revision"
}

$stagedPayload = Join-Path ([System.IO.Path]::GetTempPath()) ("nsp-$PID")
if (Test-Path -LiteralPath $stagedPayload) {
    Remove-Item -LiteralPath $stagedPayload -Recurse -Force
}
New-Item -ItemType Directory -Path $stagedPayload -Force | Out-Null
Copy-Item -Path (Join-Path $payloadRoot '*') -Destination $stagedPayload -Recurse -Force
$vcHash = (Get-FileHash -LiteralPath $vcDll -Algorithm SHA256).Hash
if (-not [Environment]::Is64BitProcess) {
    throw 'build-installer.ps1 必须在 64 位 PowerShell 中运行，才能取得 x64 vcruntime140.dll。'
}
Copy-Item -LiteralPath $vcDll -Destination (Join-Path $stagedPayload 'vcruntime140.dll') -Force
$longestPath = (Get-ChildItem -LiteralPath $stagedPayload -Recurse -File | ForEach-Object { $_.FullName.Length } | Measure-Object -Maximum).Maximum
if ($longestPath -ge 250) {
    Write-Warning "暂存载荷仍有路径长度 $longestPath（接近 Windows 260 字符上限）；如 ISCC 失败请缩短 TEMP 路径。"
}

$arguments = @(
    "/DMyAppVersion=$version",
    "/DMyAppRevision=$Revision",
    "/DSourceRoot=$sourceRoot",
    "/DOutputDir=$outRoot",
    "/DOutputBaseName=$OutputBaseName",
    "/DPayloadDir=$stagedPayload",
    $issFile
)

Write-Host "ISCC: $IsccPath"
Write-Host "载荷: $payloadRoot ($((Get-ChildItem -LiteralPath $payloadRoot -Recurse -File | Measure-Object).Count) 个文件；暂存到 $stagedPayload 规避长路径)"
Write-Host "EXE:  $exeHash ($($exeInfo.Length) 字节)"
Write-Host "vcruntime140.dll: $vcHash ($((Get-Item -LiteralPath $vcDll).Length) 字节，x64，暂存到载荷根)"
Write-Host "输出: $(Join-Path $outRoot ($OutputBaseName + '.exe'))"

$isccExit = 1
try {
    & $IsccPath @arguments
    $isccExit = $LASTEXITCODE
}
finally {
    if (Test-Path -LiteralPath $stagedPayload) {
        Remove-Item -LiteralPath $stagedPayload -Recurse -Force -ErrorAction SilentlyContinue
    }
}
if ($isccExit -ne 0) {
    throw "ISCC 编译失败，退出码: $isccExit"
}

$installer = Join-Path $outRoot ($OutputBaseName + '.exe')
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
    throw "ISCC 报告成功，但找不到安装包: $installer"
}
$installerHash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash
$checksumFile = "$installer.sha256"
$checksumLine = "$installerHash  $OutputBaseName.exe"
Set-Content -LiteralPath $checksumFile -Value $checksumLine -Encoding ASCII

$signature = Get-AuthenticodeSignature -LiteralPath $installer
Write-Host ''
Write-Host "安装包: $installer"
Write-Host "大小:   $((Get-Item -LiteralPath $installer).Length) 字节"
Write-Host "SHA256: $installerHash"
Write-Host "签名:   $($signature.Status)"
Write-Host "校验:   $checksumFile"