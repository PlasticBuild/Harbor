# Run in Windows PowerShell. Uses an ephemeral test key and disposable target.
$ErrorActionPreference='Stop'
$scriptText=(Get-Content "$PSScriptRoot\..\src\update.ps1" -Raw).Replace("`r",'')
$body=$scriptText.Substring(0,$scriptText.IndexOf("try {"+[char]10+" Add-Type"))
. ([scriptblock]::Create($body))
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
$data="Harbor-DNS-x64|$version|$hash"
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