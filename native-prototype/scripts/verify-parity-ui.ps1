param([string]$Name='interaction-final',[string]$Executable=(Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'))
$ErrorActionPreference='Stop'
throw 'Historical modal UI test disabled: controls no longer match the inline monitor UI and resource-dir is missing. Use docs/NATIVE-ACCEPTANCE.md; foreground actions need explicit authorization.'
$root=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$base=Join-Path $root '.runtime\ui-parity'
$evidence=Join-Path $base $Name
if(Test-Path -LiteralPath $evidence){throw 'Choose a new evidence directory; results are never overwritten.'}
if(@(Get-Process -Name nanostat-native-prototype -ErrorAction SilentlyContinue).Count){throw 'Another native instance exists; refusing ambiguous actions.'}
New-Item -ItemType Directory -Path $evidence | Out-Null
$state=Join-Path $evidence 'state'
New-Item -ItemType Directory -Path $state | Out-Null
$env:AGENT_DESKTOP_HOME=Join-Path $root '.runtime\agent-desktop'
$events=[Collections.Generic.List[object]]::new()
$report=[ordered]@{status='running';started=(Get-Date -Format o);executable_sha256=(Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash;checks=[Collections.Generic.List[string]]::new()}
$script:window=$null
function AD([string[]]$Arguments,[bool]$AllowFailure=$false){
 $raw=& agent-desktop @Arguments
 $r=($raw -join "`n") | ConvertFrom-Json
 $events.Add($r)
 if(-not $r.ok -and -not $AllowFailure){throw ($r.error | ConvertTo-Json -Depth 8 -Compress)}
 return $r
}
function Nodes($Node){$Node;foreach($child in $Node.children){Nodes $child}}
function Snap {return AD @('snapshot','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--compact','--max-depth','40','--include-bounds','--timeout-ms','8000')}
function Node([string]$Name,[string]$Role='button'){
 $s=Snap
 $list=@(Nodes $s.data.tree | Where-Object {$_.name -eq $Name -and $_.role -eq $Role})
 if($list.Count -ne 1 -or -not $list[0].ref_id){throw "Nonunique/missing control $Role : $Name (count=$($list.Count))"}
 return $list[0]
}
function Click([string]$Name){
 # A snapshot taken while Slint is rebuilding the sensor model can go stale before
 # the click resolves. `not_delivered` + `retry: safe` means nothing reached the
 # app, so refresh once and retry that single click; never retry a delivery.
 for($attempt=0;$attempt -lt 2;$attempt++){
  $n=Node $Name
  $r=AD @('click',[string]$n.ref_id) $true
  if($r.ok){return}
  $safe=$r.error.disposition.delivery -eq 'not_delivered' -and $r.error.disposition.retry -eq 'safe'
  if($r.error.code -eq 'STALE_REF' -and $safe -and $attempt -eq 0){continue}
  throw ($r.error | ConvertTo-Json -Depth 8 -Compress)
 }
}
function Value([string]$Name,[string]$Value){
 $suffix=if($Name -eq '背景不透明度'){'%'}else{'px'}
 for($attempt=0;$attempt -lt 2;$attempt++){
  $n=Node $Name 'slider';$r=AD @('set-value',[string]$n.ref_id,$Value) $true
  if(-not $r.ok){
   $rangeDelivered=@($r.error.details.after_action.steps|Where-Object {$_.label -eq 'RangeValuePattern.SetValue' -and $_.outcome -eq 'succeeded'}).Count -eq 1
   if($r.error.code -eq 'STALE_REF' -and $r.error.disposition.retry -eq 'safe' -and $attempt -eq 0){
    # The adapter explicitly confirmed no delivery; inspect current value, then
    # refresh the snapshot before the single safe retry it recommends.
    $state=Snap;$pill=@(Nodes $state.data.tree|Where-Object {$_.role -eq 'statictext' -and $_.name -eq ($Value+$suffix)})
    if($pill.Count -gt 0){return}
    continue
   }
   if(-not ($r.error.details.kind -eq 'post_action_verification' -and $rangeDelivered)){throw ($r.error|ConvertTo-Json -Depth 8 -Compress)}
  }
  $after=Snap;$pill=@(Nodes $after.data.tree|Where-Object {$_.role -eq 'statictext' -and $_.name -eq ($Value+$suffix)})
  if($pill.Count -gt 0){return}
  throw "Independent visible slider readback failed: $Name=$Value"
 }
 throw "Slider ref remained stale after the one safe refresh: $Name"
}
function Config {return ([IO.File]::ReadAllText((Join-Path $state 'settings.json')) | ConvertFrom-Json)}
function Check([bool]$Passed,[string]$Label){if(-not $Passed){throw "Check failed: $Label"};$report.checks.Add($Label)}
function Capture([string]$Name){$null=AD @('restore','--app','nanostat-native-prototype.exe','--window-id',$script:window);$null=AD @('screenshot',(Join-Path $evidence ($Name+'.png')),'--app','nanostat-native-prototype.exe','--window-id',$script:window)}
$p=$null
try{
 $p=Start-Process -FilePath $Executable -ArgumentList @('--state-dir',$state,'--trace',(Join-Path $evidence 'samples.jsonl'),'--auto-close','150') -PassThru -RedirectStandardOutput (Join-Path $evidence 'stdout.log') -RedirectStandardError (Join-Path $evidence 'stderr.log')
 $null=AD @('snapshot','--app','nanostat-native-prototype.exe','--compact','--wait-for','button:设置','--wait-timeout','20000')
 $ws=AD @('list-windows','--app','nanostat-native-prototype.exe')
 $owned=@($ws.data | Where-Object {$_.pid -eq $p.Id -and $_.title -eq 'NanoStat'})
 if($owned.Count -ne 1){throw 'Owned main window missing'}
 $script:window=[string]$owned[0].id
 $null=AD @('move-window','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--x','64','--y','24')
 Click '收起侧栏';$null=Node '展开侧栏';Click '展开侧栏';Check $true 'sidebar collapse/expand'
 Click '游戏内监控 OSD 控制台'
 Click '设置'
 $null=AD @('press','ctrl+end','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--headed')
 Value '文字大小' '16';Value '字段间距' '6';Value '背景不透明度' '60'
 $null=AD @('press','ctrl+home','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--headed')
 $s=Snap;$toggle=@(Nodes $s.data.tree | Where-Object {$_.name -eq '设置：显示实际 1% Low' -and $_.role -eq 'button'});$lowExpected=$toggle.Count -eq 1
 Click $(if($lowExpected){'设置：显示实际 1% Low'}else{'设置：隐藏实际 1% Low'})
 Click '下移渲染模式'
 Click 'CPU温度所在行'
 # Popup options expose a text label; click once using a fresh reference.
 $s=Snap;$option=@(Nodes $s.data.tree | Where-Object {$_.name -eq '第2行' -and $_.ref_id -and $_.role -eq 'button'})
 if($option.Count -ne 1){throw 'Second-row popup option is not uniquely accessible'}
 $null=AD @('click',[string]$option[0].ref_id)
 Click '第2行监控项'
 $s=Snap;$text=@(Nodes $s.data.tree | Where-Object role -eq 'statictext' | Select-Object -ExpandProperty name)
 Check ($text -contains 'CPU Package') 'sensor row reassignment/filter'
 Capture 'settings-row-2'
 Click '保存设置'
 $c=Config
 Check ($c.font_size -eq 16 -and $c.item_gap -eq 6 -and $c.opacity -eq 60) 'slider persistence'
 Check ([bool]$c.display_items.fps_1pct -eq $lowExpected) 'visibility switch persistence'
 Check ($c.item_rows.cpu_temp -eq 2) 'row persistence'
 $visible=@($c.item_order | Where-Object {$_ -ne 'fg_type'})
 Check ($visible[0] -eq 'fps' -and $visible[1] -eq 'api') 'visible sorting persistence'
 Click '刷新'
 $c=Config;Check ($c.font_size -eq 16 -and $c.item_rows.cpu_temp -eq 2) 'refresh preserves committed settings'
 Click '切换主题，当前深色';$null=Node '切换主题，当前浅色'
 Click '切换主题，当前浅色';$null=Node '切换主题，当前跟随系统'
 Click '切换主题，当前跟随系统';$null=Node '切换主题，当前深色'
 Check $true 'titlebar theme three-state cycle'
 Click '设置'
  # Reopened modal: verify keyboard scroll and Esc→main focus restoration.
  Click '第1行监控项'
  $null=AD @('focus-window','--app','nanostat-native-prototype.exe','--window-id',$script:window) $true
  Start-Sleep -Milliseconds 300
  $null=AD @('press','ctrl+end','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--headed')
  $s=Snap
  Check (@(Nodes $s.data.tree|Where-Object {$_.name -eq '游戏内监控设置'}).Count -eq 1) 'reopened modal remains visible after End'
  $null=AD @('focus-window','--app','nanostat-native-prototype.exe','--window-id',$script:window) $true
  Start-Sleep -Milliseconds 300
  $null=AD @('press','ctrl+home','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--headed')
  $null=AD @('press','escape','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--headed')
  $s=Snap
  Check (@(Nodes $s.data.tree|Where-Object {$_.name -eq '游戏内监控设置'}).Count -eq 0) 'Escape closes modal'
 $null=AD @('press','f1','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--headed')
 Start-Sleep -Milliseconds 700
 $s=Snap
 Check (@(Nodes $s.data.tree|Where-Object {$_.name -eq 'System / about'}).Count -eq 1) 'F1 opens the About page'
 Check (($s|ConvertTo-Json -Depth 35) -match '#MadeWithSlint') 'About page carries official AboutSlint attribution'
 Check (@(Nodes $s.data.tree|Where-Object {$_.role -eq 'button' -and $_.name -eq '关于 版本与许可'}).Count -eq 1) 'sidebar exposes the About entry'
 $null=AD @('screenshot',(Join-Path $evidence 'about-page.png'),'--app','nanostat-native-prototype.exe','--window-id',$script:window)
  Click '硬件总览 系统遥测'
 $null=AD @('resize-window','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--width','1500','--height','900')
 Capture 'hardware-1200x720'
 Click '最大化窗口';$null=Node '还原窗口';Click '还原窗口';Check $true 'maximize/restore'
 $catalog=@(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name)
 $ids=@($p.Id)
 do{$next=@($catalog|Where-Object {$_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids}|Select-Object -ExpandProperty ProcessId);$ids+=$next}while($next.Count)
 $tree=@($catalog|Where-Object {$_.ProcessId -in $ids})
 Check (@($tree|Where-Object Name -match 'msedge|chrome|webview').Count -eq 0) 'no browser child processes'
 $live=Get-Process -Id $p.Id -ErrorAction Stop
 Check (@($live.Modules|Where-Object ModuleName -match 'WebView2').Count -eq 0) 'no WebView2 modules'
 $report.process_tree=$tree
 Click '最小化窗口'
 $after=AD @('list-windows','--app','nanostat-native-prototype.exe')
 Check (@($after.data|Where-Object {$_.id -eq $script:window -and $_.minimized}).Count -eq 1) 'minimize'
 $null=AD @('restore','--app','nanostat-native-prototype.exe','--window-id',$script:window)
 Click '关闭主窗口'
 $after=AD @('list-windows','--app','nanostat-native-prototype.exe')
 Check (@($after.data|Where-Object {$_.id -eq $script:window -and $_.visible -and -not $_.minimized}).Count -eq 0) 'close hides main without exiting collector'
 Check (-not $p.HasExited) 'hidden native event loop remains alive'

 $report.status='passed'
}catch{$report.status='failed';$report.error=$_.Exception.Message;throw}
finally{
 if($null -ne $p -and -not $p.HasExited){if(-not $p.WaitForExit(170000)){$report.cleanup_error='Owned app self-close timed out; no forced kill.'}}
 if($null -ne $p){$p.Refresh();$report.exit_code=$p.ExitCode;if($p.ExitCode -ne 0){$report.status='failed';$report.cleanup_error="Native exit: $($p.ExitCode)"}}
 $report.finished=Get-Date -Format o
 $report|ConvertTo-Json -Depth 15|Set-Content -LiteralPath (Join-Path $evidence 'result.json') -Encoding utf8
 $events|ConvertTo-Json -Depth 40|Set-Content -LiteralPath (Join-Path $evidence 'actions.json') -Encoding utf8
}
