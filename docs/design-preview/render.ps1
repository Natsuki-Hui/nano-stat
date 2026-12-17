# 重新生成页面重设计预览图（无头 Edge / Chrome，2 倍像素密度）。
# 用法：在仓库任意位置运行  pwsh docs/design-preview/render.ps1
param(
    [string]$OutDir = $PSScriptRoot
)
$ErrorActionPreference = 'Stop'

$edge = @(
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe"
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $edge) { throw '未找到 Edge 或 Chrome，无法渲染预览图。' }

$page = ([System.Uri](Join-Path $PSScriptRoot 'preview.html')).AbsoluteUri
$profile = Join-Path $env:TEMP 'nanostat-preview-browser'
$stdout = Join-Path $env:TEMP 'nanostat-preview-out.txt'
$stderr = Join-Path $env:TEMP 'nanostat-preview-err.txt'
New-Item -ItemType Directory -Path $profile -Force | Out-Null

function Invoke-Browser([string[]]$Arguments) {
    $quoted = $Arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }
    Start-Process -FilePath $edge -ArgumentList $quoted -Wait -NoNewWindow `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr | Out-Null
}

function Get-PageHeight([string]$Hash) {
    Invoke-Browser @('--headless=new', '--disable-gpu', '--no-first-run', "--user-data-dir=$profile",
        '--window-size=1120,700', '--dump-dom', "$page#$Hash")
    $match = [regex]::Match((Get-Content -LiteralPath $stdout -Raw), '<title>h=(\d+)</title>')
    if (-not $match.Success) { throw "无法读取 $Hash 的页面高度。" }
    [int]$match.Groups[1].Value
}

# Height 为 $null 的条目是整页长图，高度由页面自身决定。
$variants = @(
    @{ Hash = 'hardware';       File = '01-hardware-overview.png';       Height = 700 },
    @{ Hash = 'monitor';        File = '02-game-monitor.png';           Height = 700 },
    @{ Hash = 'about';          File = '03-about.png';                  Height = 700 },
    @{ Hash = 'hardware-light'; File = '04-hardware-overview-light.png'; Height = 700 },
    @{ Hash = 'hardware-full';  File = '05-hardware-overview-full.png'; Height = $null },
    @{ Hash = 'monitor-full';   File = '06-game-monitor-full.png';      Height = $null }
)

foreach ($variant in $variants) {
    $out = Join-Path $OutDir $variant.File
    $height = if ($null -eq $variant.Height) { Get-PageHeight $variant.Hash } else { $variant.Height }
    # 整页长图只在页面超出默认窗口高度时才生成，否则它和窗口截图完全相同。
    if ($null -eq $variant.Height -and $height -le 700) {
        if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Force }
        '{0}  已跳过（页面高度 {1}，未超出默认窗口）' -f $variant.File, $height
        continue
    }
    Invoke-Browser @('--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run',
        "--user-data-dir=$profile", '--force-device-scale-factor=2', "--window-size=1120,$height",
        '--default-background-color=00000000', "--screenshot=$out", "$page#$($variant.Hash)")
    if (-not (Test-Path -LiteralPath $out)) { throw "截图失败：$out" }
    '{0}  1120x{1} @2x' -f $variant.File, $height
}
