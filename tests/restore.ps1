# Exercise the embedded script using in-memory stand-ins for Windows cmdlets.
$ErrorActionPreference='Stop'
$global:harborMock_sample=[guid]::NewGuid()
$global:harborMock_session=$null
function Get-NetAdapter([switch]$IncludeHidden){[pscustomobject]@{ifIndex=5;InterfaceGuid=$global:harborMock_sample}}
function Get-DnsClientServerAddress($InterfaceIndex,$AddressFamily){'mock'}
function Get-ItemProperty($LiteralPath){[pscustomobject]@{NameServer=$global:harborMock_current;Session=$global:harborMock_session}}
function Test-Path($Path){$true}
function Get-ItemPropertyValue($Path,$Name,$ErrorAction){$global:harborMock_session}
function New-ItemProperty($Path,$Name,$Value,$PropertyType){$global:harborMock_session=$Value}
function Remove-ItemProperty($Path,$Name){$global:harborMock_session=$null}
function Set-DnsClientServerAddress($ServerAddresses,[switch]$ResetServerAddresses){
 if($ResetServerAddresses){$global:harborMock_current=''}else{$global:harborMock_current=$ServerAddresses -join ','}
}
foreach($initial in '','192.0.2.1,192.0.2.2','192.0.2.5'){
 $global:harborMock_current=$initial
 $id=$global:harborMock_sample.ToString()
 $backup='94.140.15.15'
 $action='apply'
 & "$PSScriptRoot\..\src\network.ps1"
 if(!$global:harborMock_session -or $global:harborMock_current -ne '127.0.0.1,94.140.15.15'){throw 'apply failed'}
 if($initial -eq '192.0.2.5'){$global:harborMock_current='192.0.2.6';$initial=$global:harborMock_current}
 $action='restore'
 $backup='8.8.4.4'
 & "$PSScriptRoot\..\src\network.ps1"
 if($global:harborMock_session -or $global:harborMock_current -ne $initial){throw 'restore failed'}
}
'Passed DHCP, static and externally changed DNS tests.'
$global:harborMock_current='192.0.2.77'
$backup='94.140.15.15'
$id=$global:harborMock_sample.ToString()
$action='automatic'
& "$PSScriptRoot\..\src\network.ps1"
$action='autoState'
if((& "$PSScriptRoot\..\src\network.ps1") -ne $id){throw 'Automatic session not recognized'}
$backup='8.8.4.4'
if((& "$PSScriptRoot\..\src\network.ps1") -ne 'changed'){throw 'Provider mismatch ignored'}
$backup='94.140.15.15'
$action='restore'
& "$PSScriptRoot\..\src\network.ps1"
if($global:harborMock_current -ne '192.0.2.77' -or $global:harborMock_session){throw 'Automatic DNS recovery failed'}
'Passed automatic session recognition, provider mismatch and recovery checks.'