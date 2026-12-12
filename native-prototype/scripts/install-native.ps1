param(
  [string]$Destination = (Join-Path $env:LOCALAPPDATA 'NanoStatNative'),
  [string]$ShortcutName = 'NanoStat（原生版）',
  [switch]$NoShortcuts
)
# Legacy implementation retained for audit only; do not use it to overwrite a daily installation.
throw 'Legacy installer disabled: it bypasses candidate evidence, backup and version-directory rollback. Follow docs/MIGRATION.md; installation requires separate explicit authorization.'

# 把原生版装成独立的一份，原 WebView2 版与其卸载器完全不动。
#
# 运行时需要三个文件在同一目录：主程序、lhm-bridge.exe、tools\PresentMon-2.6.0-x64.exe。
# 程序按"自己所在目录"去找后两者（collector.rs 的 BRIDGE_PATHS / PRESENTMON_PATHS），
# 所以装完之后不能再单独移动 exe。
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$original = (Resolve-Path -LiteralPath (Join-Path $root '..')).Path
. (Join-Path $PSScriptRoot 'paths.ps1')
$exe = Join-Path $root 'target\release\nanostat-native-prototype.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
  throw '先执行 cargo build --release'
}
$bridge = Join-Path $bridgePublish 'lhm-bridge.exe'
# Clean source snapshots may carry the already-published bridge at native/app root
# without the original .NET publish tree. Prefer the publish output when available.
if (-not (Test-Path -LiteralPath $bridge -PathType Leaf)) {
  $bridge = Join-Path $original 'native\app\lhm-bridge.exe'
}
$presentmon = Join-Path $tools 'PresentMon-2.6.0-x64.exe'
foreach ($required in @($bridge, $presentmon)) {
  if (-not (Test-Path -LiteralPath $required -PathType Leaf)) { throw ('缺少运行时文件：' + $required) }
}

if (Test-Path -LiteralPath $Destination) {
  # 已安装时只覆盖程序本体，保留用户配置与其它文件；不静默删除目录。
  Write-Output ('已存在安装目录，覆盖程序：' + $Destination)
} else {
  New-Item -ItemType Directory -Path $Destination | Out-Null
  Write-Output ('新建安装目录：' + $Destination)
}
foreach ($d in @('tools', 'licenses')) {
  New-Item -ItemType Directory -Path (Join-Path $Destination $d) -Force | Out-Null
}

Copy-Item -LiteralPath $exe -Destination (Join-Path $Destination 'nanostat-native.exe') -Force
Copy-Item -LiteralPath $bridge -Destination (Join-Path $Destination 'lhm-bridge.exe') -Force
Copy-Item -LiteralPath $presentmon -Destination (Join-Path $Destination 'tools') -Force
foreach ($f in @('PresentMon-LICENSE.txt', 'PresentMon-THIRD-PARTY.txt')) {
  $source = Join-Path $tools $f
  if (Test-Path -LiteralPath $source) { Copy-Item -LiteralPath $source -Destination (Join-Path $Destination 'tools') -Force }
}
# 许可与归属随二进制一起装，不留在源码树里。
$licenseSource = Join-Path $root 'licenses'
if (Test-Path -LiteralPath $licenseSource) {
  Get-ChildItem -LiteralPath $licenseSource -File | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $Destination 'licenses') -Force
  }
}
foreach ($f in @('NOTICE.md', 'README.md', 'VERIFICATION.md')) {
  $source = Join-Path $root $f
  if (Test-Path -LiteralPath $source) { Copy-Item -LiteralPath $source -Destination $Destination -Force }
}

$target = Join-Path $Destination 'nanostat-native.exe'
$shell = New-Object -ComObject WScript.Shell
$links = @()
if (-not $NoShortcuts) {
  $links += Join-Path $env:APPDATA ('Microsoft\Windows\Start Menu\Programs\' + $ShortcutName + '.lnk')
  $links += Join-Path ([Environment]::GetFolderPath('Desktop')) ($ShortcutName + '.lnk')
  foreach ($path in $links) {
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $target
    $link.WorkingDirectory = $Destination
    $link.IconLocation = $target + ',0'
    $link.Description = 'NanoStat 原生版（不含 WebView2）'
    $link.Save()
  }
}

# 报告安装结果，供人工核对。
$installed = Get-ChildItem -LiteralPath $Destination -File -Recurse | ForEach-Object {
  [pscustomobject]@{ path = $_.FullName.Substring($Destination.Length + 1); bytes = $_.Length }
}
Write-Output ('安装目录：' + $Destination)
Write-Output ('程序 SHA-256：' + (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash)
Write-Output ('文件数：' + $installed.Count)
foreach ($item in $installed) { Write-Output ('  ' + $item.path + '  ' + $item.bytes) }
foreach ($path in $links) { Write-Output ('快捷方式：' + $path) }
