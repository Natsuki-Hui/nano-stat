param(
  [string]$Executable = (Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'),
  [string]$Name = 'tray-final'
)
# End-to-end system-tray test.
#
# The tray is a real `Shell_NotifyIconW` icon; its menu is a native Win32 popup
# opened by `TrackPopupMenu`, which the accessibility tree does not expose.
# This script drives it the way the shell does:
#   1. post the icon's documented callback (WM_APP+1, uID 1, WM_RBUTTONUP),
#   2. read the real menu handle with MN_GETHMENU and enumerate the items,
#   3. click the item's own rectangle with a physical mouse click.
# Nothing here hard-codes menu order or coordinates; both come from the menu.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$evidence = Join-Path $root ('.runtime\ui-parity\' + $Name)
if (Test-Path -LiteralPath $evidence) { throw 'Choose a new evidence directory; results are never overwritten.' }
if (@(Get-Process -Name nanostat-native-prototype -ErrorAction SilentlyContinue).Count) {
  throw 'Another native instance exists; refusing ambiguous actions.'
}
New-Item -ItemType Directory -Path $evidence | Out-Null
$env:AGENT_DESKTOP_HOME = Join-Path $root '.runtime\agent-desktop'

$report = [ordered]@{
  status            = 'running'
  started           = (Get-Date -Format o)
  executable_sha256 = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash
  checks            = [Collections.Generic.List[string]]::new()
}
function Check([bool]$Passed, [string]$Label) {
  if (-not $Passed) { throw "Check failed: $Label" }
  $report.checks.Add($Label)
}

Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class Tray {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetMenuStringW(IntPtr h, uint id, StringBuilder s, int n, uint flags);
  [DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr hwnd, IntPtr h, uint id, out RECT r);

  public static IntPtr FindTray(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h,l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid) {
        var c = new StringBuilder(256); GetClassNameW(h, c, 256);
        if (c.ToString() == "SlintSystemTrayWindow") { found = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  // A #32768 popup belonging to our process. Enumerating avoids the null-title
  // marshalling trap of FindWindowW.
  public static IntPtr FindPopup(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h,l) => {
      var c = new StringBuilder(256); GetClassNameW(h, c, 256);
      if (c.ToString() == "#32768") {
        uint p; GetWindowThreadProcessId(h, out p);
        if (p == pid) { found = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static IntPtr MenuHandle(IntPtr popup) { return SendMessageW(popup, 0x01E1, IntPtr.Zero, IntPtr.Zero); }
  public static string[] Items(IntPtr hmenu) {
    int n = GetMenuItemCount(hmenu);
    var arr = new string[n];
    for (uint i = 0; i < n; i++) {
      var sb = new StringBuilder(256);
      GetMenuStringW(hmenu, i, sb, 256, 0x400); // MF_BYPOSITION
      arr[i] = sb.ToString();
    }
    return arr;
  }
  public static int[] Centre(IntPtr popup, IntPtr hmenu, uint id) {
    RECT r;
    if (!GetMenuItemRect(popup, hmenu, id, out r)) return new int[] { -1, -1 };
    return new int[] { (r.L + r.R) / 2, (r.T + r.B) / 2 };
  }
  public static bool TrayRightUp(IntPtr tray) {
    return PostMessageW(tray, 0x8000 + 1, (IntPtr)1, (IntPtr)0x0205);
  }
}
'@

function OpenTrayMenu([int]$processId) {
  $tray = [Tray]::FindTray([uint32]$processId)
  if ($tray -eq [IntPtr]::Zero) { throw 'Slint tray window not found' }
  $null = [Tray]::TrayRightUp($tray)
  $popup = [IntPtr]::Zero
  for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 100
    $popup = [Tray]::FindPopup([uint32]$processId)
    if ($popup -ne [IntPtr]::Zero -and [Tray]::IsWindowVisible($popup)) { break }
  }
  if ($popup -eq [IntPtr]::Zero) { throw 'Tray menu did not open' }
  $hmenu = [Tray]::MenuHandle($popup)
  if ($hmenu -eq [IntPtr]::Zero) { throw 'Tray menu handle unavailable (MN_GETHMENU)' }
  $items = [Tray]::Items($hmenu)
  return [pscustomobject]@{ tray = $tray; popup = $popup; hmenu = $hmenu; items = $items }
}

function InvokeTrayItem([int]$processId, [string]$Title) {
  $m = OpenTrayMenu $processId
  $index = -1
  for ($i = 0; $i -lt $m.items.Count; $i++) { if ($m.items[$i] -eq $Title) { $index = $i; break } }
  if ($index -lt 0) { throw "Tray item '$Title' not found in: $($m.items -join ' / ')" }
  $pt = [Tray]::Centre($m.popup, $m.hmenu, [uint32]$index)
  if ($pt[0] -lt 0) { throw "Could not read the rect of tray item '$Title'" }
  $click = & agent-desktop mouse-click --xy "$($pt[0]),$($pt[1])" --headed 2>&1
  $parsed = ($click -join "`n") | ConvertFrom-Json
  if (-not $parsed.ok) { throw ($parsed.error | ConvertTo-Json -Depth 6 -Compress) }
  return [pscustomobject]@{ items = $m.items; index = $index; point = $pt }
}

$p = $null
try {
  $state = Join-Path $evidence 'state'
  New-Item -ItemType Directory -Path $state | Out-Null
  [IO.File]::WriteAllText((Join-Path $state 'settings.json'),
    '{ "enabled": true, "position": "TopCenter", "font_size": 15, "item_gap": 8, "opacity": 45, "refresh_interval": 1000 }')

  $p = Start-Process -FilePath $Executable `
    -ArgumentList @('--state-dir', $state, '--hardware-only', '--auto-close', '240') -PassThru `
    -RedirectStandardOutput (Join-Path $evidence 'stdout.log') `
    -RedirectStandardError (Join-Path $evidence 'stderr.log')
  Start-Sleep -Seconds 9

  Check ([Tray]::FindTray([uint32]$p.Id) -ne [IntPtr]::Zero) 'Slint system tray window exists in our process'

  $wins = & agent-desktop list-windows --app nanostat-native-prototype.exe | ConvertFrom-Json
  $main = @($wins.data | Where-Object { $_.pid -eq $p.Id -and $_.title -eq 'NanoStat' })
  if ($main.Count -ne 1) { throw 'Owned main window missing' }
  $script:window = [string]$main[0].id
  $null = & agent-desktop restore --app nanostat-native-prototype.exe --window-id $script:window 2>&1

  # --- 1. Menu contents are the expected three actions. ---------------------
  $menu = OpenTrayMenu $p.Id
  $report.menu_items = $menu.items
  Check ($menu.items -contains '显示主窗口') 'tray menu offers 显示主窗口'
  Check ($menu.items -contains '界面引擎') 'tray menu offers 界面引擎'
  Check ($menu.items -contains '退出') 'tray menu offers 退出'
  $null = & agent-desktop press --app nanostat-native-prototype.exe escape 2>&1
  Start-Sleep -Milliseconds 500

  # --- 2. 显示主窗口 restores a hidden window. ------------------------------
  $s = & agent-desktop snapshot --app nanostat-native-prototype.exe --window-id $script:window --compact --max-depth 40 --timeout-ms 8000 | ConvertFrom-Json
  function Walk($n) { $n; foreach ($c in $n.children) { Walk $c } }
  $closeBtn = @(Walk $s.data.tree | Where-Object { $_.role -eq 'button' -and $_.name -eq '关闭主窗口' })
  if ($closeBtn.Count -ne 1) { throw 'Close button missing' }
  & agent-desktop click ([string]$closeBtn[0].ref_id) | Out-Null
  Start-Sleep -Milliseconds 900
  $after = & agent-desktop list-windows --app nanostat-native-prototype.exe | ConvertFrom-Json
  Check (@($after.data | Where-Object { $_.id -eq $script:window -and $_.visible -and -not $_.minimized }).Count -eq 0) 'main window hidden after close button'
  Check (-not $p.HasExited) 'process still alive while hidden'

  $r = InvokeTrayItem $p.Id '显示主窗口'
  $report.show_main = $r.point
  Start-Sleep -Milliseconds 1200
  $after = & agent-desktop list-windows --app nanostat-native-prototype.exe | ConvertFrom-Json
  Check (@($after.data | Where-Object { $_.id -eq $script:window -and $_.visible -and -not $_.minimized }).Count -eq 1) 'tray 显示主窗口 restored the hidden window'

  # --- 3. 退出 with a failing flush must recover instead of quitting. -------
  $settingsPath = Join-Path $state 'settings.json'
  Remove-Item -LiteralPath $settingsPath -Force
  New-Item -ItemType Directory -Path $settingsPath | Out-Null
  [IO.File]::WriteAllText((Join-Path $settingsPath 'blocker.txt'), 'owned test sentinel')

  $s = & agent-desktop snapshot --app nanostat-native-prototype.exe --window-id $script:window --compact --max-depth 40 --timeout-ms 8000 | ConvertFrom-Json
  $settingsBtn = @(Walk $s.data.tree | Where-Object { $_.role -eq 'button' -and $_.name -eq '设置' })
  if ($settingsBtn.Count -ne 1) { throw 'Settings button missing' }
  & agent-desktop click ([string]$settingsBtn[0].ref_id) | Out-Null
  Start-Sleep -Milliseconds 700
  $s = & agent-desktop snapshot --app nanostat-native-prototype.exe --window-id $script:window --compact --max-depth 40 --timeout-ms 8000 | ConvertFrom-Json
  $slider = @(Walk $s.data.tree | Where-Object { $_.role -eq 'slider' -and $_.name -eq '文字大小' })
  if ($slider.Count -ne 1) { throw 'Font-size slider missing' }
  $null = & agent-desktop set-value ([string]$slider[0].ref_id) '17' 2>&1
  Start-Sleep -Milliseconds 1000

  $r = InvokeTrayItem $p.Id '退出'
  $report.failed_exit = $r.point
  Start-Sleep -Seconds 2

  Check (-not $p.HasExited) 'failed tray exit did NOT terminate the process'
  $after = & agent-desktop list-windows --app nanostat-native-prototype.exe | ConvertFrom-Json
  Check (@($after.data | Where-Object { $_.id -eq $script:window -and $_.visible -and -not $_.minimized }).Count -eq 1) 'failed tray exit recovered the main window'
  $s = & agent-desktop snapshot --app nanostat-native-prototype.exe --window-id $script:window --compact --max-depth 40 --timeout-ms 8000 | ConvertFrom-Json
  Check (@(Walk $s.data.tree | Where-Object { $_.name -eq '游戏内监控设置' }).Count -ge 1) 'failed tray exit reopened the settings dialog for retry'
  Check (Test-Path -LiteralPath (Join-Path $settingsPath 'blocker.txt')) 'sentinel survived the failed write'
  $null = & agent-desktop screenshot (Join-Path $evidence 'after-failed-exit.png') --app nanostat-native-prototype.exe --window-id $script:window 2>&1

  # --- 4. 退出 with a healthy state dir really exits and flushes. -----------
  Remove-Item -LiteralPath (Join-Path $settingsPath 'blocker.txt') -Force
  Remove-Item -LiteralPath $settingsPath -Force
  $r = InvokeTrayItem $p.Id '退出'
  $report.healthy_exit = $r.point

  $exited = $p.WaitForExit(90000)
  Check $exited 'healthy tray exit terminated the process'
  $p.Refresh()
  $report.exit_code = $p.ExitCode
  Check ($p.ExitCode -eq 0) 'healthy tray exit reported success'
  $saved = Get-Content -Raw -LiteralPath $settingsPath | ConvertFrom-Json
  $report.persisted_after_exit = [ordered]@{ font_size = $saved.font_size; enabled = $saved.enabled }
  Check ($saved.font_size -eq 17) 'pending edit was flushed on tray exit'

  $report.status = 'passed'
}
catch {
  $report.status = 'failed'
  $report.error = $_.Exception.Message
  throw
}
finally {
  if ($null -ne $p -and -not $p.HasExited) {
    if (-not $p.WaitForExit(260000)) { $report.cleanup_error = 'Owned app self-close timed out; no forced kill.' }
  }
  if ($null -ne $p) {
    $p.Refresh()
    if ($null -eq $report.exit_code) { $report.exit_code = $p.ExitCode }
  }
  $report.finished = Get-Date -Format o
  $report | ConvertTo-Json -Depth 15 | Set-Content -LiteralPath (Join-Path $evidence 'result.json') -Encoding utf8
}
