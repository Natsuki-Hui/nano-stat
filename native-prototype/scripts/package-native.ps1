#requires -Version 7.0
<#
Read-only by default. Candidate and Report are explicit repository-relative JSON paths.
Bun is a development-time evidence verifier only; it is never added to the payload.
-CreateArchive writes only manifest-listed, already assembled files, never builds or runs them.
A failed/interrupted write retains its .partial.zip; no cleanup or overwrite is attempted.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
  [string]$Candidate,
  [string]$Report,
  [string]$Name,
  [switch]$CreateArchive
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

function Assert-RelativePath([string]$Relative) {
  if ([string]::IsNullOrWhiteSpace($Relative) -or $Relative -match '[\\\x00-\x1f<>:"|?*]' -or
      [IO.Path]::IsPathRooted($Relative)) { throw "Unsafe repository-relative path: $Relative" }
  foreach ($part in $Relative.Split('/')) {
    if ($part -in @('', '.', '..') -or $part -match '[. ]$' -or
        $part -match '^(?i:con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\.|$)') {
      throw "Unsafe repository-relative path: $Relative"
    }
  }
}

function Assert-NoRedirect([string]$Absolute) {
  # Check every existing ancestor, not just the leaf (junctions are reparse points too).
  $cursor = [IO.Path]::GetFullPath($Absolute)
  while ($cursor) {
    if (Test-Path -LiteralPath $cursor) {
      $item = Get-Item -LiteralPath $cursor -Force
      if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "Redirected path is not allowed: $cursor"
      }
    }
    $cursor = [IO.Path]::GetDirectoryName($cursor)
  }
}

function Get-RepositoryPath([string]$Root, [string]$Relative) {
  Assert-RelativePath $Relative
  # GetFullPath 会把 8.3 短路径（例如 RUNNER~1）展开为长路径；Root 同样规范化后再比较，避免 runner 临时目录误判逃逸。
  $rootFull = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Root))
  $absolute = [IO.Path]::GetFullPath([IO.Path]::Combine($rootFull, $Relative))
  if (-not $absolute.StartsWith($rootFull + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Path escapes repository: $Relative"
  }
  Assert-NoRedirect $absolute
  return $absolute
}

function Get-StreamIdentity([IO.Stream]$Stream) {
  $hasher = [Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
  try {
    $buffer = [byte[]]::new(131072)
    [long]$bytes = 0
    while (($count = $Stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
      $hasher.AppendData($buffer, 0, $count)
      $bytes += $count
    }
    $sha256 = [BitConverter]::ToString($hasher.GetHashAndReset()).Replace('-', '').ToLowerInvariant()
    return @{ sha256 = $sha256; bytes = $bytes }
  } finally { $hasher.Dispose() }
}

function Assert-StreamIdentity([IO.Stream]$Stream, $Identity) {
  $Stream.Position = 0
  $actual = Get-StreamIdentity $Stream
  if ($actual.bytes -ne $Identity.bytes -or $actual.sha256 -cne $Identity.sha256.ToLowerInvariant()) {
    throw "File changed or does not match manifest: $($Identity.path)"
  }
  $Stream.Position = 0
}

function Open-LockedFile([string]$Root, [string]$Relative) {
  $absolute = Get-RepositoryPath $Root $Relative
  if (-not (Test-Path -LiteralPath $absolute -PathType Leaf)) { throw "Missing regular file: $Relative" }
  # Readers may coexist, but writes/deletion are denied while evidence/ZIP is checked on Windows.
  $stream = [IO.File]::Open($absolute, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
  return @{ Absolute = $absolute; Relative = $Relative; Stream = $stream }
}

function Read-LockedJson($Locked) {
  if ($Locked.Stream.Length -gt 8MB) { throw 'Evidence JSON too large' }
  $Locked.Stream.Position = 0
  $reader = [IO.StreamReader]::new($Locked.Stream, [Text.Encoding]::UTF8, $true, 1024, $true)
  try { return ($reader.ReadToEnd() | ConvertFrom-Json -AsHashtable) }
  finally { $reader.Dispose(); $Locked.Stream.Position = 0 }
}

function Invoke-EvidenceGate([string]$Bun, [string]$Gate, [string]$Root, [string]$CandidatePath, [string]$ReportPath, [string]$FrozenHash) {
  # Always invoke the real verifier. No bypass, mock mode, or historical default evidence.
  $lines = @(& $Bun $Gate $Root $CandidatePath $ReportPath)
  if ($LASTEXITCODE -ne 0) { throw "Evidence gate refused packaging (exit $LASTEXITCODE)." }
  $result = ($lines -join "`n") | ConvertFrom-Json -AsHashtable
  if ($result.status -cne 'passed' -or $result.candidateSha256 -cne $FrozenHash -or
      [string]::IsNullOrWhiteSpace($result.runId)) { throw 'Evidence gate returned an unexpected binding.' }
  return $result
}

function Assert-LockedFiles([string]$Root, $Files) {
  foreach ($file in $Files) {
    $current = Get-RepositoryPath $Root $file.Relative
    if ($current -cne $file.Absolute -or -not (Test-Path -LiteralPath $current -PathType Leaf)) {
      throw "Locked file path changed: $($file.Relative)"
    }
    Assert-StreamIdentity $file.Stream $file.Identity
  }
}

function Get-EntryName([string]$Assembled, [string]$Relative) {
  Assert-RelativePath $Relative
  if (-not $Relative.StartsWith($Assembled + '/', [StringComparison]::Ordinal)) {
    throw "Payload outside assembled directory: $Relative"
  }
  $entry = $Relative.Substring($Assembled.Length + 1)
  Assert-RelativePath $entry
  return $entry
}

function Write-PayloadArchive([IO.Stream]$ArchiveStream, $PayloadFiles, [string]$Assembled) {
  Add-Type -AssemblyName System.IO.Compression
  $zip = [IO.Compression.ZipArchive]::new($ArchiveStream, [IO.Compression.ZipArchiveMode]::Create, $true)
  try {
    foreach ($file in $PayloadFiles) {
      Assert-StreamIdentity $file.Stream $file.Identity
      $name = Get-EntryName $Assembled $file.Relative
      $entry = $zip.CreateEntry($name, [IO.Compression.CompressionLevel]::Optimal)
      $output = $entry.Open()
      try { $file.Stream.CopyTo($output) } finally { $output.Dispose() }
      Assert-StreamIdentity $file.Stream $file.Identity
    }
  } finally { $zip.Dispose() }
}

function Assert-PayloadArchive([IO.Stream]$ArchiveStream, $PayloadFiles, [string]$Assembled) {
  Add-Type -AssemblyName System.IO.Compression
  $expected = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
  foreach ($file in $PayloadFiles) { $expected.Add((Get-EntryName $Assembled $file.Relative), $file.Identity) }
  $ArchiveStream.Position = 0
  $zip = [IO.Compression.ZipArchive]::new($ArchiveStream, [IO.Compression.ZipArchiveMode]::Read, $true)
  try {
    if ($zip.Entries.Count -ne $expected.Count) { throw 'ZIP file set differs from manifest.' }
    foreach ($entry in $zip.Entries) {
      if (-not $expected.ContainsKey($entry.FullName)) { throw "Unexpected or duplicate ZIP entry: $($entry.FullName)" }
      $identity = $expected[$entry.FullName]
      $entryStream = $entry.Open()
      try { $actual = Get-StreamIdentity $entryStream } finally { $entryStream.Dispose() }
      if ($entry.Length -ne $identity.bytes -or $actual.bytes -ne $identity.bytes -or
          $actual.sha256 -cne $identity.sha256.ToLowerInvariant()) { throw "ZIP content changed: $($entry.FullName)" }
      [void]$expected.Remove($entry.FullName)
    }
    if ($expected.Count -ne 0) { throw 'ZIP is missing manifest entries.' }
  } finally { $zip.Dispose() }
}

$lockedFiles = [Collections.Generic.List[object]]::new()
$archiveStream = $null
$partial = $null
$partialCreated = $false
try {
  # Manual mandatory checks fail immediately, rather than prompting in an unattended shell.
  if (-not $PSBoundParameters.ContainsKey('Candidate') -or -not $PSBoundParameters.ContainsKey('Report') -or
      [string]::IsNullOrWhiteSpace($Candidate) -or [string]::IsNullOrWhiteSpace($Report)) {
    throw 'Explicit -Candidate and -Report repository-relative paths are required.'
  }
  Assert-RelativePath $Candidate
  Assert-RelativePath $Report
  if ($PSBoundParameters.ContainsKey('Name') -and ($Name -notmatch '^[A-Za-z0-9][A-Za-z0-9_-]{0,95}$' -or
      $Name -match '^(?i:con|prn|aux|nul|com[1-9]|lpt[1-9])$')) { throw 'Unsafe archive Name; use 1-96 ASCII letters, digits, underscores or hyphens, not device names.' }
  $root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
  Assert-NoRedirect $root
  $gate = Get-RepositoryPath $root 'tools/evidence.ts'
  $bun = (Get-Command bun -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
  foreach ($relative in @($Candidate, $Report)) {
    $file = Open-LockedFile $root $relative
    $lockedFiles.Add($file)
    if ($file.Stream.Length -gt 8MB) { throw 'Evidence JSON too large' }
    $identity = Get-StreamIdentity $file.Stream
    $identity.path = $relative
    $file.Identity = $identity
    $file.Stream.Position = 0
  }
  $candidateHash = $lockedFiles[0].Identity.sha256
  $reportHash = $lockedFiles[1].Identity.sha256
  $binding = Invoke-EvidenceGate $bun $gate $root $Candidate $Report $candidateHash
  $manifest = Read-LockedJson $lockedFiles[0]
  $reportData = Read-LockedJson $lockedFiles[1]
  $apps = @($manifest.payload | Where-Object { $_.role -ceq 'app' })
  if ($apps.Count -ne 1) { throw 'Payload must have exactly one app.' }
  $appPath = [string]$apps[0].path
  $assembled = $appPath.Substring(0, $appPath.LastIndexOf('/'))
  $assembledPath = Get-RepositoryPath $root $assembled
  # Fixed collector layout, also checked by evidence.ts.
  foreach ($pair in @(@('bridge', 'lhm-bridge.exe'), @('presentmon', 'tools/PresentMon-2.6.0-x64.exe'))) {
    $items = @($manifest.payload | Where-Object { $_.role -ceq $pair[0] })
    if ($items.Count -ne 1 -or $items[0].path -cne "$assembled/$($pair[1])") { throw "Wrong runtime layout: $($pair[0])" }
  }
  $identities = @($manifest.source.inputs) + @($manifest.payload)
  foreach ($case in $reportData.cases) { $identities += @($case.artifacts) }
  $byPath = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::OrdinalIgnoreCase)
  foreach ($identity in $identities) {
    if ($byPath.ContainsKey($identity.path)) { continue } # Conflicting identities are refused by evidence.ts.
    $file = Open-LockedFile $root $identity.path
    $lockedFiles.Add($file)
    $file.Identity = $identity
    Assert-StreamIdentity $file.Stream $identity
    $byPath.Add($identity.path, $file)
  }
  $payloadFiles = @($manifest.payload | ForEach-Object { $byPath[$_.path] })
  Assert-LockedFiles $root $lockedFiles
  $binding = Invoke-EvidenceGate $bun $gate $root $Candidate $Report $candidateHash
  Assert-LockedFiles $root $lockedFiles
  if (-not $PSBoundParameters.ContainsKey('Name')) { $Name = 'NanoStat-native-' + $candidateHash.Substring(0, 16) }
  $finalRelative = "native-prototype/dist/$Name.zip"
  $partialRelative = "native-prototype/dist/$Name.partial.zip"
  $final = Get-RepositoryPath $root $finalRelative
  $partial = Get-RepositoryPath $root $partialRelative
  $dist = [IO.Path]::GetDirectoryName($final)
  if ($dist.Equals($assembledPath, [StringComparison]::OrdinalIgnoreCase) -or
      $dist.StartsWith($assembledPath + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Archive output must be outside the assembled payload directory.'
  }
  $summary = [ordered]@{
    status = 'evidence-verified'; mode = 'dry-run'; runId = $binding.runId
    candidateSha256 = $candidateHash; reportSha256 = $reportHash
    revision = $manifest.source.revision; assembled = $assembled
    payloadFiles = $payloadFiles.Count; payloadBytes = ($manifest.payload | Measure-Object -Property bytes -Sum).Sum
    archive = $final; writesPerformed = $false
  }
  if ($CreateArchive) {
    if ((Test-Path -LiteralPath $final) -or (Test-Path -LiteralPath $partial)) { throw 'Archive or partial already exists; choose a new Name. Nothing is overwritten or cleaned.' }
    # No output directory is created until all read-only checks above succeed.
    [void][IO.Directory]::CreateDirectory($dist)
    Assert-NoRedirect $dist
    # Keep the archive handle through rename: Delete sharing permits our move, never another writer.
    $archiveStream = [IO.File]::Open($partial, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::Delete)
    $partialCreated = $true
    Write-PayloadArchive $archiveStream $payloadFiles $assembled
    $archiveStream.Flush($true)
    Assert-PayloadArchive $archiveStream $payloadFiles $assembled
    # Recheck real source/Git state, full payload closure, report and all bound files after ZIP I/O.
    Assert-LockedFiles $root $lockedFiles
    $binding = Invoke-EvidenceGate $bun $gate $root $Candidate $Report $candidateHash
    Assert-LockedFiles $root $lockedFiles
    $archiveStream.Position = 0
    $archiveIdentity = Get-StreamIdentity $archiveStream
    # Validate BOTH absolute move endpoints immediately before the non-overwriting move.
    if ((Get-RepositoryPath $root $partialRelative) -cne $partial -or
        (Get-RepositoryPath $root $finalRelative) -cne $final -or
        [IO.Path]::GetDirectoryName($partial) -cne $dist -or
        [IO.Path]::GetDirectoryName($final) -cne $dist) { throw 'Archive move endpoints changed.' }
    if (Test-Path -LiteralPath $final) { throw 'Final archive already exists; refusing overwrite.' }
    [IO.File]::Move($partial, $final, $false)
    $partial = $final # If a subsequent operation fails, report the actual retained path.
    $archiveStream.Dispose(); $archiveStream = $null
    $summary.status = 'archive-created'; $summary.mode = 'create-archive'; $summary.writesPerformed = $true
    $summary.archiveSha256 = $archiveIdentity.sha256; $summary.archiveBytes = $archiveIdentity.bytes
  }
  $summary | ConvertTo-Json -Depth 5
} catch {
  $detail = $_.Exception.Message
  if ($partialCreated) { $detail += " Incomplete/failed archive is retained (never deleted): $partial" }
  Write-Error -Message $detail -ErrorAction Continue
  exit 1
} finally {
  if ($null -ne $archiveStream) { $archiveStream.Dispose() }
  foreach ($file in $lockedFiles) { $file.Stream.Dispose() }
}
