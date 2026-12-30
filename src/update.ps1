# Embedded Windows PowerShell worker for signed stable releases.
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
 $temp="$target.$([guid]::NewGuid()).tmp"
 $backup="$target.$($env:HARBOR_CURRENT).$([guid]::NewGuid()).bak"
 $stream=[IO.File]::Open($temp,'CreateNew','Write','None')
 try{$stream.Write($image,0,$image.Length);$stream.Flush($true)}finally{$stream.Dispose()}
 if((Get-FileHash -LiteralPath $temp).Hash -ne $hash){throw 'Staged file mismatch'}
 $restart=$false
 if($parent){
  [Console]::WriteLine("ready $version")
  [Console]::Out.Flush()
  $restart=[Console]::ReadLine() -ceq 'restart'
  $parent.WaitForExit()
 }
 try {
  if((Get-FileHash -LiteralPath $target).Hash -cne $original){return}
  if((Get-FileHash -LiteralPath $temp).Hash -cne $hash){throw 'Staged file changed'}
  [IO.File]::Replace($temp,$target,$backup)
  if((Get-FileHash -LiteralPath $target).Hash -cne $hash){throw 'Replacement mismatch'}
  if($restart){Start-Harbor $target}
 }catch{
  if([IO.File]::Exists($backup) -and (Get-FileHash -LiteralPath $backup).Hash -ceq $original){
   [IO.File]::Replace($backup,$target,$temp)
  }
  if($restart -and (Get-FileHash -LiteralPath $target).Hash -ceq $original){Start-Harbor $target}
  throw
 }
}
function Start-Harbor([string]$target){
 $start=[Diagnostics.ProcessStartInfo]::new()
 $start.FileName=$target
 $start.Arguments='--tray'
 $start.UseShellExecute=$false
 $start.WorkingDirectory=[IO.Path]::GetDirectoryName($target)
 [void][Diagnostics.Process]::Start($start)
}
try {
 Add-Type -AssemblyName System.Net.Http
 [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
 $parent=Get-Process -Id ([int]$env:HARBOR_PID) -ErrorAction SilentlyContinue
 $target=$env:HARBOR_PROGRAM
 $original=(Get-FileHash -LiteralPath $target).Hash
 if(!$parent){throw 'Missing host'}
 # Keep the original process handle even if Quit closes the pipe before WaitForExit.
 [void]$parent.Handle
 $record=[Text.Encoding]::ASCII.GetString((Fetch "$root/latest/download/Harbor.update" 4096))
 $parts=Verify-Release $record
 $version=$parts[1]
 $url="$root/download/v$version"
 if([version]$version -le [version]$env:HARBOR_CURRENT){[Console]::WriteLine('current');exit 0}
 if(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){[Console]::WriteLine('normal');exit 0}
 $image=Fetch "$url/Harbor.exe" 33554432
 Install-Verified $image $parts[2] $target $original
} catch {[Console]::WriteLine('failed');exit 1}
