# Windows PowerShell, release owner only. Private key stays in the user CNG store.
param([string]$Image)
$ErrorActionPreference='Stop'
$name='Harbor-DNS-PlasticBuild-Release-v1'
$public=Join-Path $PSScriptRoot '..\src\release-public.xml'
$provider=[Security.Cryptography.CngProvider]::MicrosoftSoftwareKeyStorageProvider
$key=[Security.Cryptography.CngKey]::Open($name,$provider)
$rsa=[Security.Cryptography.RSACng]::new($key)
try{
 if($rsa.ToXmlString($false) -cne [IO.File]::ReadAllText($public).Trim()){throw 'Wrong release key'}
 $manifest=Get-Content (Join-Path $PSScriptRoot '..\Cargo.toml') -Raw
 if($manifest -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"'){throw 'Missing version'}
 $version=$Matches[1]
 $file=Get-Item -LiteralPath $Image
 if($file.Name -cne 'Harbor.exe'){throw 'Expected Harbor.exe'}
 $record="Harbor-DNS-x64|$version|$((Get-FileHash -LiteralPath $file.FullName).Hash)"
 $sig=$rsa.SignData([Text.Encoding]::ASCII.GetBytes($record),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
 [IO.File]::WriteAllText((Join-Path $file.DirectoryName 'Harbor.update'),"$record|$([Convert]::ToBase64String($sig))")
}finally{$rsa.Dispose();$key.Dispose()}
