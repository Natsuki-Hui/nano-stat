param(
  [string]$Executable = (Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'),
  [string]$Name = 'drag-right-20261202'
)
# 真实指针拖动「显示项」芯片，专测向右方向。
#
# 与 verify-drag.ps1 的区别：那个测的是设置弹窗里的传感器行拖拽（纵向、grip 图标）；
# 这个测的是监控页的芯片网格（横向、TouchArea 覆盖层），也就是用户报「往右拖不动」的那块。
#
# 芯片在 Slint 里是自定义 Rectangle + 覆盖整块的 TouchArea，accessible-role=button，
# accessible-label = (enabled ? "隐藏" : "显示") + label，所以 snapshot 能拿到每个芯片的
# bounds——不必靠猜坐标。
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
# 芯片 = accessible-label 以 显示/隐藏 开头、且不是设置弹窗里那些 设置：* 的按钮
function Chips {
  $s = Snap
  return @(Nodes $s.data.tree | Where-Object {
      $_.role -eq 'button' -and $_.bounds -and
      ([string]$_.name) -match '^(显示|隐藏)' -and
      ([string]$_.name) -notmatch '^设置：'
    } | Sort-Object { [double]$_.bounds.y }, { [double]$_.bounds.x })
}

$p = $null
try {
  $p = Start-Process -FilePath $Executable `
    -ArgumentList @('--state-dir', $state, '--hardware-only', '--auto-close', '180') -PassThru `
    -RedirectStandardOutput (Join-Path $evidence 'stdout.log') `
    -RedirectStandardError (Join-Path $evidence 'stderr.log')
  # 主窗口先出现（标题 "NanoStat"）；OSD 窗口标题不同，别混
  $null = AD @('snapshot', '--app', 'nanostat-native-prototype.exe', '--compact',
    '--wait-for', 'button:游戏内监控 OSD 控制台', '--wait-timeout', '25000')
  $ws = AD @('list-windows', '--app', 'nanostat-native-prototype.exe')
  # 标题是 "NanoStat"；--auto-close 到期后主窗口会消失只剩 OSD 窗口，所以按前缀取
  $owned = @($ws.data | Where-Object { $_.pid -eq $p.Id -and ([string]$_.title) -like 'NanoStat*' })
  if ($owned.Count -ne 1) { throw 'Owned main window missing' }
  $script:window = [string]$owned[0].id
  $null = AD @('move-window', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window, '--x', '40', '--y', '20')

  Click '游戏内监控 OSD 控制台'
  $null = AD @('press', 'ctrl+home', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window)
  Start-Sleep -Milliseconds 800

  $before = Chips
  $report.chip_count = $before.Count
  $report.order_before = @($before | ForEach-Object { [string]$_.name })
  if ($before.Count -lt 4) { throw "Could not locate at least 4 chips (found $($before.Count))" }

  # 取第一行前两个芯片。
  # 注意：「显示位置，当前 顶部中间」是标题行（247x47，y 更靠上），不是芯片；
  # 真芯片是 106x30 那一排。按尺寸筛掉标题行，再按 y 分组。
  $chipOnly = @($before | Where-Object {
      [double]$_.bounds.width -lt 200 -and [double]$_.bounds.height -le 40
    })
  $report.chip_only_count = $chipOnly.Count
  $ys = @($chipOnly | ForEach-Object { [double]$_.bounds.y } | Sort-Object)
  $firstY = $ys[0]
  $row1 = @($chipOnly | Where-Object { [Math]::Abs([double]$_.bounds.y - $firstY) -lt 8 } | Sort-Object { [double]$_.bounds.x })
  $report.row_y = $firstY
  $report.row1_count = $row1.Count
  $report.all_y = @($chipOnly | ForEach-Object { [double]$_.bounds.y } | Sort-Object -Unique)
  Check ($row1.Count -ge 2) "first row has at least two chips (found $($row1.Count) at y=$firstY)"
  $a = $row1[0]; $b = $row1[1]
  $ax = [double]$a.bounds.x + [double]$a.bounds.width / 2
  $ay = [double]$a.bounds.y + [double]$a.bounds.height / 2
  $bx = [double]$b.bounds.x + [double]$b.bounds.width / 2
  $by = [double]$b.bounds.y + [double]$b.bounds.height / 2
  Check ($bx -gt $ax) 'second chip is to the RIGHT of the first'
  $report.drag = [ordered]@{
    from_chip = [string]$a.name
    to_chip   = [string]$b.name
    from      = @($ax, $ay)
    to        = @($bx, $by)
    dx        = ($bx - $ax)
  }

  $null = AD @('focus-window', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window) $true
  Start-Sleep -Milliseconds 400
  # 往右拖一格：慢速 900ms，松手前停 400ms
  $null = AD @('drag', '--from-xy', "$ax,$ay", '--to-xy', "$bx,$by",
    '--duration', '900', '--drop-delay', '400', '--timeout-ms', '20000', '--headed')
  Start-Sleep -Milliseconds 700

  $after = Chips
  $report.order_after = @($after | ForEach-Object { [string]$_.name })
  $setBefore = ($report.order_before | Sort-Object) -join '|'
  $setAfter = ($report.order_after | Sort-Object) -join '|'
  $report.right_drag_changed_order = (($report.order_before -join '|') -ne ($report.order_after -join '|'))
  Check ($setBefore -eq $setAfter) 'right drag preserved every chip (no loss or duplicate)'
  Check $report.right_drag_changed_order 'RIGHT drag changed the chip order'

  $null = AD @('screenshot', (Join-Path $evidence 'after-right-drag.png'), '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window)
  $report.status = 'passed'
}
catch {
  $report.status = 'failed'
  $report.error = $_.Exception.Message
  if ($null -ne $script:window) {
    try {
      $null = AD @('screenshot', (Join-Path $evidence 'failure.png'), '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window) $true
    } catch { }
  }
}
finally {
  if ($null -ne $p -and -not $p.HasExited) {
    if (-not $p.WaitForExit(200000)) { $report.cleanup_error = 'Owned app self-close timed out; no forced kill.' }
  }
  if ($null -ne $p) {
    $p.Refresh()
    $report.exit_code = $p.ExitCode
    if ($p.ExitCode -ne 0) { $report.status = 'failed'; $report.cleanup_error = "Native exit: $($p.ExitCode)" }
  }
  $report.finished = Get-Date -Format o
  $report | ConvertTo-Json -Depth 15 | Set-Content -LiteralPath (Join-Path $evidence 'result.json') -Encoding utf8
  $events | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath (Join-Path $evidence 'actions.json') -Encoding utf8
  Write-Output ("STATUS=" + $report.status)
  if ($report.error) { Write-Output ("ERROR=" + $report.error) }
}
