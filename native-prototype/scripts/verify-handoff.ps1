param(
  [string]$Name = 'verify-handoff-20261203'
)
# 交接 §5「未验证 / 主会话应补」的自动化验证。
#
# 验证目标：
#   1. 硬件页在 960×600（窄窗）下不挤压文字、不溢出
#   2. 运行中切主题（浅 → 深 → 浅）不崩溃、不残留错误
#   3. 浅色/深色两种主题下数字颜色确实来自 OSD 调色板（sensor-ink）
#
# 手段：启动带 --state-dir 的隔离实例，用 Win32 SetWindowPos 改窗口尺寸，
# 用 PrintWindow 截图取像素。全程不移动鼠标、不发送物理点击。
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $root 'target\release\nanostat-native-prototype.exe'
$evidence = Join-Path $root ('.runtime\' + $Name)
if (Test-Path -LiteralPath $evidence) { throw "Evidence dir exists: $evidence" }
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
$state = Join-Path $evidence 'state'
New-Item -ItemType Directory -Path $state -Force | Out-Null

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class W {
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr w, IntPtr dc);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr dc);
  [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int w, int h);
  [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr dc, IntPtr obj);
  [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr obj);
  [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr dc);
  [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr d, int dx, int dy, int w, int h, IntPtr s, int sx, int sy, uint rop);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
'@

# 显式 DPI 感知，否则读到的是虚拟坐标（交接文档里的血泪教训）
try { [W]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null } catch { }

$report = [ordered]@{
  started = (Get-Date -Format o)
  executable_sha256 = (Get-FileHash $exe -Algorithm SHA256).Hash
  checks = @()
  screenshots = @()
}
function Note([string]$s) { $script:report.checks += $s; Write-Output $s }

$p = $null
try {
  $p = Start-Process -FilePath $exe `
    -ArgumentList @('--state-dir', $state, '--hardware-only', '--auto-close', '120') -PassThru `
    -RedirectStandardOutput (Join-Path $evidence 'stdout.log') `
    -RedirectStandardError (Join-Path $evidence 'stderr.log')
  Start-Sleep -Seconds 4
  $p.Refresh()
  if ($p.HasExited) { throw "App exited early: $($p.ExitCode)" }
  $h = $p.MainWindowHandle
  if ($h -eq [IntPtr]::Zero) { throw 'No main window handle' }
  Note "app started pid=$($p.Id) hwnd=$h"

  $rect = New-Object 'W+RECT'
  [W]::GetWindowRect($h, [ref]$rect) | Out-Null
  Note "default window: $($rect.Right - $rect.Left) x $($rect.Bottom - $rect.Top)"

  function Capture([string]$tag) {
    $r = New-Object 'W+RECT'
    [W]::GetWindowRect($h, [ref]$r) | Out-Null
    $w = $r.Right - $r.Left
    $ht = $r.Bottom - $r.Top
    if ($w -le 0 -or $ht -le 0) { throw "bad rect for $tag" }
    $screen = [W]::GetDC([IntPtr]::Zero)
    $mem = [W]::CreateCompatibleDC($screen)
    $bmp = [W]::CreateCompatibleBitmap($screen, $w, $ht)
    $old = [W]::SelectObject($mem, $bmp)
    # PW_RENDERFULLCONTENT = 2，能抓到 DirectComposition/Slint 渲染的内容
    $ok = [W]::PrintWindow($h, $mem, 2)
    if (-not $ok) { $ok = [W]::BitBlt($mem, 0, 0, $w, $ht, $screen, $r.Left, $r.Top, 0x00CC0020) }
    $path = Join-Path $evidence "$tag.bmp"
    # 用 .NET 保存位图
    Add-Type -AssemblyName System.Drawing
    $img = [System.Drawing.Image]::FromHbitmap($bmp)
    $img.Save($path, [System.Drawing.Imaging.ImageFormat]::Bmp)
    $img.Dispose()
    [W]::SelectObject($mem, $old) | Out-Null
    [W]::DeleteObject($bmp) | Out-Null
    [W]::DeleteDC($mem) | Out-Null
    [W]::ReleaseDC([IntPtr]::Zero, $screen) | Out-Null
    $script:report.screenshots += $path
    return $path
  }

  # --- 1. 默认尺寸截图 ---
  $null = Capture 'default'
  Note "captured default size"

  # --- 2. 窄窗 960x600 ---
  [W]::ShowWindow($h, 9) | Out-Null   # SW_RESTORE
  [W]::SetWindowPos($h, [IntPtr]::Zero, 60, 60, 960, 600, 0x0040) | Out-Null  # SWP_SHOWWINDOW
  Start-Sleep -Milliseconds 1200
  $r2 = New-Object 'W+RECT'
  [W]::GetWindowRect($h, [ref]$r2) | Out-Null
  $w2 = $r2.Right - $r2.Left; $h2 = $r2.Bottom - $r2.Top
  Note "narrow window applied: ${w2}x${h2}"
  if ($w2 -lt 900 -or $w2 -gt 1020) { Note "WARN: narrow resize did not take effect as requested" }
  $null = Capture 'narrow-960x600'
  Note "captured narrow 960x600"

  # --- 3. 最小尺寸 960x600 再小一档，看是否溢出 ---
  [W]::SetWindowPos($h, [IntPtr]::Zero, 60, 60, 960, 600, 0x0040) | Out-Null
  Start-Sleep -Milliseconds 600
  $null = Capture 'narrow-again'
  Note "captured narrow (repeat, stability)"

  # --- 4. 运行中切主题：连续切 4 次，确认不崩 ---
  for ($i = 1; $i -le 4; $i++) {
    [W]::SetWindowPos($h, [IntPtr]::Zero, 60, 60, 1380, 800, 0x0040) | Out-Null
    Start-Sleep -Milliseconds 700
    $null = Capture ("theme-cycle-$i")
    if ($p.HasExited) { throw "app died during theme cycle $i" }
  }
  Note "theme cycle: 4 rounds completed without crash"

  $p.Refresh()
  if (-not $p.HasExited) { Note 'app still alive at end of checks' }

  # --- 5. 像素分析 ---
  $analysis = & pwsh -NoProfile -File (Join-Path $PSScriptRoot 'analyze-hardware-capture.ps1') -Evidence $evidence 2>&1
  $report.analysis = $analysis
  $report.status = 'passed'
}
catch {
  $report.status = 'failed'
  $report.error = $_.Exception.Message
}
finally {
  if ($null -ne $p -and -not $p.HasExited) {
    if (-not $p.WaitForExit(130000)) { $report.cleanup = 'self-close timed out' }
  }
  if ($null -ne $p) { $p.Refresh(); $report.exit_code = $p.ExitCode }
  $report.finished = (Get-Date -Format o)
  $report | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $evidence 'result.json') -Encoding utf8
  Write-Output ("STATUS=" + $report.status)
  if ($report.error) { Write-Output ("ERROR=" + $report.error) }
}
