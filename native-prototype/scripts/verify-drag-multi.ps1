param(
  [string]$Executable = (Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'),
  [string]$Name = 'drag-multi',
  [int]$Cells = 3
)
# 连续多格拖动测试：这是「往右拖动不了」的决定性实验。
#
# 单格拖动会通过（基线已验证），因为第一次 drag-item 时顺序变化、模型重建、
# 手势中断——但那一格已经落下去了。用户继续往右拖时，TouchArea 已被重建，
# drag-key 归零，后续 drag-item 全部落空，于是「拖了一格就卡住」。
#
# 本脚本把同一颗芯片一次拖过 N 格，检查最终落点是否真的在 N 格之后。
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$evidence = Join-Path $root ('.runtime\ui-parity\' + $Name)
if (Test-Path -LiteralPath $evidence) { throw 'Choose a new evidence directory; results are never overwritten.' }
if (@(Get-Process -Name nanostat-native-prototype -ErrorAction SilentlyContinue).Count) {
  throw 'Another native instance exists; refusing ambiguous actions.'
}
New-Item -ItemType Directory -Path $evidence | Out-Null
$state = Join-Path $evidence 'state'
New-Item -ItemType Directory -Path $state | Out-Null
$env:AGENT_DESKTOP_HOME = Join-Path $root '.runtime\agent-desktop'

$events = [Collections.Generic.List[object]]::new()
$report = [ordered]@{
  status            = 'running'
  started           = (Get-Date -Format o)
  executable_sha256 = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash
  cells             = $Cells
  checks            = [Collections.Generic.List[string]]::new()
}
$script:window = $null

function AD([string[]]$Arguments, [bool]$AllowFailure = $false) {
  $raw = & agent-desktop @Arguments
  $r = ($raw -join "`n") | ConvertFrom-Json
  $events.Add($r)
  if (-not $r.ok -and -not $AllowFailure) { throw ($r.error | ConvertTo-Json -Depth 8 -Compress) }
  return $r
}
function Nodes($Node) { $Node; foreach ($child in $Node.children) { Nodes $child } }
function Snap {
  return AD @('snapshot', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window,
    '--compact', '--max-depth', '40', '--include-bounds', '--timeout-ms', '8000')
}
function Check([bool]$Passed, [string]$Label) {
  if (-not $Passed) { throw "Check failed: $Label" }
  $report.checks.Add($Label)
}
function Click([string]$ControlName) {
  $s = Snap
  $hit = @(Nodes $s.data.tree | Where-Object { $_.role -eq 'button' -and $_.name -eq $ControlName })
  if ($hit.Count -ne 1) { throw "Nonunique/missing button: $ControlName (count=$($hit.Count))" }
  $null = AD @('click', [string]$hit[0].ref_id)
}
function Chips {
  $s = Snap
  return @(Nodes $s.data.tree | Where-Object {
      $_.role -eq 'button' -and $_.bounds -and
      ([string]$_.name) -match '^(显示|隐藏)' -and
      ([string]$_.name) -notmatch '^设置：' -and
      [double]$_.bounds.width -lt 200 -and [double]$_.bounds.height -le 40
    } | Sort-Object { [double]$_.bounds.y }, { [double]$_.bounds.x })
}

$p = $null
try {
  $p = Start-Process -FilePath $Executable `
    -ArgumentList @('--state-dir', $state, '--hardware-only', '--auto-close', '200') -PassThru `
    -RedirectStandardOutput (Join-Path $evidence 'stdout.log') `
    -RedirectStandardError (Join-Path $evidence 'stderr.log')
  $null = AD @('snapshot', '--app', 'nanostat-native-prototype.exe', '--compact',
    '--wait-for', 'button:游戏内监控 OSD 控制台', '--wait-timeout', '25000')
  $ws = AD @('list-windows', '--app', 'nanostat-native-prototype.exe')
  $owned = @($ws.data | Where-Object { $_.pid -eq $p.Id -and ([string]$_.title) -like 'NanoStat*' })
  if ($owned.Count -ne 1) { throw 'Owned main window missing' }
  $script:window = [string]$owned[0].id
  $null = AD @('move-window', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window, '--x', '40', '--y', '20')

  Click '游戏内监控 OSD 控制台'
  $null = AD @('press', 'ctrl+home', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window)
  Start-Sleep -Milliseconds 800

  $before = Chips
  $report.order_before = @($before | ForEach-Object { [string]$_.name })
  if ($before.Count -lt ($Cells + 2)) { throw "Need at least $($Cells+2) chips, found $($before.Count)" }

  $ys = @($before | ForEach-Object { [double]$_.bounds.y } | Sort-Object)
  $firstY = $ys[0]
  $row1 = @($before | Where-Object { [Math]::Abs([double]$_.bounds.y - $firstY) -lt 8 } | Sort-Object { [double]$_.bounds.x })
  Check ($row1.Count -ge ($Cells + 1)) "first row has at least $($Cells+1) chips (found $($row1.Count))"

  $src = $row1[0]
  $dst = $row1[$Cells]
  $sx = [double]$src.bounds.x + [double]$src.bounds.width / 2
  $sy = [double]$src.bounds.y + [double]$src.bounds.height / 2
  $dx = [double]$dst.bounds.x + [double]$dst.bounds.width / 2
  $dy = [double]$dst.bounds.y + [double]$dst.bounds.height / 2
  $srcName = [string]$src.name
  $dstName = [string]$dst.name

  $report.drag = [ordered]@{
    from_chip = $srcName
    to_chip   = $dstName
    from      = @($sx, $sy)
    to        = @($dx, $dy)
    span_px   = ($dx - $sx)
  }

  $null = AD @('focus-window', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window) $true
  Start-Sleep -Milliseconds 400
  $null = AD @('drag', '--from-xy', "$sx,$sy", '--to-xy', "$dx,$dy",
    '--duration', '1400', '--drop-delay', '500', '--timeout-ms', '25000', '--headed')
  Start-Sleep -Milliseconds 800

  $after = Chips
  $report.order_after = @($after | ForEach-Object { [string]$_.name })
  $setBefore = ($report.order_before | Sort-Object) -join '|'
  $setAfter = ($report.order_after | Sort-Object) -join '|'
  Check ($setBefore -eq $setAfter) 'multi-cell drag preserved every chip (no loss or duplicate)'

  # 决定性断言：被拖芯片的新位置必须正好在它跨过的格数之后
  $idxBefore = [array]::IndexOf($report.order_before, $srcName)
  $idxAfter = [array]::IndexOf($report.order_after, $srcName)
  $report.index_before = $idxBefore
  $report.index_after = $idxAfter
  $report.moved_cells = ($idxAfter - $idxBefore)
  $report.expected_cells = $Cells
  Check ($idxAfter -eq ($idxBefore + $Cells)) "dragged chip advanced exactly $Cells cells (moved $($idxAfter - $idxBefore))"

  $null = AD @('screenshot', (Join-Path $evidence 'after-multi-drag.png'), '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window)
  $report.status = 'passed'
}
catch {
  $report.status = 'failed'
  $report.error = $_.Exception.Message
  if ($null -ne $script:window) {
    try {
      $null = AD @('screenshot', (Join-Path $evidence 'failure.png'), '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window) $true
    } catch { }
    try {
      $ch = Chips
      $report.order_at_failure = @($ch | ForEach-Object { [string]$_.name })
    } catch { }
  }
}
finally {
  if ($null -ne $p -and -not $p.HasExited) {
    if (-not $p.WaitForExit(220000)) { $report.cleanup_error = 'Owned app self-close timed out; no forced kill.' }
  }
  if ($null -ne $p) {
    $p.Refresh()
    $report.exit_code = $p.ExitCode
    if ($p.ExitCode -ne 0) { $report.status = 'failed'; $report.cleanup_error = "Native exit: $($p.ExitCode)" }
  }
  $report.finished = (Get-Date -Format o)
  $report | ConvertTo-Json -Depth 15 | Set-Content -LiteralPath (Join-Path $evidence 'result.json') -Encoding utf8
  $events | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath (Join-Path $evidence 'actions.json') -Encoding utf8
  Write-Output ("STATUS=" + $report.status)
  if ($report.error) { Write-Output ("ERROR=" + $report.error) }
}
