# Embedded in Harbor. Windows PowerShell 5.1 runs discovery and installer UI off the app thread.
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
Add-Type -AssemblyName System.Net.Http
$root=Join-Path $env:LOCALAPPDATA 'HarborCast'
$pref=Join-Path $root 'roku-install.json'
$archive=Join-Path $root "Roku\Harbor-TV-$env:HARBOR_CHANNEL.zip"
$targetVersion=[version]$env:HARBOR_CHANNEL

function Test-HomeIPv4([string]$address) {
    if ($address -notmatch '^\d{1,3}(\.\d{1,3}){3}$') {return $false}
    $ipValue=$null
    if (![Net.IPAddress]::TryParse($address,[ref]$ipValue) -or $ipValue.ToString() -ne $address) {return $false}
    return $address -match '^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)'
}
function Read-RokuAnnouncement([string]$data,[string]$sender) {
    if (!(Test-HomeIPv4 $sender) -or $data -notmatch '^HTTP/1\.[01] 200\b') {return}
    $headers=@{}
    foreach($line in ($data -split "\r?\n")) {
        if ($line -match '^([a-z-]+):\s*(.*)$') {$headers[$Matches[1]]=$Matches[2].Trim()}
    }
    if ($headers.ST -ne 'roku:ecp' -or $headers.USN -notmatch '^uuid:roku:ecp:([a-z0-9-]{5,40})$') {return}
    $serial=$Matches[1]
    if (!$headers.Location -or $headers.Location.TrimEnd('/') -ne "http://$($sender):8060") {return}
    [pscustomobject]@{Address=$sender;Serial=$serial}
}
function Find-HarborRoku {
    $client=[Net.Sockets.UdpClient]::new([Net.Sockets.AddressFamily]::InterNetwork)
    try {
        $client.Client.Bind([Net.IPEndPoint]::new([Net.IPAddress]::Parse($env:HARBOR_LAN),0))
        $client.Client.ReceiveTimeout=250
        $client.Ttl=1
        $packet=[Text.Encoding]::ASCII.GetBytes((@("M-SEARCH * HTTP/1.1","HOST: 239.255.255.250:1900",'MAN: "ssdp:discover"',"MX: 2","ST: roku:ecp","","") -join "`r`n"))
        $timer=[Diagnostics.Stopwatch]::StartNew()
        $sent=0
        $seen=@{}
        while($timer.ElapsedMilliseconds -lt 3200 -and $seen.Count -lt 24){
            if($sent -lt 2 -and $timer.ElapsedMilliseconds -ge $sent*850){
                [void]$client.Send($packet,$packet.Length,'239.255.255.250',1900)
                $sent++
            }
            $remote=[Net.IPEndPoint]::new([Net.IPAddress]::Any,0)
            try {$reply=$client.Receive([ref]$remote)}catch [Net.Sockets.SocketException]{continue}
            if ($reply.Length -gt 8192){continue}
            $item=Read-RokuAnnouncement ([Text.Encoding]::ASCII.GetString($reply)) $remote.Address.ToString()
            if ($item -and !$seen.ContainsKey($item.Serial)) {$seen[$item.Serial]=$true; $item}
        }
    } finally {$client.Dispose()}
}
function New-RokuClient([string]$address,[Security.SecureString]$password=$null) {
    if (!(Test-HomeIPv4 $address)) {throw 'Use a private IPv4 address.'}
    $handler=[Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect=$false
    $handler.UseProxy=$false
    $handler.UseCookies=$false
    if ($null -ne $password) {
        $cache=[Net.CredentialCache]::new()
        $cache.Add([uri]"http://$address/",'Digest',[Net.NetworkCredential]::new('rokudev',$password))
        $handler.Credentials=$cache
    }
    $client=[Net.Http.HttpClient]::new($handler)
    $client.Timeout=[TimeSpan]::FromSeconds($(if($null -eq $password){3}else{50}))
    $client.MaxResponseContentBufferSize=1048576
    return $client
}
function Get-RokuXml([string]$address,[string]$resource) {
    $client=New-RokuClient $address
    try {
        $text=$client.GetStringAsync("http://$($address):8060/query/$resource").GetAwaiter().GetResult()
        if($text -match '<!DOCTYPE'){throw 'Unsupported response'}
        $xml=[Xml.XmlDocument]::new()
        $xml.XmlResolver=$null
        $xml.LoadXml($text)
        return $xml
    } finally {$client.Dispose()}
}
function Get-RokuInfo([string]$address,[string]$serial) {
    $doc=Get-RokuXml $address 'device-info'
    $device=$doc.SelectSingleNode('/device-info')
    $sid=[string]$device.'serial-number'
    if ($sid -notmatch '^[a-z0-9-]{5,40}$' -or ($serial -and $sid -ne $serial)) {throw 'Roku identity changed. Find the device again.'}
    $name=[string]$device.'user-device-name'
    if(!$name){$name=[string]$device.'friendly-device-name'}
    if(!$name){$name=[string]$device.'model-name'}
    $name=($name -replace '[^\p{L}\p{N} ._-]','').Trim()
    if($name.Length -gt 44){$name=$name.Substring(0,44)}
    [pscustomobject]@{Name=$name;Address=$address;Serial=$sid;Developer=([string]$device.'developer-enabled' -eq 'true')}
}
function Get-RokuSlot([string]$address) {
    $doc=Get-RokuXml $address 'apps'
    if (!$doc.SelectSingleNode('/apps')) {throw 'Unable to verify the developer slot.'}
    $app=$doc.SelectSingleNode('/apps/app[@id="dev"]')
    if(!$app){return [pscustomobject]@{Name='';Version=''}}
    [pscustomobject]@{Name=$app.InnerText.Trim();Version=$app.GetAttribute('version')}
}
function Test-Upgrade($slot,$version) {
    if($slot.Name -cne 'Harbor Cast' -or $slot.Version -notmatch '^\d{1,5}\.\d{1,5}(\.\d{1,5}){0,2}$'){return $false}
    $v=($slot.Version.Split('.')+@('0','0'))[0..2] -join '.'
    return [version]$v -lt $version
}
function Test-InstallFailure([string]$html) {
    return $html -match 'Install Failure|Compilation Failed|"type"\s*:\s*"error"|<font[^>]+color\s*=\s*["'']?red'
}
function Confirm-HarborInstall($device,[bool]$single=$false) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $limit=if($single){1}else{16}
    for($i=0;$i -lt $limit -and $timer.Elapsed.TotalSeconds -lt 12;$i++){
        if($i){Start-Sleep -Milliseconds 750}
        $reason='Cannot read the Roku app list. Check the network and mobile app control settings.'
        try {
            $slot=Get-RokuSlot $device.Address
            if(!$slot.Name){$reason='Harbor Cast is missing. Check Developer Mode and retry.';continue}
            if($slot.Name -cne 'Harbor Cast'){$reason='Another developer app is listed. Confirm the Roku serial before retrying.';continue}
            $reason="Roku did not report Harbor Cast $targetVersion. Check the ZIP and retry."
            if($slot.Version -notmatch '^\d{1,5}\.\d{1,5}(\.\d{1,5})?(\.0)?$'){continue}
            $v=($slot.Version.Split('.')+@('0'))[0..2] -join '.'
            if(!$single -and [version]$v -ne $targetVersion){$reason="Harbor Cast $v is installed. This PC includes $targetVersion.";continue}
            $reason='Cannot confirm the Roku serial. Find the device again.'
            $confirmed=Get-RokuInfo $device.Address $device.Serial
            if(!$confirmed.Developer){throw 'Developer Mode is off.'}
            if($single){return $v}
            return 'verified'
        }catch{
            if($_.Exception.Message -match '^(Roku identity changed|Developer Mode is off)'){throw}
        }
    }
    throw "Installation not confirmed on $($device.Address). $reason"
}
function Open-HarborOnRoku($device) {
    $version=Confirm-HarborInstall $device $true
    $client=New-RokuClient $device.Address
    try {
        $response=$client.PostAsync("http://$($device.Address):8060/launch/dev",[Net.Http.ByteArrayContent]::new([byte[]]@())).GetAwaiter().GetResult()
        if(!$response.IsSuccessStatusCode){throw 'Harbor is installed, but Roku refused to launch it. Check mobile app control settings.'}
    }finally{$client.Dispose()}
    for($i=0;$i -lt 8;$i++){
        Start-Sleep -Milliseconds 650
        try{$doc=Get-RokuXml $device.Address 'active-app'}catch{break}
        $app=$doc.SelectSingleNode('/active-app/app[@id="dev"]')
        if($app -and $app.InnerText.Trim() -ceq 'Harbor Cast'){return $version}
    }
    throw 'Harbor is installed, but Roku did not confirm it opened. Check the TV for a launch error.'
}
function Send-HarborPackage($device,[Security.SecureString]$password,[bool]$automatic) {
    $check=Get-RokuInfo $device.Address $device.Serial
    if(!$check.Developer){throw 'Developer Mode is off.'}
    $slot=Get-RokuSlot $device.Address
    if($automatic){
        if(!(Test-Upgrade $slot $targetVersion)){return 'skipped'}
        $active=Get-RokuXml $device.Address 'active-app'
        if(!$active.SelectSingleNode('/active-app/app') -or $active.SelectSingleNode('/active-app/app[@id="dev"]')){return 'busy'}
        if(!(Test-Path -LiteralPath $pref)){return 'skipped'}
    }
    $data=[IO.File]::ReadAllBytes($archive)
    $sha=[Security.Cryptography.SHA256]::Create()
    try{$digest=[BitConverter]::ToString($sha.ComputeHash($data)).Replace('-','')}finally{$sha.Dispose()}
    if($digest -ne $env:HARBOR_ARCHIVE_SHA){throw 'Channel changed. Restart TV setup in Harbor.'}
    $client=New-RokuClient $check.Address $password
    $boundary='Harbor'+[guid]::NewGuid().ToString('N')
    $form=[Net.Http.MultipartFormDataContent]::new($boundary)
    $form.Headers.ContentType.Parameters[0].Value=$boundary
    try {
        $action=if($slot.Name){'Replace'}else{'Install'}
        $form.Add([Net.Http.StringContent]::new($action),'"mysubmit"')
        $part=[Net.Http.ByteArrayContent]::new($data)
        $part.Headers.ContentType=[Net.Http.Headers.MediaTypeHeaderValue]::new('application/zip')
        $part.Headers.ContentDisposition=[Net.Http.Headers.ContentDispositionHeaderValue]::Parse('form-data; name="archive"; filename="Harbor-TV.zip"')
        $form.Add($part)
        if($automatic){$form.Add([Net.Http.StringContent]::new('0'),'"dev_autolaunch"')}
        $response=$client.PostAsync("http://$($check.Address)/plugin_install",$form).GetAwaiter().GetResult()
        if([int]$response.StatusCode -eq 401){throw 'Developer authentication failed. Check the Roku developer password.'}
        if(!$response.IsSuccessStatusCode){throw 'The Roku developer installer refused the upload.'}
        $html=$response.Content.ReadAsStringAsync().GetAwaiter().GetResult()
        if($html -match 'compilation failed|compile error|syntax error'){throw 'The Roku developer installer could not compile Harbor Cast. Check the developer installer page for details.'}
        if(Test-InstallFailure $html){throw 'The Roku developer installer reported an error. Open the Roku IP in a browser to check the ZIP manually.'}
    } finally {$form.Dispose();$client.Dispose()}
    Confirm-HarborInstall $check
}
function Save-RokuChoice($device,[Security.SecureString]$password) {
    $saved=[ordered]@{Serial=$device.Serial;Address=$device.Address;Secret=(ConvertFrom-SecureString $password)}
    $tmp=Join-Path $root ([guid]::NewGuid().ToString()+'.tmp')
    [IO.File]::WriteAllText($tmp,($saved|ConvertTo-Json -Compress))
    if([IO.File]::Exists($pref)){[IO.File]::Replace($tmp,$pref,[System.Management.Automation.Language.NullString]::Value)}else{[IO.File]::Move($tmp,$pref)}
}
function Invoke-RokuAutoUpdate {
    if(!(Test-Path -LiteralPath $pref)){return 'disabled'}
    $saved=Get-Content -LiteralPath $pref -Raw|ConvertFrom-Json
    if($saved.Serial -notmatch '^[a-z0-9-]{5,40}$'){return 'invalid'}
    $device=$null
    try{$device=Get-RokuInfo $saved.Address $saved.Serial}catch{}
    if(!$device){
        foreach($item in Find-HarborRoku){
            if($item.Serial -eq $saved.Serial){$device=Get-RokuInfo $item.Address $saved.Serial;break}
        }
    }
    if(!$device -or !$device.Developer){return 'unavailable'}
    $current=Get-RokuSlot $device.Address
    if(!(Test-Upgrade $current $targetVersion)){return 'skipped'}
    $pass=ConvertTo-SecureString $saved.Secret
    try {
        $result=Send-HarborPackage $device $pass $true
        if($result -eq 'verified' -and $device.Address -ne $saved.Address -and (Test-Path -LiteralPath $pref)){Save-RokuChoice $device $pass}
        return $result
    } finally {$pass.Dispose()}
}


function Show-RokuInstaller {
    Add-Type -AssemblyName System.Windows.Forms
    Add-Type -AssemblyName System.Drawing
    [Windows.Forms.Application]::EnableVisualStyles()
    $form=[Windows.Forms.Form]::new()
    $form.Text="Harbor $env:HARBOR_WINDOWS on Windows  |  Roku TV"
    $form.StartPosition='CenterScreen'
    $form.AutoScaleMode='Dpi'
    $form.Font=[Drawing.Font]::new('Segoe UI',10)
    $form.FormBorderStyle='FixedDialog'
    $form.MaximizeBox=$false
    $form.ClientSize=[Drawing.Size]::new(604,550)
    $form.BackColor=[Drawing.ColorTranslator]::FromHtml('#0C1A26')
    $form.ForeColor=[Drawing.Color]::White
    function Add-HarborControl($type,$x,$y,$width,$height,$text){
        $ctrl=New-Object "System.Windows.Forms.$type"
        $ctrl.SetBounds($x,$y,$width,$height)
        $ctrl.Text=$text
        if($type -eq 'Button'){
            $ctrl.FlatStyle='Flat'
            $ctrl.BackColor=[Drawing.ColorTranslator]::FromHtml('#274354')
            $ctrl.FlatAppearance.BorderSize=0
        }
        if($type -eq 'Label'){$ctrl.UseMnemonic=$false}
        $form.Controls.Add($ctrl)
        return $ctrl
    }
    $heading=Add-HarborControl Label 28 20 550 40 "Harbor Cast $targetVersion for Roku"
    $heading.Font=[Drawing.Font]::new('Segoe UI',18,[Drawing.FontStyle]::Bold)
    $hint=Add-HarborControl Label 30 71 548 44 'Verify on Roku checks the app list without a password. Installing requires Developer Mode and replaces the current developer app.'
    $choices=Add-HarborControl ComboBox 30 127 408 34 ''
    $choices.DropDownStyle='DropDownList'
    $refresh=Add-HarborControl Button 451 124 120 34 'Find again'
    $manual=Add-HarborControl Label 30 176 167 26 'Or enter Roku IP'
    $addressBox=Add-HarborControl TextBox 199 173 372 31 ''
    $label=Add-HarborControl Label 30 221 540 26 'Developer password for rokudev (not your Roku account password)'
    $secretBox=Add-HarborControl TextBox 30 248 541 30 ''
    $secretBox.UseSystemPasswordChar=$true
    $secretBox.MaxLength=256
    $remember=Add-HarborControl CheckBox 30 291 540 30 'Save for automatic Harbor channel updates on this Roku'
    $remember.Checked=$true
    $note=Add-HarborControl Label 30 330 540 54 'Windows protects the saved password for this user. Harbor uses the Roku developer installer over local HTTP with Digest authentication.'
    $status=Add-HarborControl Label 30 390 540 78 'Looking for Roku devices...'
    $status.ForeColor=[Drawing.ColorTranslator]::FromHtml('#83EFDC')
    $install=Add-HarborControl Button 30 483 140 42 'Install Harbor'
    $verify=Add-HarborControl Button 178 483 140 42 'Verify on Roku'
    $open=Add-HarborControl Button 326 483 140 42 'Open on Roku'
    $install.BackColor=[Drawing.ColorTranslator]::FromHtml('#76E6CC')
    $install.ForeColor=$form.BackColor
    $close=Add-HarborControl Button 474 483 97 42 'Cancel'
    $close.DialogResult='Cancel'
    $form.CancelButton=$close
    $choices.Add_SelectedIndexChanged({
        if($choices.SelectedIndex -ge 0){$addressBox.Text=$script:found[$choices.SelectedIndex].Address}
    })
    $addressBox.Add_TextChanged({
        if($script:finished){$script:finished=$false;$install.Enabled=$true;$refresh.Enabled=$true;$close.Text='Cancel'}
        $status.Text='Verify the selected Roku before installing.'
    })
    $discover={
        $install.Enabled=$false;$refresh.Enabled=$false
        $status.Text='Looking for Roku devices...';$form.Refresh()
        $choices.Items.Clear();$addressBox.Clear()
        try{
            $script:found=@(Find-HarborRoku)
            foreach($dev in $script:found){
                [void]$choices.Items.Add("Roku   $($dev.Address)    /    $($dev.Serial)")
            }
            if($choices.Items.Count){
                $choices.SelectedIndex=0
                $status.Text='Confirm the serial in Roku Settings > System > About before installing.'
            }else{
                $status.Text='No Roku replied. Check Wi-Fi or enter the address from Roku Settings > Network > About.'
            }
        }catch{$status.Text='Discovery unavailable. Enter the private Roku IPv4 address above.'}
        finally{$refresh.Enabled=$true;$install.Enabled=$true}
    }
    $form.Add_Shown($discover)
    $refresh.Add_Click($discover)
    $checkRoku={
        param($sender,$eventArgs)
        $ip=$addressBox.Text.Trim()
        if(!(Test-HomeIPv4 $ip)){$status.Text='Choose a Roku or enter its private IPv4 address.';return}
        $status.Text='Reading the Roku app list...';$form.Refresh()
        try {
            $expected=''
            foreach($dev in $script:found){if($dev.Address -eq $ip){$expected=$dev.Serial}}
            $selected=Get-RokuInfo $ip $expected
            if(!$selected.Developer){throw 'Developer Mode is off. Enable it on Roku and restart the device.'}
            if($sender -eq $open){
                $version=Open-HarborOnRoku $selected
                $status.Text="Roku confirmed Harbor Cast $version is open on $ip. Close this window and choose TV status and pairing code."
            }else{
                $version=Confirm-HarborInstall $selected $true
                $status.Text="Harbor Cast $version verified on $ip (serial $($selected.Serial)). Choose Open on Roku."
            }
        }catch{
            $script:finished=$false;$install.Enabled=$true;$refresh.Enabled=$true;$close.Text='Cancel'
            $status.Text='Could not reach the Roku. Check its IP and mobile app control settings.'
            if($_.Exception.Message -match '^(Developer Mode|Installation not confirmed|Roku identity|Harbor is installed)'){$status.Text=$_.Exception.Message}
        }
    }
    $verify.Add_Click($checkRoku)
    $open.Add_Click($checkRoku)
    $install.Add_Click({
        $ip=$addressBox.Text.Trim()
        if(!(Test-HomeIPv4 $ip)){$status.Text='Choose a Roku or enter its private IPv4 address.';return}
        if(!$secretBox.TextLength){$status.Text='Enter the developer password you set on this Roku.';return}
        $install.Enabled=$false;$refresh.Enabled=$false
        $status.Text='Verifying Roku and checking Developer Mode...';$form.Refresh()
        $pass=$null
        try{
            $expected=''
            foreach($dev in $script:found){if($dev.Address -eq $ip){$expected=$dev.Serial}}
            $selected=Get-RokuInfo $ip $expected
            if(!$selected.Developer){$status.Text='Enable Developer Mode on this Roku, restart it, then try again.';return}
            $choice=[Windows.Forms.MessageBox]::Show($form,"Install Harbor TV $targetVersion on $($selected.Name) at $ip (serial $($selected.Serial))? This replaces its current sideloaded app. Store apps are unaffected.",'Confirm Roku','YesNo','Warning','Button2')
            if($choice -ne 'Yes'){ $status.Text='Cancelled. No upload.';return }
            $pass=ConvertTo-SecureString $secretBox.Text -AsPlainText -Force
            $secretBox.Clear()
            $status.Text='Installing Harbor Cast and checking the Roku app list. Please wait...';$form.Refresh()
            $result=Send-HarborPackage $selected $pass $false
            if($result -ne 'verified'){throw 'Installation not confirmed. Please retry.'}
            if($remember.Checked){Save-RokuChoice $selected $pass}
            elseif([IO.File]::Exists($pref)){[IO.File]::Delete($pref)}
            $status.Text="Harbor Cast $targetVersion verified on $ip. Close this window to see pairing details."
            $close.Text='Close'
            $script:finished=$true
        }catch{
            $status.Text='Check Developer Mode, the developer password and local network access. Try the ZIP installer if needed.'
            if($_.Exception.Message -match '^(Developer authentication|Developer Mode|Installation not confirmed|Roku identity|Channel changed|The Roku developer installer)'){$status.Text=$_.Exception.Message}
        }finally{
            if($null -ne $pass){$pass.Dispose()}
            $secretBox.Clear()
            if(!$script:finished){$install.Enabled=$true;$refresh.Enabled=$true}
        }
    })
    try{[void]$form.ShowDialog()}finally{$secretBox.Clear();$form.Dispose()}
}

# Entry point
if($env:HARBOR_INSTALL -eq 'manual'){
    Show-RokuInstaller
    if($script:finished){'installed'}else{'cancelled'}
}elseif($env:HARBOR_INSTALL -eq 'auto'){
    try{Invoke-RokuAutoUpdate}catch{
        if($_.Exception.Message -like 'Developer authentication*'){'auth'}else{'unavailable'}
    }
}
