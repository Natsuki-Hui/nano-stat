# Shared source-tree locations for the packaging/install scripts.
#
# The WebView2 (Tauri + React) original used to sit beside this prototype and the
# scripts reached for `..\src-tauri` directly. That shell is now parked under
# `build/` and everything a release actually needs lives in the top-level
# `native/`, `Licenses/` and `fonts/` directories -- these point at those instead.
#
#   $root            native-prototype/            (this prototype)
#   $nativeSource    native/app/src/hardware/      (Rust collector sources)
#   $bridgePublish   native/app/lhm-bridge/...     (LHM bridge publish output)
#   $tools           native/app/tools/            (PresentMon build + licences)
#   $licenseRoot     Licenses/                     (project licence texts)
#   $uiFontSource    fonts/src/                    (bundled OSD font source)
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$original = (Resolve-Path -LiteralPath (Join-Path $root '..')).Path
$nativeSource = Join-Path $original 'native\app\src\hardware'
$bridgePublish = Join-Path $original 'native\app\lhm-bridge\bin\Release\net8.0\win-x64\publish'
$tools = Join-Path $original 'native\app\tools'
$licenseRoot = Join-Path $original 'Licenses'
$uiFontSource = Join-Path $original 'fonts\src'
