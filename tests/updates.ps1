# Run in Windows PowerShell. Uses an ephemeral test key and disposable target.
$ErrorActionPreference='Stop'
$scriptText=(Get-Content "$PSScriptRoot\..\src\update.ps1" -Raw).Replace("`r",'')
$body=$scriptText.Substring(0,$scriptText.IndexOf("try {"+[char]10+" Add-Type"))
. ([scriptblock]::Create($body))
$assets=@(@{name='Harbor.exe'},@{name='Harbor.update'})
$feed=@(
 @{tag_name='v1.9.0-preview.1';prerelease=$true;assets=$assets}
 @{tag_name='v1.10.0-preview.1';prerelease=$true;assets=$assets}
 @{tag_name='v3.0.0-preview.1';prerelease=$true;draft=$true;assets=$assets}
 @{tag_name='v4.0.0-preview.1';prerelease=$true;assets=@()}
 @{tag_name='v8.0.0';prerelease=$false;assets=$assets}
 @{tag_name='reader-v9.0.0';prerelease=$true;assets=$assets}
)
if((Select-Preview $feed) -ne '1.10.0'){throw 'Wrong release selected'}
$key=[Security.Cryptography.RSACng]::new(2048)
$env:HARBOR_PUBLIC=$key.ToXmlString($false)
$env:HARBOR_CURRENT='1.0.0'
$version='1.0.1'
$parent=$null
$target=Join-Path ([IO.Path]::GetTempPath()) ("Harbor-Test-"+[guid]::NewGuid()+".bin")
[IO.File]::WriteAllBytes($target,[byte[]](1,2,3))
$original=(Get-FileHash -LiteralPath $target).Hash
$image=[byte[]](77,90,0,42)
$hash=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($image)).Replace('-','')
$data="Harbor-TV-preview-x64|$version|$hash"
$sig=$key.SignData([Text.Encoding]::ASCII.GetBytes($data),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
$record="$data|$([Convert]::ToBase64String($sig))"
$parts=Verify-Release $record
if($parts[2] -ne $hash){throw 'Signature test failed'}
$rejected=$false
try{Verify-Release ($record.Replace('1.0.1','1.0.2'))}catch{$rejected=$true}
if(!$rejected){throw 'Modified version accepted'}
$rejected=$false
try{Install-Verified ([byte[]](77,90,0,41)) $hash $target $original}catch{$rejected=$true}
if(!$rejected){throw 'Modified image accepted'}
Install-Verified $image $hash $target $original
if((Get-FileHash $target).Hash -ne $hash){throw 'Replacement failed'}
'Passed signature, tampering and replacement checks.'

# Exercise the handoff without launching Harbor or affecting actual network settings.
$parent=[pscustomobject]@{}
$parent|Add-Member ScriptMethod WaitForExit {$script:waited=$true}
function Start-Harbor([string]$path){
 if(!$script:waited){throw 'Restarted too early'}
 $script:launches++
 if($script:failLaunch -and $script:launches -eq 1){throw 'Simulated launch failure'}
}
$inputBefore=[Console]::In
try{
 foreach($case in 'restart','quit','rollback'){
  $script:waited=$false
  $script:launches=0
  $script:failLaunch=$case -eq 'rollback'
  $request=if($case -eq 'quit'){''}else{'restart'}
  [Console]::SetIn([IO.StringReader]::new($request))
  [IO.File]::WriteAllBytes($target,[byte[]](1,2,3))
  try{Install-Verified $image $hash $target $original}
  catch{if(!$script:failLaunch -or $_.Exception.Message -ne 'Simulated launch failure'){throw}}
  $expected=@{restart=1;quit=0;rollback=2}
  $wanted=if($script:failLaunch){$original}else{$hash}
  if(!$script:waited -or $script:launches -ne $expected[$case] -or (Get-FileHash $target).Hash -ne $wanted){throw "Failed $case"}
 }
}finally{[Console]::SetIn($inputBefore);$key.Dispose()}
'Passed restart, explicit quit and rollback checks.'
