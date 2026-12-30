param([string]$Folder)
$ErrorActionPreference='Stop'
if(!$Folder){throw "Pass a test folder with HarborCast.exe, ffmpeg.exe and ffprobe.exe"}
$bin=(Resolve-Path $Folder).Path
$run=New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
Push-Location $run

$p=Start-Process -FilePath "$bin/HarborCast.exe" -ArgumentList '--demo','127.0.0.1' -WindowStyle Hidden -PassThru -RedirectStandardOutput "$pwd/tv.out" -RedirectStandardError "$pwd/tv.err"
try {
Start-Sleep -Milliseconds 700
$pin=[regex]::Match((Get-Content tv.out -Raw),'code\s+(\d{8})').Groups[1].Value
if(!$pin){throw 'not started'}
$base='http://127.0.0.1:8796'
function Reject-TVRequest($url,$method) {
 $r=Invoke-WebRequest $url -Method $method -SkipHttpErrorCheck
 if($r.StatusCode -ne 403){throw 'not rejected'}
}
Reject-TVRequest "$base/pair/bad" Post
$pair=Invoke-RestMethod "$base/pair/$pin" -Method Post
$token,$key=$pair.Split(':')
if($key.Length -ne 32){throw 'pair failed'}
Reject-TVRequest "$base/pair/$pin" Post
$nonce=Invoke-RestMethod "$base/challenge"
$h=[Security.Cryptography.HMACSHA256]::new([Text.Encoding]::ASCII.GetBytes($key))
$proof=[Convert]::ToHexString($h.ComputeHash([Text.Encoding]::ASCII.GetBytes($nonce))).ToLowerInvariant()
$session=Invoke-RestMethod "$base/resume/$proof" -Method Post
Reject-TVRequest "$base/resume/$proof" Post
Reject-TVRequest "$base/$token/state" Get
'Paired, resumed and rejected replay'
for($i=0;$i -lt 16;$i++){
 $state=Invoke-RestMethod "$base/$session/state"
 if($state -eq 'live' -or $state -eq 'error'){break}
 Start-Sleep -Seconds 1
}
$state
if($state -ne 'live'){throw 'encoder not ready'}
Invoke-WebRequest "$base/$session/preview.jpg?v=1" -OutFile tv-demo.jpg
$m=Invoke-RestMethod "$base/$session/live.m3u8"
$part=[regex]::Match($m,"part\d+\.ts").Value
Invoke-WebRequest "$base/$session/$part" -OutFile tv-demo.ts
& "$bin/ffprobe.exe" -v error -show_entries stream=codec_name,width,height,sample_rate -of compact tv-demo.ts
Invoke-RestMethod "$base/$session/stop" -Method Post
$nonce=Invoke-RestMethod "$base/challenge"
$proof=[Convert]::ToHexString($h.ComputeHash([Text.Encoding]::ASCII.GetBytes($nonce))).ToLowerInvariant()
$session=Invoke-RestMethod "$base/resume/$proof" -Method Post
for($i=0;$i -lt 8;$i++){
 $state=Invoke-RestMethod "$base/$session/state"
 if($state -in 'live','preview'){break}
 Start-Sleep -Seconds 1
}
if($state -notin 'live','preview'){throw "reopen failed"}
"Reopened after stop"
Invoke-RestMethod "$base/$session/stop" -Method Post
if(!$p.WaitForExit(6000)){throw 'not stopped'}
} finally {
 if(!$p.HasExited){try{Invoke-RestMethod "$base/$session/stop" -Method Post -TimeoutSec 5|Out-Null}catch{};if(!$p.WaitForExit(6000)){$p.Kill()}}
 Get-Content tv.err -Tail 5
 Get-Content tv.out|Select-String 'Brave'
 Pop-Location
}
