$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$key='HKLM:\SOFTWARE\HarborHotspot'
$servers=@('127.0.0.1',$backup)
function Read-Session {
    if(Test-Path -LiteralPath $key){(Get-ItemProperty -LiteralPath $key).Session}
}
function Get-AdapterForSession {
    $nic=Get-NetAdapter -IncludeHidden | Where-Object { [guid]$_.InterfaceGuid -eq [guid]$id }
    if (@($nic).Count -ne 1) {throw 'Reconnect the original internet adapter and retry.'}
    $nic
}
function Get-Static {
    $path="HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\$(([guid]$id).ToString('B'))"
    $raw=(Get-ItemProperty -LiteralPath $path).NameServer
    (@($raw -split '[,; ]+' | Where-Object {$_}) -join ',')
}
function Read-Lan {
 $cfg=@(Get-NetIPConfiguration | Where-Object {$_.IPv4DefaultGateway -and $_.NetAdapter.HardwareInterface -and $_.NetAdapter.Status -eq 'Up'})
 if($cfg.Count -ne 1){throw 'Use one active physical adapter with an IPv4 gateway.'}
 $cfg=$cfg[0]
 $addr=@($cfg.IPv4Address)
 if($addr.Count -ne 1 -or $cfg.NetProfile.NetworkCategory -notin 'Private','Public'){throw 'A home network with one IPv4 address is required.'}
 "$($addr[0].IPAddress)|$($addr[0].PrefixLength)|$($cfg.NetProfile.NetworkCategory)|$($cfg.IPv4DefaultGateway.NextHop)|$($cfg.InterfaceIndex)"
}
function Clear-HarborRules {
 foreach($proto in 'UDP','TCP'){
 $rule=Get-NetFirewallRule -Name "HarborLAN-8528aacf-$proto" -ErrorAction SilentlyContinue
 if($rule -and $rule.Group -eq 'HarborLAN-8528aacf'){$rule | Remove-NetFirewallRule}
 }
}
try {
switch($action){
 'lan' {Read-Lan}
 'closeLan' {Clear-HarborRules}
 'openLan' {
    $expected,$range=$id.Split(';')
    if((Read-Lan) -ne $expected){throw 'Network changed. Refresh and try again.'}
    $ip,$prefix,$category,$gateway,$idx=$expected.Split('|')
    $nic=Get-NetAdapter -InterfaceIndex ([int]$idx)
    if(!$nic.Name -or $nic.Name -match '[*?\[\]]'){throw 'Unsupported adapter name.'}
    Clear-HarborRules
    try {
      foreach($proto in 'UDP','TCP'){
       New-NetFirewallRule -Name "HarborLAN-8528aacf-$proto" -DisplayName "Harbor LAN DNS ($proto)" -Group 'HarborLAN-8528aacf' -Direction Inbound -Action Allow -LocalAddress $ip -RemoteAddress $range -LocalPort 53 -Protocol $proto -Profile $category -Program $env:HARBOR_PROGRAM -InterfaceAlias $nic.Name -EdgeTraversalPolicy Block | Out-Null
      }
    } catch {Clear-HarborRules;throw}
 }
 'probeWifi' {
    if(Get-NetAdapter -Physical | Where-Object {$_.NdisPhysicalMedium -in 1,9 -or $_.InterfaceType -eq 71}){'wifi'}else{'missing'}
 }
 'probe' {
    if(Read-Session){'recover';break}
    if(Get-NetAdapter -Physical | Where-Object {$_.NdisPhysicalMedium -in 1,9 -or $_.InterfaceType -eq 71}){'wifi'}else{'missing'}
 }

 'autoState' {
    $saved=Read-Session
    if(!$saved){'none';break}
    $id,$old,$fallback,$tag=$saved.Split('|')
    if($tag -ne 'auto' -or $fallback -ne $backup){'changed';break}
    if((Get-Static) -ne ($servers -join ',')){'changed';break}
    $id
 }
 {$_ -in 'apply','automatic'} {
    $nic=Get-AdapterForSession
    $dns=Get-DnsClientServerAddress -InterfaceIndex $nic.ifIndex -AddressFamily IPv4
    $old=Get-Static
    if($old){foreach($ip in $old.Split(',')){if(([ipaddress]$ip).AddressFamily -ne 'InterNetwork'){throw 'Unsupported DNS configuration.'}}}
    if(!(Test-Path $key)){New-Item $key | Out-Null}
    if(Read-Session){throw 'Restore the previous session first.'}
    $record="$id|$old|$backup"
    if($action -eq 'automatic'){$record+='|auto'}
    New-ItemProperty $key -Name Session -Value $record -PropertyType String | Out-Null
    $dns | Set-DnsClientServerAddress -ServerAddresses $servers
    if((Get-Static) -ne ($servers -join ',')){throw 'Windows did not apply Harbor DNS.'}
 }
 'restore' {
    $saved=Read-Session
    if(!$saved){break}
    $id,$old,$backup,$tag=$saved.Split('|')
    $servers=@('127.0.0.1',$backup)
    $nic=Get-AdapterForSession
    $current=Get-Static
    if($current -eq ($servers -join ',') -and $current -ne $old){
      $dns=Get-DnsClientServerAddress -InterfaceIndex $nic.ifIndex -AddressFamily IPv4
      if($old){$dns | Set-DnsClientServerAddress -ServerAddresses ($old.Split(','))}
      else{$dns | Set-DnsClientServerAddress -ResetServerAddresses}
      if((Get-Static) -ne $old){throw 'DNS restore failed. Check Windows adapter settings.'}
    }elseif($current -ne $old){'DNS changed outside Harbor. Kept the newer settings.'}
    Remove-ItemProperty $key -Name Session
 }
 'gateway' {
    $ips=@(Get-NetAdapter -IncludeHidden | Where-Object {$_.Status -eq 'Up' -and $_.InterfaceDescription -like '*Wi-Fi Direct*'} | ForEach-Object {Get-NetIPAddress -InterfaceIndex $_.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue} | Where-Object {$_.IPAddress -notlike '169.254.*'} | ForEach-Object IPAddress)
    if($ips.Count -ne 1){throw 'Could not identify a unique Wi-Fi Direct gateway.'}

    $ips[0]
 }
}
}catch{Write-Output $_.Exception.Message;exit 1}