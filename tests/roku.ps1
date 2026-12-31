# Run from repo root with Windows PowerShell. No network or real installer credentials.
$ErrorActionPreference='Stop'
$env:HARBOR_CHANNEL='0.4.5'
$env:HARBOR_INSTALL='test'
$source=Get-Content src/roku.ps1 -Raw
$source=$source.Replace('[void]$form.ShowDialog()', 'if(!$secretBox.UseSystemPasswordChar -or $form.Controls.Count -lt 10){throw "bad UI"}')
. ([scriptblock]::Create($source))
Show-RokuInstaller
function Check($value,$label){if(!$value){throw $label}}
$ip='192.168.1.22'
$reply="HTTP/1.1 200 OK`r`nST: roku:ecp`r`nUSN: uuid:roku:ecp:TESTSERIAL`r`nLocation: http://$($ip):8060/"
Check ((Read-RokuAnnouncement $reply $ip).Serial -eq 'TESTSERIAL') 'discovery'
Check (!(Read-RokuAnnouncement $reply '192.168.1.23')) 'source mismatch'
Check (!(Test-HomeIPv4 '8.8.8.8')) 'public IP'
Check (Test-InstallFailure 'Application Received Install Failure') 'error in HTTP 200'
$root=[IO.Directory]::CreateDirectory((Join-Path $env:TEMP ([guid]::NewGuid().ToString()))).FullName
$pref=Join-Path $root 'test.json'
$archive=Join-Path $root 'fixture.zip'
[IO.File]::WriteAllText($archive,'simulated')
$env:HARBOR_ARCHIVE_SHA=(Get-FileHash $archive).Hash
$pass=ConvertTo-SecureString 'fixture-only' -AsPlainText -Force
$client=New-RokuClient $ip $pass
$client.Dispose()
$script:name='Harbor Cast'
$script:version='0.4.0'
$script:active='dev'
$script:posts=0
function Get-RokuXml($address,$resource){
 if($address -ne '192.168.1.22'){throw 'offline'}
 switch($resource){
 'device-info'{[xml]'<device-info><serial-number>TESTSERIAL</serial-number><developer-enabled>true</developer-enabled></device-info>'}
 'apps'{
    if($script:delay -gt 0){$script:delay--;throw 'offline'}
    if(!$script:name){return [xml]"<apps><app id='123' version='0.4.5'>Harbor Cast</app></apps>"}
    [xml]"<apps><app id='dev' version='$script:version'>$script:name</app></apps>"
 }
 'active-app'{[xml]"<active-app><app id='$script:active'>$script:name</app></active-app>"}
 }
}
function Find-HarborRoku {Read-RokuAnnouncement $reply $ip}
function New-RokuClient{
 $mock=[pscustomobject]@{}
 $mock|Add-Member ScriptMethod Dispose {}
 $mock|Add-Member ScriptMethod PostAsync {
 param($url,$form)
 if($url -eq 'http://192.168.1.22:8060/launch/dev'){
    $script:active='dev'
    return [Threading.Tasks.Task]::FromResult([Net.Http.HttpResponseMessage]::new([Net.HttpStatusCode]::OK))
 }
 $payload=$form.ReadAsStringAsync().Result
 $action=if($script:name){'Replace'}else{'Install'}
 if(!$payload.Contains($action) -or !$payload.Contains('name="archive"; filename="Harbor-TV.zip"') -or !$payload.Contains('name="mysubmit"') -or $form.Headers.ContentType.ToString().Contains('boundary="')){throw 'invalid multipart headers'}
 if($url -ne 'http://192.168.1.22/plugin_install' -or ($payload -match 'dev_autolaunch') -ne $automatic -or $payload -notmatch 'simulated' -or $payload -notmatch 'mysubmit'){throw 'bad upload'}
 $script:posts++
 $script:version='0.4.5'
 $script:delay=$script:afterPost
 $res=[Net.Http.HttpResponseMessage]::new([Net.HttpStatusCode]::OK)
 $res.Content=[Net.Http.StringContent]::new('Install Success')
 return [Threading.Tasks.Task]::FromResult($res)
 }
 return $mock
}
$d=Get-RokuInfo $ip 'TESTSERIAL'
$wrong=$false
try{Get-RokuInfo $ip 'WRONG'}catch{$wrong=$true}
Check $wrong 'serial mismatch'
$d.Address='192.168.1.23'
Save-RokuChoice $d $pass
Save-RokuChoice $d $pass
Check ((Get-Content $pref -Raw) -notmatch 'fixture-only') 'password storage'
Check ((Invoke-RokuAutoUpdate) -eq 'busy') 'active app'
$script:active='home'
$script:name='Someone Else'
Check ((Invoke-RokuAutoUpdate) -eq 'skipped') 'other app'
$script:name='Harbor Cast'
$script:version='0.5.0'
Check ((Invoke-RokuAutoUpdate) -eq 'skipped') 'downgrade'
$script:version='0.4.0'
$hash=$env:HARBOR_ARCHIVE_SHA
$env:HARBOR_ARCHIVE_SHA='bad'
$blocked=$false
try{Invoke-RokuAutoUpdate}catch{$blocked=$_.Exception.Message -like 'Channel changed*'}
Check $blocked 'modified package'
$env:HARBOR_ARCHIVE_SHA=$hash
Check ((Invoke-RokuAutoUpdate) -eq 'verified') 'upgrade'
Check ((Get-Content $pref -Raw|ConvertFrom-Json).Address -eq $ip) 'new IP'
Check ((Invoke-RokuAutoUpdate) -eq 'skipped') 'current channel'
Check ($script:posts -eq 1) 'only one upload'
function Start-Sleep([int]$Milliseconds){}
$d.Address=$ip
$script:name=''
$blocked=$false
try{Send-HarborPackage $d $pass $false}catch{$blocked=$_.Exception.Message -like 'Installation not confirmed*missing*'}
Check $blocked 'HTTP success without the developer app'
$script:name='Harbor Cast'
foreach($script:version in '0.4.0','0.4.5.2','invalid'){
    $blocked=$false
    try{Confirm-HarborInstall $d}catch{$blocked=$_.Exception.Message -like 'Installation not confirmed*'}
    Check $blocked 'wrong version after upload'
}
$script:afterPost=2
Check ((Send-HarborPackage $d $pass $false) -eq 'verified') 'delayed app list'
$script:version='0.4.1'
Check ((Confirm-HarborInstall $d $true) -eq '0.4.1') 'verify older installed channel'
$script:name='Other'
$blocked=$false
try{Open-HarborOnRoku $d}catch{$blocked=$_.Exception.Message -like '*Another developer app*'}
Check ($blocked -and $script:active -eq 'home') 'never launch another developer app'
$script:name='Harbor Cast'
Check ((Open-HarborOnRoku $d) -eq '0.4.1' -and $script:active -eq 'dev') 'confirm active Harbor'
$script:version='0.4.5'
$d.Serial='WRONG'
$blocked=$false
try{Confirm-HarborInstall $d}catch{$blocked=$_.Exception.Message -like 'Roku identity changed*'}
Check $blocked 'device changed after upload'
$pass.Dispose()
'PASS installer UI, discovery, identity, Windows protection, simulated upgrade and skip checks'
