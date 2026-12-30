# Windows PowerShell, release owner only. Private key stays in the user CNG store.
param([string]$Image,[switch]$Initialize)
$ErrorActionPreference='Stop'
$name='Harbor-TV-preview-release-v1'
$public=Join-Path $PSScriptRoot '..\src\preview-public.xml'
$provider=[Security.Cryptography.CngProvider]::MicrosoftSoftwareKeyStorageProvider
if($Initialize){
 if([IO.File]::Exists($public) -or [Security.Cryptography.CngKey]::Exists($name,$provider)){throw 'Preview trust already initialized'}
 $options=[Security.Cryptography.CngKeyCreationParameters]::new()
 $options.Provider=$provider
 $options.KeyUsage=[Security.Cryptography.CngKeyUsages]::Signing
 $options.ExportPolicy=[Security.Cryptography.CngExportPolicies]::None
 $options.Parameters.Add([Security.Cryptography.CngProperty]::new('Length',[BitConverter]::GetBytes([int]3072),0))
 $key=[Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::Rsa,$name,$options)
}else{$key=[Security.Cryptography.CngKey]::Open($name,$provider)}
$rsa=[Security.Cryptography.RSACng]::new($key)
try{
 if($Initialize){[IO.File]::WriteAllText($public,$rsa.ToXmlString($false));return}
 if($rsa.ToXmlString($false) -cne [IO.File]::ReadAllText($public).Trim()){throw 'Wrong release key'}
 $manifest=Get-Content (Join-Path $PSScriptRoot '..\Cargo.toml') -Raw
 if($manifest -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"'){throw 'Missing version'}
 $version=$Matches[1]
 $file=Get-Item -LiteralPath $Image
 if($file.Name -cne 'Harbor.exe'){throw 'Expected Harbor.exe'}
 $record="Harbor-TV-preview-x64|$version|$((Get-FileHash -LiteralPath $file.FullName).Hash)"
 $sig=$rsa.SignData([Text.Encoding]::ASCII.GetBytes($record),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
 [IO.File]::WriteAllText((Join-Path $file.DirectoryName 'Harbor.update'),"$record|$([Convert]::ToBase64String($sig))")
}finally{$rsa.Dispose();$key.Dispose()}
