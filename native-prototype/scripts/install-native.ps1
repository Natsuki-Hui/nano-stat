param(
  [string]$Destination = (Join-Path $env:LOCALAPPDATA 'NanoStatNative'),
  [string]$ShortcutName = 'NanoStat（原生版）',
  [switch]$NoShortcuts
)
# Legacy flow removed as dead code; this entry remains only as an unconditional refusal guard.
throw 'Legacy installer disabled: it bypasses candidate evidence, backup and version-directory rollback. Follow docs/MIGRATION.md; installation requires separate explicit authorization.'