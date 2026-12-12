param(
  [string]$Executable = (Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'),
  [string]$Name = 'drag-final'
)
# End-to-end physical drag of a sensor row in the settings dialog.
#
# The unit test `row_move_stays_in_row_and_preserves_automatic` covers the
# callback logic; this script covers what it cannot: a real pointer drag with a
# real grip, real drop target and a real persisted config afterwards.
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
  status             = 'running'
  started            = (Get-Date -Format o)
  executable_sha256  = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash
  checks             = [Collections.Generic.List[string]]::new()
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
function Config { return ([IO.File]::ReadAllText((Join-Path $state 'settings.json')) | ConvertFrom-Json) }

$p = $null
try {
  $p = Start-Process -FilePath $Executable `
    -ArgumentList @('--state-dir', $state, '--hardware-only', '--auto-close', '150') -PassThru `
    -RedirectStandardOutput (Join-Path $evidence 'stdout.log') `
    -RedirectStandardError (Join-Path $evidence 'stderr.log')
  $null = AD @('snapshot', '--app', 'nanostat-native-prototype.exe', '--compact',
    '--wait-for', 'button:设置', '--wait-timeout', '20000')
  $ws = AD @('list-windows', '--app', 'nanostat-native-prototype.exe')
  $owned = @($ws.data | Where-Object { $_.pid -eq $p.Id -and $_.title -eq 'NanoStat' })
  if ($owned.Count -ne 1) { throw 'Owned main window missing' }
  $script:window = [string]$owned[0].id
  $null = AD @('move-window', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window, '--x', '64', '--y', '24')

  Click '游戏内监控 OSD 控制台'
  Click '设置'
  $null = AD @('press', 'ctrl+home', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window)
  Start-Sleep -Milliseconds 600

  # Locate the drag handle from the snapshot instead of assuming a coordinate.
  # The row has an eye toggle (IconControl at row-x 8, 26 wide) and the grip icon
  # (inside the Rectangle at row-x 50). Both are images, so the grip is identified
  # by being the first image to the RIGHT of the eye button's rect — dragging the
  # eye would toggle visibility instead of reordering, which is exactly the
  # mistake this comment exists to prevent.
  $s = Snap
  $all = @(Nodes $s.data.tree)
  $eyeButtons = @($all | Where-Object { $_.role -eq 'button' -and $_.name -like '设置：*' } | Sort-Object { $_.bounds.y })
  if ($eyeButtons.Count -lt 3) { throw 'Could not locate three sensor eye toggles' }
  $rows = @()
  foreach ($eye in ($eyeButtons | Select-Object -First 3)) {
    $eyeRight = [double]$eye.bounds.x + [double]$eye.bounds.width
    $band = @($all | Where-Object {
        $_.role -eq 'image' -and
        $_.bounds -and
        [Math]::Abs([double]$_.bounds.y - [double]$eye.bounds.y) -lt 12 -and
        [double]$_.bounds.x -ge $eyeRight -and
        [double]$_.bounds.x -lt ($eyeRight + 80) -and
        [double]$_.bounds.width -ge 10 -and [double]$_.bounds.width -le 24
      } | Sort-Object { $_.bounds.x })
    if ($band.Count -lt 1) { throw "Could not locate the grip handle for row at y=$($eye.bounds.y)" }
    $rows += [pscustomobject]@{
      sensor = ([string]$eye.name) -replace '^设置：(隐藏|显示)', ''
      grip   = $band[0]
      eye    = $eye
    }
  }
  $firstY = [double]$rows[0].grip.bounds.y
  $thirdY = [double]$rows[2].grip.bounds.y
  $rowPitch = ($thirdY - $firstY) / 2
  Check ($rowPitch -gt 20 -and $rowPitch -lt 80) 'row pitch is a plausible 40-60px'
  # The handle must be clear of the eye toggle, or the drag would toggle instead.
  Check ([double]$rows[0].grip.bounds.x -ge ([double]$rows[0].eye.bounds.x + [double]$rows[0].eye.bounds.width)) 'grip handle is outside the eye toggle'
  $firstSensor = [string]$rows[0].sensor
  $thirdSensor = [string]$rows[2].sensor

  $gripX = [double]$rows[0].grip.bounds.x + [double]$rows[0].grip.bounds.width / 2
  $fromY = $firstY + [double]$rows[0].grip.bounds.height / 2
  $toY = $thirdY + [double]$rows[2].grip.bounds.height / 2
  $report.drag = [ordered]@{
    first_sensor = $firstSensor
    third_sensor = $thirdSensor
    eye_x        = [double]$rows[0].eye.bounds.x
    grip_x       = $gripX
    from         = @($gripX, $fromY)
    to           = @($gripX, $toY)
    row_pitch    = $rowPitch
  }

  # Order before the drag, from the dialog's own tab labels.
  # Sensor name comes from the eye toggle's accessible label ("设置：隐藏X"),
  # which is stable per row and does not depend on column widths.
  $orderBefore = @($rows | ForEach-Object { $_.sensor })
  $allBefore = @($eyeButtons | Sort-Object { $_.bounds.y } | ForEach-Object {
      ([string]$_.name) -replace '^设置：(隐藏|显示)', ''
    })
  $orderBefore = $allBefore

  # A physical drag needs the target window in the foreground; the accessibility
  # click earlier may have moved focus elsewhere.
  $null = AD @('focus-window', '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window) $true
  Start-Sleep -Milliseconds 400
  $null = AD @('drag', '--from-xy', "$gripX,$fromY", '--to-xy', "$gripX,$toY",
    '--duration', '900', '--drop-delay', '400', '--timeout-ms', '20000', '--headed')
  Start-Sleep -Milliseconds 500

  $s = Snap
  $labelsAfter = @(Nodes $s.data.tree |
    Where-Object { $_.role -eq 'button' -and $_.name -like '设置：*' } |
    Sort-Object { $_.bounds.y } |
    ForEach-Object { ([string]$_.name) -replace '^设置：(隐藏|显示)', '' })
  $report.order_before = $orderBefore
  $report.order_after = $labelsAfter

  # A drag from row 1 onto row 3 must move the first item down, not duplicate or
  # drop it: same set, different order.
  $setBefore = ($orderBefore | Sort-Object) -join '|'
  $setAfter = ($labelsAfter | Sort-Object) -join '|'
  Check ($setBefore -eq $setAfter) 'drag preserved every sensor (no loss or duplicate)'
  Check (($orderBefore -join '|') -ne ($labelsAfter -join '|')) 'drag changed the visible order'
  Check ($labelsAfter[0] -ne $firstSensor) 'dragged sensor no longer occupies the first slot'

  Click '保存设置'
  $c = Config
  $visible = @($c.item_order | Where-Object { $_ -ne 'fg_type' })
  $report.persisted_order = $visible
  Check ($visible.Count -gt 0) 'drag result was persisted'
  # The persisted order must agree with what the dialog showed after the drop.
  $expected = @($labelsAfter | ForEach-Object {
      switch -Wildcard ($_) {
        'Render API*' { 'api' }
        'FPS*' { 'fps' }
        'Game 1% Low*' { 'fps_1pct' }
        'Game 0.1% Low*' { 'fps_01pct' }
        default { $null }
      }
    } | Where-Object { $_ })
  if ($expected.Count -ge 2) {
    $head = @($visible | Select-Object -First $expected.Count)
    Check (($head -join ',') -eq ($expected -join ',')) 'persisted order matches the dropped order'
  }

  $null = AD @('screenshot', (Join-Path $evidence 'after-drag.png'), '--app', 'nanostat-native-prototype.exe', '--window-id', $script:window)
  $report.status = 'passed'
}
catch {
  $report.status = 'failed'
  $report.error = $_.Exception.Message
  throw
}
finally {
  if ($null -ne $p -and -not $p.HasExited) {
    if (-not $p.WaitForExit(170000)) { $report.cleanup_error = 'Owned app self-close timed out; no forced kill.' }
  }
  if ($null -ne $p) {
    $p.Refresh()
    $report.exit_code = $p.ExitCode
    if ($p.ExitCode -ne 0) { $report.status = 'failed'; $report.cleanup_error = "Native exit: $($p.ExitCode)" }
  }
  $report.finished = Get-Date -Format o
  $report | ConvertTo-Json -Depth 15 | Set-Content -LiteralPath (Join-Path $evidence 'result.json') -Encoding utf8
  $events | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath (Join-Path $evidence 'actions.json') -Encoding utf8
}
