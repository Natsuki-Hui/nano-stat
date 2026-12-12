param(
  [string]$Name = 'NanoStat-native-ui-parity-20261126-r10-win-x64',
  [string]$Interaction = 'interaction-r16',
  [string]$Failure = 'failure-r12',
  [string]$Capture = 'capture-r12'
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$original = (Resolve-Path -LiteralPath (Join-Path $root '..')).Path
. (Join-Path $PSScriptRoot 'paths.ps1')
$evidenceDir = Join-Path $root '.runtime\ui-parity'
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist $Name
$zip = $stage + '.zip'

if (Test-Path -LiteralPath $stage) { throw 'Package directory exists; choose a new name.' }
if (Test-Path -LiteralPath $zip) { throw 'Package archive exists; never overwrite an older deliverable.' }

# Every artifact below is produced by a run that actually happened. A missing or
# non-passing result aborts the package instead of shipping a stale claim.
$required = @(
  'README.md', 'VERIFICATION.md', 'NOTICE.md',
  (Join-Path '.runtime\ui-parity' "$Interaction\result.json"),
  (Join-Path '.runtime\ui-parity' "$Failure\result.json"),
  '.runtime\ui-parity\preservation-current.json',
  '.runtime\ui-parity\build-r13.log',
  '.runtime\ui-parity\tests-r13.log',
  '.runtime\ui-parity\lifecycle-r13.log',
  '.runtime\ui-parity\generator-final.log',
  '.runtime\ui-parity\system-font-gdi-20261125-r1.json',
  '.runtime\ui-parity\corner-proof\corner-proof.json'
)
foreach ($f in $required) {
  if (-not (Test-Path -LiteralPath (Join-Path $root $f) -PathType Leaf)) {
    throw ('Required evidence missing: ' + $f)
  }
}
foreach ($pair in @(@($Interaction, 'interaction'), @($Failure, 'failure'))) {
  $result = Get-Content -Raw -LiteralPath (Join-Path $evidenceDir ($pair[0] + '\result.json')) | ConvertFrom-Json
  if ($result.status -ne 'passed') {
    throw ('Refusing to package: ' + $pair[1] + ' run status is ' + $result.status)
  }
}
$shots = @(Get-ChildItem -LiteralPath (Join-Path $evidenceDir $Capture) -Filter '*.png' -File -ErrorAction SilentlyContinue)
if ($shots.Count -eq 0) { throw ('No screenshots in capture set: ' + $Capture) }

New-Item -ItemType Directory -Path $stage | Out-Null
foreach ($d in @('tools', 'licenses', 'source\lhm-bridge', 'evidence', 'evidence\screenshots')) {
  New-Item -ItemType Directory -Path (Join-Path $stage $d) | Out-Null
}

$exe = Join-Path $root 'target\release\nanostat-native-prototype.exe'
Copy-Item -LiteralPath $exe -Destination $stage

# Portable runtime payload: the LHM bridge plus the fixed PresentMon build. The
# program resolves both relative to its own directory, so no source tree is needed.
$bridge = $bridgePublish
# Only the bridge itself. The Mono POSIX helpers that sit beside it in the publish
# directory are never referenced by either binary, and a --diagnose --osd-smoke
# run with them removed still starts the bridge and reports live sensors, so
# shipping them would carry a needless licence obligation for a dead file.
Copy-Item -LiteralPath (Join-Path $bridge 'lhm-bridge.exe') -Destination $stage
foreach ($f in @('PresentMon-2.6.0-x64.exe', 'PresentMon-LICENSE.txt', 'PresentMon-THIRD-PARTY.txt')) {
  Copy-Item -LiteralPath (Join-Path $tools $f) -Destination (Join-Path $stage 'tools')
}

foreach ($f in @('README.md', 'VERIFICATION.md', 'NOTICE.md')) {
  Copy-Item -LiteralPath (Join-Path $root $f) -Destination $stage
}

Copy-Item -LiteralPath (Join-Path $licenseRoot 'NanoStat-MIT.txt') -Destination (Join-Path $stage 'licenses\NanoStat-MIT.txt')
Copy-Item -LiteralPath (Join-Path $uiFontSource 'assets\fonts\OFL.txt') -Destination (Join-Path $stage 'licenses\Noto-Sans-SC-OFL.txt')
Copy-Item -LiteralPath (Join-Path $original 'node_modules\lucide-react\LICENSE') -Destination (Join-Path $stage 'licenses\Lucide-LICENSE.txt')
$previous = Join-Path $dist 'NanoStat-native-prototype-0.1.0-win-x64'
foreach ($f in @('Slint-Royalty-free-2.0.md', 'LibreHardwareMonitorLib.nuspec')) {
  Copy-Item -LiteralPath (Join-Path $previous ('licenses\' + $f)) -Destination (Join-Path $stage 'licenses')
}
# Verbatim MPL-2.0 / Apache-2.0 plus the generated per-crate attribution table.
foreach ($f in @('MPL-2.0.txt', 'Apache-2.0.txt', 'THIRD-PARTY-RUST.md')) {
  $source = Join-Path $root ('licenses\' + $f)
  if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
    throw ('Missing licence bundle file: licenses\' + $f + ' (run scripts/build-third-party-licenses.py)')
  }
  Copy-Item -LiteralPath $source -Destination (Join-Path $stage 'licenses')
}
foreach ($f in @('Program.cs', 'lhm-bridge.csproj')) {
  Copy-Item -LiteralPath (Join-Path $bridgePublish ('..\..\' + $f)) -Destination (Join-Path $stage 'source\lhm-bridge')
}

foreach ($sub in @($Interaction, $Failure)) {
  Copy-Item -LiteralPath (Join-Path $evidenceDir ($sub + '\result.json')) -Destination (Join-Path $stage ('evidence\' + $sub + '.json'))
}
foreach ($f in @('preservation-current.json', 'build-r13.log', 'tests-r13.log', 'lifecycle-r13.log', 'generator-final.log', 'system-font-gdi-20261125-r1.json')) {
  Copy-Item -LiteralPath (Join-Path $evidenceDir $f) -Destination (Join-Path $stage ('evidence\' + $f))
}
Copy-Item -LiteralPath (Join-Path $evidenceDir 'corner-proof\corner-proof.json') -Destination (Join-Path $stage 'evidence\corner-proof.json')
$shots | Copy-Item -Destination (Join-Path $stage 'evidence\screenshots')
# Real on-screen overlay capture proving --show-osd renders without persisting.
Copy-Item -LiteralPath (Join-Path $evidenceDir 'showosd-r8\desktop.png') -Destination (Join-Path $stage 'evidence\screenshots\osd-on-desktop.png')
foreach ($f in @('with-osd.png', 'without-osd.png')) {
  Copy-Item -LiteralPath (Join-Path $evidenceDir ('corner-proof\' + $f)) -Destination (Join-Path $stage ('evidence\screenshots\corner-proof-' + $f))
}
# Differential images against the original WebView screenshots.
foreach ($f in @('diff-r12-home.png', 'diff-r12-monitor.png', 'diff-r12-settings.png', 'parity-diff-r12.json')) {
  Copy-Item -LiteralPath (Join-Path $evidenceDir $f) -Destination (Join-Path $stage 'evidence')
}
# Keep the reference the native captures are compared against.
foreach ($f in @('webview-home-original.png', 'webview-monitor-light.png', 'webview-settings-light.png')) {
  Copy-Item -LiteralPath (Join-Path $evidenceDir $f) -Destination (Join-Path $stage 'evidence\screenshots')
}

$records = @(Get-ChildItem -LiteralPath $stage -File -Recurse | ForEach-Object {
  [pscustomobject]@{
    path   = $_.FullName.Substring($stage.Length + 1)
    bytes  = $_.Length
    sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
  }
})
$build = [ordered]@{
  package            = $Name
  crate_version      = '0.1.0'
  built              = (Get-Date -Format o)
  runtime            = 'Slint 1.19.1 / Winit / Femtovg + Rust + Win32 GDI OSD'
  no_browser_renderer = $true
  executable_sha256  = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
  interaction_run    = $Interaction
  failure_run        = $Failure
  capture_run        = $Capture
  files              = $records
}
$build | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $stage 'BUILD.json') -Encoding utf8

Compress-Archive -Path $stage -DestinationPath $zip -CompressionLevel Optimal
Write-Output ('Packaged: ' + $stage)
Write-Output ('Archive:  ' + $zip + ' (' + (Get-Item -LiteralPath $zip).Length + ' bytes)')
