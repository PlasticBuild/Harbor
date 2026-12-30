# Embedded by update.rs. Only signed stable releases from the fixed project are eligible.
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$root='https://github.com/PlasticBuild/Harbor-DNS/releases'
function Fetch([string]$url,[int]$limit) {
 $http=[System.Net.Http.HttpClient]::new()
 try {
  $http.Timeout=[TimeSpan]::FromSeconds(45)
  $http.MaxResponseContentBufferSize=$limit
  $http.DefaultRequestHeaders.UserAgent.ParseAdd('Harbor-DNS-Updater/1')
  return ,($http.GetByteArrayAsync($url).GetAwaiter().GetResult())
 } finally {$http.Dispose()}
}
function Verify-Release([string]$record) {
 $parts=$record.Trim().Split('|')
 if($parts.Length -ne 4 -or $parts[0] -cne 'Harbor-DNS-x64' -or $parts[1] -cnotmatch '^\d{1,5}\.\d{1,5}\.\d{1,5}$' -or $parts[2] -cnotmatch '^[A-F0-9]{64}$'){throw 'Invalid record'}
 $rsa=[Security.Cryptography.RSACng]::new()
 try {
 $rsa.FromXmlString($env:HARBOR_PUBLIC)
 $data=[Text.Encoding]::ASCII.GetBytes(($parts[0..2] -join '|'))
 if(!$rsa.VerifyData($data,[Convert]::FromBase64String($parts[3]),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)){throw 'Signature failed'}
 } finally {$rsa.Dispose()}
 return $parts
}
function Install-Verified([byte[]]$image,[string]$hash,[string]$target,[string]$original) {
 $sha=[Security.Cryptography.SHA256]::Create()
 try{$digest=[BitConverter]::ToString($sha.ComputeHash($image)).Replace('-','')}finally{$sha.Dispose()}
 if($digest -cne $hash -or $image[0] -ne 77 -or $image[1] -ne 90){throw 'Image mismatch'}
 [Console]::WriteLine("ready $version")
 [Console]::Out.Flush()
 if($parent){$parent.WaitForExit()}
 if((Get-FileHash -LiteralPath $target).Hash -ne $original){return}
 $temp="$target.$([guid]::NewGuid()).tmp"
 $backup="$target.$($env:HARBOR_CURRENT).$([guid]::NewGuid()).bak"
 $stream=[IO.File]::Open($temp,'CreateNew','Write','None')
 try{$stream.Write($image,0,$image.Length);$stream.Flush($true)}finally{$stream.Dispose()}
 if((Get-FileHash -LiteralPath $temp).Hash -ne $hash){throw 'Staged file mismatch'}
 [IO.File]::Replace($temp,$target,$backup)
}
try {
 Add-Type -AssemblyName System.Net.Http
 [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
 $parent=Get-Process -Id ([int]$env:HARBOR_PID) -ErrorAction SilentlyContinue
 $target=$env:HARBOR_PROGRAM
 $original=(Get-FileHash -LiteralPath $target).Hash
 $record=[Text.Encoding]::ASCII.GetString((Fetch "$root/latest/download/Harbor.update" 4096))
 $parts=Verify-Release $record
 $version=$parts[1]
 if([version]$version -le [version]$env:HARBOR_CURRENT){[Console]::WriteLine('current');exit 0}
 if(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){[Console]::WriteLine('normal');exit 0}
 $image=Fetch "$root/download/v$version/Harbor.exe" 33554432
 Install-Verified $image $parts[2] $target $original
} catch {[Console]::WriteLine('failed');exit 1}
