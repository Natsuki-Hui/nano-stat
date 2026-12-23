param([string]$Name='interaction-final',[string]$Executable=(Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'))
$ErrorActionPreference='Stop'
# Dead modal UI flow removed; this entry remains only as an unconditional refusal guard.
throw 'Historical modal UI test disabled: controls no longer match the inline monitor UI and resource-dir is missing. Use docs/NATIVE-ACCEPTANCE.md; foreground actions need explicit authorization.'