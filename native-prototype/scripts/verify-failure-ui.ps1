param([string]$Executable=(Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'),[string]$Evidence=(Join-Path $PSScriptRoot '..\.runtime\ui-parity\failure-final'))
$ErrorActionPreference='Stop'
$Executable=(Resolve-Path -LiteralPath $Executable).Path
$root=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
if(Test-Path -LiteralPath $Evidence){throw 'Use a new evidence directory; no overwrite.'}
if(@(Get-Process -Name nanostat-native-prototype -ErrorAction SilentlyContinue).Count){throw 'Another native instance exists; refusing ambiguous actions.'}
New-Item -ItemType Directory -Path $Evidence | Out-Null
$Evidence=(Resolve-Path -LiteralPath $Evidence).Path
$env:AGENT_DESKTOP_HOME=Join-Path $root '.runtime\agent-desktop'
$blocker=Join-Path $Evidence 'not-a-directory'
[IO.File]::WriteAllText($blocker,'owned test sentinel; never replace this file')
$sentinel=(Get-FileHash -LiteralPath $blocker -Algorithm SHA256).Hash
$events=[Collections.Generic.List[object]]::new()
$report=[ordered]@{status='running';started=(Get-Date -Format o);executable_sha256=(Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash}
$script:window=$null
function AD([string[]]$Arguments,[bool]$AllowFailure=$false){$raw=& agent-desktop @Arguments;$r=($raw -join "`n")|ConvertFrom-Json;$events.Add($r);if(-not $r.ok -and -not $AllowFailure){throw ($r.error|ConvertTo-Json -Depth 8 -Compress)};return $r}
function Nodes($Node){$Node;foreach($child in $Node.children){Nodes $child}}
function Snap {return AD @('snapshot','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--compact','--max-depth','40','--timeout-ms','8000')}
function Click([string]$Name){$s=Snap;$n=@(Nodes $s.data.tree|Where-Object {$_.role -eq 'button' -and $_.name -eq $Name});if($n.Count -ne 1 -or -not $n[0].ref_id){throw "Nonunique/missing button $Name"};return AD @('click',[string]$n[0].ref_id) $true}
$p=$null
try{
 $p=Start-Process -FilePath $Executable -ArgumentList @('--state-dir',$blocker,'--hardware-only','--auto-close','55') -PassThru -RedirectStandardOutput (Join-Path $Evidence 'stdout.log') -RedirectStandardError (Join-Path $Evidence 'stderr.log')
 $null=AD @('snapshot','--app','nanostat-native-prototype.exe','--compact','--wait-for','button:设置','--wait-timeout','20000')
 $ws=AD @('list-windows','--app','nanostat-native-prototype.exe');$owned=@($ws.data|Where-Object {$_.pid -eq $p.Id -and $_.title -eq 'NanoStat'});if($owned.Count -ne 1){throw 'Owned main window missing'};$script:window=[string]$owned[0].id
 $null=AD @('move-window','--app','nanostat-native-prototype.exe','--window-id',$script:window,'--x','64','--y','24')
 $null=Click '设置'
 $report.single_enable_action=Click '已关闭'
 $s=Snap;$stillOff=@(Nodes $s.data.tree|Where-Object {$_.role -eq 'button' -and $_.name -eq '已关闭'});if($stillOff.Count -ne 1){throw 'Failed global enable did not roll back'}
 $null=AD @('press','end','--app','nanostat-native-prototype.exe','--window-id',$script:window)
 $s=Snap;$errors=@(Nodes $s.data.tree|Where-Object {$_.role -eq 'statictext' -and $_.name -like '保存失败：*'}|Select-Object -ExpandProperty name)
 if($errors.Count -eq 0){throw 'Persistence error is not visibly exposed'}
 $report.save_failure_visible=$true;$report.enabled_rolled_back=$true;$report.feedback=$errors
 $null=Click '浅色'
 $s=Snap;$themeErrors=@(Nodes $s.data.tree|Where-Object {$_.role -eq 'statictext' -and $_.name -like '*主题保存失败*'}|Select-Object -ExpandProperty name)
 if($themeErrors.Count -eq 0){throw 'Theme persistence failure not exposed'};$report.theme_failure_visible=$true
 $report.single_save_action=Click '保存设置'
 $s=Snap;if(@(Nodes $s.data.tree|Where-Object {$_.name -eq '游戏内监控设置'}).Count -eq 0){throw 'Failed explicit save incorrectly dismissed dialog'}
 $report.failed_save_keeps_dialog_open=$true
 if((Get-FileHash -LiteralPath $blocker -Algorithm SHA256).Hash -ne $sentinel){throw 'Sentinel was overwritten'};$report.sentinel_preserved=$true
 $null=AD @('screenshot',(Join-Path $Evidence 'failure.png'),'--app','nanostat-native-prototype.exe','--window-id',$script:window)
 $report.status='passed'
}catch{$report.status='failed';$report.error=$_.Exception.Message;throw}
finally{
 if($null -ne $p -and -not $p.HasExited){if(-not $p.WaitForExit(75000)){$report.cleanup_error='Owned self-close timeout; no forced termination.'}}
 if($null -ne $p){$p.Refresh();$report.exit_code=$p.ExitCode}
 $report.finished=Get-Date -Format o
 $report|ConvertTo-Json -Depth 15|Set-Content -LiteralPath (Join-Path $Evidence 'result.json') -Encoding utf8
 $events|ConvertTo-Json -Depth 40|Set-Content -LiteralPath (Join-Path $Evidence 'actions.json') -Encoding utf8
}
