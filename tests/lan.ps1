# Isolate the firewall and network inventory in memory.
$ErrorActionPreference='Stop'
$global:harborRules=@{}
$env:HARBOR_PROGRAM='C:\Example\Harbor.exe'
function Get-NetIPConfiguration {
 [pscustomobject]@{InterfaceIndex=10;IPv4DefaultGateway=@{NextHop='192.168.7.1'};NetAdapter=@{Status='Up';HardwareInterface=$true};IPv4Address=@{IPAddress='192.168.7.8';PrefixLength=24};NetProfile=@{NetworkCategory='Public'}}
}
function Get-NetAdapter($InterfaceIndex){[pscustomobject]@{Name='Ethernet'}}
function Get-NetFirewallRule($Name,$ErrorAction){$global:harborRules[$Name]}
function Remove-NetFirewallRule {process{$global:harborRules.Remove($_.Name)}}
function New-NetFirewallRule($Name,$DisplayName,$Group,$Direction,$Action,$LocalAddress,$RemoteAddress,$LocalPort,$Protocol,$Profile,$Program,$InterfaceAlias,$EdgeTraversalPolicy){
 if($LocalAddress -ne '192.168.7.8' -or $RemoteAddress -ne '192.168.7.0/24' -or $LocalPort -ne 53 -or $Profile -ne 'Public' -or $Program -ne $env:HARBOR_PROGRAM -or $InterfaceAlias -ne 'Ethernet' -or $Direction -ne 'Inbound' -or $Action -ne 'Allow' -or $EdgeTraversalPolicy -ne 'Block'){throw 'Unexpected scope'}
 $global:harborRules[$Name]=[pscustomobject]@{Name=$Name;Group=$Group;Protocol=$Protocol}
}
$action='openLan'
$id='192.168.7.8|24|Public|192.168.7.1|10;192.168.7.0/24'
& "$PSScriptRoot\..\src\network.ps1"
if($global:harborRules.Count -ne 2 -or ('TCP','UDP' | Where-Object {$_ -notin $global:harborRules.Values.Protocol})){throw 'Rules missing'}
$action='closeLan'
& "$PSScriptRoot\..\src\network.ps1"
if($global:harborRules.Count){throw 'Cleanup failed'}
'Passed scoped LAN firewall simulation.'
