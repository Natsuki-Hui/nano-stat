param([string]$Evidence)
# 分析 verify-handoff.ps1 产出的截图：
#   - 每种截图的实际尺寸
#   - 是否出现纯黑/纯白（渲染失败的特征）
#   - 数字区域的主色分布，判断是否用上了 OSD 调色板（苔绿/暗金/珊瑚红/蓝）
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$palette = @{
  'light-green'  = @(52, 115, 75)     # #34734B 苔绿
  'light-gold'   = @(148, 96, 22)     # #946016 暗金
  'light-red'    = @(218, 78, 78)     # #DA4E4E OSD 红
  'light-blue'   = @(68, 165, 252)    # #44A5FC OSD 蓝
  'dark-green'   = @(150, 200, 165)   # #96C8A5
  'dark-gold'    = @(226, 188, 121)   # #E2BC79
  'dark-red'     = @(239, 161, 153)   # #EFA199
  'dark-blue'    = @(155, 197, 238)   # #9BC5EE
}

function Analyze([string]$path) {
  $img = [System.Drawing.Bitmap]::FromFile($path)
  try {
    $w = $img.Width; $h = $img.Height
    $counts = @{}
    $nonBg = 0
    $total = 0
    # 采样步长：每 3 像素取 1，够用且快
    for ($y = 0; $y -lt $h; $y += 3) {
      for ($x = 0; $x -lt $w; $x += 3) {
        $c = $img.GetPixel($x, $y)
        $total++
        $key = "$($c.R),$($c.G),$($c.B)"
        if ($counts.ContainsKey($key)) { $counts[$key]++ } else { $counts[$key] = 1 }
      }
    }
    # 找调色板命中
    $hits = @{}
    foreach ($name in $palette.Keys) {
      $p = $palette[$name]
      $n = 0
      foreach ($k in $counts.Keys) {
        $parts = $k.Split(',')
        if ([math]::Abs([int]$parts[0] - $p[0]) -le 3 -and
            [math]::Abs([int]$parts[1] - $p[1]) -le 3 -and
            [math]::Abs([int]$parts[2] - $p[2]) -le 3) {
          $n += $counts[$k]
        }
      }
      if ($n -gt 0) { $hits[$name] = $n }
    }
    $top = $counts.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 5 |
      ForEach-Object { "$($_.Key) x$($_.Value)" }
    return [ordered]@{
      file        = [System.IO.Path]::GetFileName($path)
      size        = "${w}x${h}"
      sampled     = $total
      distinct    = $counts.Count
      paletteHits = $hits
      topColors   = $top
    }
  }
  finally { $img.Dispose() }
}

$out = @()
Get-ChildItem $Evidence -Filter '*.bmp' | Sort-Object Name | ForEach-Object {
  $r = Analyze $_.FullName
  $out += $r
  Write-Output ("--- " + $r.file + " " + $r.size + "  distinct=" + $r.distinct)
  if ($r.paletteHits.Count -gt 0) {
    $r.paletteHits.GetEnumerator() | ForEach-Object { Write-Output ("    hit " + $_.Key + " x" + $_.Value) }
  } else {
    Write-Output "    (no OSD palette hit — 可能是深色主题或该截图未包含数字区域)"
  }
}
$out | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $Evidence 'pixel-analysis.json') -Encoding utf8
