#Requires -Version 7.0
<#
.SYNOPSIS
  在 CI 或干净环境中从源码构建 .NET 10 lhm-bridge（自包含 win-x64 发布）。

.DESCRIPTION
  使用 tools/lib/net10-bridge.lock.json 作为 net10.0 锁定输入，在线从 NuGet 还原本包并执行 locked restore，
  随后 publish 出 203 个文件。只写入 OutputDir 和临时目录，不修改仓库文件。
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$OutputDir,

    [string]$DotNet = 'dotnet'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Assert-Exit([int]$Code, [string]$Step) {
    if ($Code -ne 0) { throw "$Step 失败，退出码: $Code" }
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$sourceDir = Join-Path $repoRoot 'native\app\lhm-bridge'
$lockFile = Join-Path $repoRoot 'tools\lib\net10-bridge.lock.json'
$outRoot = [IO.Path]::GetFullPath($OutputDir)

foreach ($required in @(
    (Join-Path $sourceDir 'lhm-bridge.csproj'),
    (Join-Path $sourceDir 'BridgeCore.cs'),
    (Join-Path $sourceDir 'LhmHardware.cs'),
    (Join-Path $sourceDir 'Program.cs'),
    $lockFile
)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
        throw "缺少桥接构建输入: $required"
    }
}

$dotnetCommand = Get-Command $DotNet -ErrorAction SilentlyContinue
if (-not $dotnetCommand) { throw "找不到 dotnet: $DotNet" }
$dotnetPath = $dotnetCommand.Source

$work = Join-Path ([IO.Path]::GetTempPath()) ("nanostat-bridge-" + [guid]::NewGuid().ToString('N'))
$src = Join-Path $work 'src'
$publish = Join-Path $work 'publish'
$cache = Join-Path $work 'cache'
$obj = Join-Path $work 'obj'
$bin = Join-Path $work 'bin'

try {
    New-Item -ItemType Directory -Path $src, $publish, $cache, $obj, $bin -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $sourceDir 'lhm-bridge.csproj'),
        (Join-Path $sourceDir 'BridgeCore.cs'),
        (Join-Path $sourceDir 'LhmHardware.cs'),
        (Join-Path $sourceDir 'Program.cs') -Destination $src
    # net8.0 锁不是 net10.0 构建输入；net10 构建使用单独审阅过的锁文件。
    Copy-Item -LiteralPath $lockFile -Destination (Join-Path $src 'packages.lock.json')

    $env:NUGET_PACKAGES = $cache
    $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
    $env:DOTNET_NOLOGO = '1'
    $env:DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE = '1'

    $common = @(
        '-p:TargetFramework=net10.0',
        '-p:Configuration=Release',
        '-p:PublishAot=false',
        '-p:PublishTrimmed=false',
        '-p:PublishSingleFile=false',
        '-p:SelfContained=true',
        '-p:RuntimeIdentifier=win-x64',
        '-p:RuntimeFrameworkVersion=10.0.16',
        "-p:BaseIntermediateOutputPath=$obj/",
        "-p:MSBuildProjectExtensionsPath=$obj/",
        "-p:BaseOutputPath=$bin/",
        '-p:RestoreLockedMode=true',
        '-p:NuGetAudit=false'
    )

    & $dotnetPath restore (Join-Path $src 'lhm-bridge.csproj') --locked-mode --packages $cache --verbosity minimal @common
    Assert-Exit $LASTEXITCODE 'dotnet restore'

    & $dotnetPath publish (Join-Path $src 'lhm-bridge.csproj') --no-restore --verbosity minimal @common `
        "-p:PublishDir=$publish/" -p:UseSharedCompilation=false -p:Deterministic=true
    Assert-Exit $LASTEXITCODE 'dotnet publish'

    $files = @(Get-ChildItem -LiteralPath $publish -Recurse -File)
    foreach ($name in @('lhm-bridge.exe', 'lhm-bridge.dll', 'lhm-bridge.pdb', 'lhm-bridge.deps.json', 'lhm-bridge.runtimeconfig.json')) {
        if (-not (Test-Path -LiteralPath (Join-Path $publish $name) -PathType Leaf)) {
            throw "桥接发布缺少文件: $name"
        }
    }
    if ($files.Count -ne 203) {
        throw "桥接发布文件数异常: 期望 203，实际 $($files.Count)"
    }

    if (Test-Path -LiteralPath $outRoot) { Remove-Item -LiteralPath $outRoot -Recurse -Force }
    New-Item -ItemType Directory -Path $outRoot -Force | Out-Null
    Copy-Item -Path (Join-Path $publish '*') -Destination $outRoot -Recurse -Force

    Write-Host "lhm-bridge publish: $outRoot ($($files.Count) 个文件)"
}
finally {
    if (Test-Path -LiteralPath $work) {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
}