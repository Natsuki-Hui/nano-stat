param([string]$Name='round-2')
$ErrorActionPreference='Stop'
$base=Join-Path $PSScriptRoot '..\.runtime\ui-parity'
$evidence=Join-Path $base $Name
if(Test-Path -LiteralPath $evidence){throw 'Choose a new capture directory; no evidence is overwritten.'}
New-Item -ItemType Directory -Path $evidence | Out-Null
$evidence=(Resolve-Path -LiteralPath $evidence).Path
$env:AGENT_DESKTOP_HOME=(Resolve-Path -LiteralPath (Join-Path $base '..\agent-desktop')).Path
if(@(Get-Process -Name nanostat-native-prototype -ErrorAction SilentlyContinue).Count){throw 'Another native instance is already running.'}
$events=[Collections.Generic.List[object]]::new()
function AD([string[]]$Arguments){
  $raw=& agent-desktop @Arguments
  $r=($raw -join "`n") | ConvertFrom-Json
  $events.Add($r)
  if(-not $r.ok){throw ($r.error | ConvertTo-Json -Depth 10 -Compress)}
  return $r
}
function Collect($Node,[string]$Name){
  $hits=@()
  if($Node.role -eq 'button' -and $Node.name -eq $Name -and $Node.ref_id){$hits+=$Node}
  foreach($child in $Node.children){$hits+=Collect $child $Name}
  return $hits
}
function Snapshot {
  return AD @('snapshot','--app','nanostat-native-prototype.exe','--compact','--include-bounds','--timeout-ms','8000')
}
function Click([string]$Name){
  # Act only on a control that is unique right now; a safe, undelivered stale ref
  # gets exactly one fresh-snapshot retry.
  for($attempt=0;$attempt -lt 3;$attempt++){
    if($attempt -gt 0){Start-Sleep -Milliseconds 250}
    $snapshot=Snapshot
    $hits=@(Collect $snapshot.data.tree $Name)
    if($hits.Count -eq 0 -and $attempt -lt 2){continue}
    if($hits.Count -ne 1){throw ('Button not unique: '+$Name+' (count='+$hits.Count+')')}
    $r=AD @('click',[string]$hits[0].ref_id) $true
    if($r.ok){return}
    $safe=$r.error.disposition.delivery -eq 'not_delivered' -and $r.error.disposition.retry -eq 'safe'
    if($safe -and $attempt -eq 0){continue}
    throw ($r.error | ConvertTo-Json -Depth 8 -Compress)
  }
}
function Capture([string]$Name){
  $null=AD @('restore','--app','nanostat-native-prototype.exe')
  $null=AD @('move-window','--app','nanostat-native-prototype.exe','--x','80','--y','32')
  $s=Snapshot
  $s | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath (Join-Path $evidence ($Name+'.json')) -Encoding utf8
  $null=AD @('screenshot',(Join-Path $evidence ($Name+'.png')),'--app','nanostat-native-prototype.exe')
}
$p=$null
try{
  $p=Start-Process -FilePath (Join-Path $base '..\..\target\release\nanostat-native-prototype.exe') -ArgumentList @('--state-dir',(Join-Path $base 'native-state'),'--trace',(Join-Path $evidence 'samples.jsonl'),'--auto-close','120') -PassThru -RedirectStandardOutput (Join-Path $evidence 'stdout.log') -RedirectStandardError (Join-Path $evidence 'stderr.log')
  $p.Id | Set-Content -LiteralPath (Join-Path $evidence 'pid.txt') -Encoding utf8
  $null=AD @('snapshot','--app','nanostat-native-prototype.exe','--compact','--wait-for','button:设置','--wait-timeout','20000')
  $s=Snapshot
  if(@(Collect $s.data.tree '切换主题，当前浅色').Count -eq 1){Click '切换主题，当前浅色'}
  $s=Snapshot
  if(@(Collect $s.data.tree '切换主题，当前跟随系统').Count -eq 1){Click '切换主题，当前跟随系统'}
  Capture 'native-home-dark'
  Click '切换主题，当前深色'
  Capture 'native-home-light'
  Click '游戏内监控 OSD 控制台'
  Capture 'native-monitor-light'
  Click '设置'
  Capture 'native-settings-light'
  Click '关闭设置'
  Click '切换主题，当前浅色'
  Click '切换主题，当前跟随系统'
  Capture 'native-monitor-dark'
  Click '设置'
  Capture 'native-settings-dark'
  Click '关闭设置'
  Click '硬件总览 系统遥测'
  Click '收起侧栏'
  Capture 'native-home-collapsed'
  Click '展开侧栏'
  Write-Output ('Capture completed: '+$evidence)
}finally{
  $events | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath (Join-Path $evidence 'actions.json') -Encoding utf8
  if($null -ne $p -and -not $p.HasExited){
    # The app owns a self-close timer; never terminate another app or kill by name.
    if(-not $p.WaitForExit(140000)){throw 'Native self-close did not finish; no forced termination.'}
  }
  if($null -ne $p){$p.Refresh(); Write-Output ('Capture native exit: '+$p.ExitCode); if($p.ExitCode -ne 0){exit $p.ExitCode}}
}
