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
 $restart=$manual -eq $true
 if($parent){
  [Console]::WriteLine("ready $version")
  [Console]::Out.Flush()
  $restart=[Console]::ReadLine() -ceq 'restart'
  $parent.WaitForExit()
 }
 try {
  if((Get-FileHash -LiteralPath $target).Hash -cne $original){
   if($manual){throw 'Running copy changed. Retry the update.'}
   return
  }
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
 if(!$manual){$start.Arguments='--tray'}
 $start.UseShellExecute=$false
 $start.WorkingDirectory=[IO.Path]::GetDirectoryName($target)
 [void][Diagnostics.Process]::Start($start)
}
function Update-OpenCopy($running,[string]$source,[string]$next) {
 $target=$running.Path
 if(!$target -or $target -eq $source){[Console]::WriteLine('current');return}
 $original=(Get-FileHash -LiteralPath $target).Hash
 $previous=@{
  '2507B44287D65B0A5481B937541EFA29F49A1838C094C9408FC9EB402184B647'='0.6.4'
  'EE465284E68A761D9F0A5849D82E7AAAD2092B19E5A4CF85368CF803E6449DAF'='0.6.6'
  'FD122317B4F0B2FAD52F26622299E011DE31D32E1392A872784F58D17037515E'='0.6.7'
  '865BA62FDEF506FE27CEA3779C2310A18D303410AF3AC519A076B743CB3B09EF'='0.6.8'
  '3AE4E1E2A7617196840863A0B8158C0BCA0F597E319A266485D0DC76F55C5E75'='0.6.9'
  '9C547CFFB6891EA091102E399065B514B00C9D78A3651183DEB0288A29ADB48B'='0.6.10'
  'B945AE55B59C784A67E38206B2903F919AC613F4362960DAFF38D68B43AF3110'='0.6.11'
 }[$original]
 if($original -eq (Get-FileHash -LiteralPath $source).Hash){[Console]::WriteLine('current');return}
 if(!$previous -or [version]$previous -ge [version]$next){throw 'Unrecognized or newer copy'}
 $manifest=Join-Path ([IO.Path]::GetDirectoryName($source)) 'Harbor.update'
 if([IO.File]::Exists($manifest)){
  if((Get-Item -LiteralPath $manifest).Length -gt 4096){throw 'Invalid manifest'}
  $record=[IO.File]::ReadAllText($manifest)
 }else{
  $record=[Text.Encoding]::ASCII.GetString((Fetch "$root/download/v$next/Harbor.update" 4096))
 }
 $parts=Verify-Release $record
 if($parts[1] -cne $next -or (Get-FileHash -LiteralPath $source).Hash -cne $parts[2]){throw 'Wrong release'}
 [Console]::WriteLine("replace $previous")
 [Console]::Out.Flush()
 if([Console]::ReadLine() -cne 'replace'){return}
 if(!$running.WaitForExit(30000)){throw 'Harbor is still open'}
 $env:HARBOR_CURRENT=$previous
 $parent=$null
 Install-Verified ([IO.File]::ReadAllBytes($source)) $parts[2] $target $original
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
 $manual=$env:HARBOR_UPDATE_MODE -eq 'open-copy'
 if($manual){
  if(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){throw 'Use a standard user'}
  Update-OpenCopy $parent $target $env:HARBOR_CURRENT
  exit 0
 }
 $record=[Text.Encoding]::ASCII.GetString((Fetch "$root/latest/download/Harbor.update" 4096))
 $parts=Verify-Release $record
 $version=$parts[1]
 $url="$root/download/v$version"
 if([version]$version -le [version]$env:HARBOR_CURRENT){[Console]::WriteLine('current');exit 0}
 if(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){[Console]::WriteLine('normal');exit 0}
 $image=Fetch "$url/Harbor.exe" 33554432
 Install-Verified $image $parts[2] $target $original
} catch {[Console]::WriteLine('failed');exit 1}
