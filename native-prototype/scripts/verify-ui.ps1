param([string]$Executable=(Join-Path $PSScriptRoot '..\target\release\nanostat-native-prototype.exe'),[string]$Name='interaction-final')
# The original dashboard control names were superseded by the faithful UI port.
& (Join-Path $PSScriptRoot 'verify-parity-ui.ps1') -Executable $Executable -Name $Name
