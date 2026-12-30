param([string]$Folder)
$ErrorActionPreference='Stop'
if(!$Folder){throw "Pass the folder containing the three executables"}
$bin=(Resolve-Path $Folder).Path
$run=New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
Push-Location $run

$p=Start-Process -FilePath "$bin/HarborCast.exe" -ArgumentList '--demo','127.0.0.1' -WindowStyle Hidden -PassThru -RedirectStandardOutput "$pwd/cast-test.out" -RedirectStandardError "$pwd/cast-test.err"
try {
Start-Sleep -Milliseconds 700
$log=Get-Content cast-test.out -Raw
$pin=[regex]::Match($log,'code\s+(\d{8})').Groups[1].Value
if(!$pin){throw 'not started'}
$base='http://127.0.0.1:8796'
function Assert-Rejection($url,$method) {
 $r=Invoke-WebRequest $url -Method $method -SkipHttpErrorCheck
 if($r.StatusCode -ne 403){throw 'not rejected'}
}
Assert-Rejection "$base/pair/bad" Post
$session=Invoke-RestMethod "$base/pair/$pin" -Method Post
if($session.Length -ne 32){throw 'pair failed'}
Assert-Rejection "$base/pair/$pin" Post
Assert-Rejection "$base/unpaired/live.m3u8" Get
Assert-Rejection "$base/$session/key/ok" Post
for($i=0;$i -lt 16;$i++){
 $state=Invoke-RestMethod "$base/$session/state"
 if($state -eq 'live'){break}
 Start-Sleep -Seconds 1
}
if($state -ne 'live'){throw 'encoder not ready'}
Invoke-WebRequest "$base/$session/preview.jpg?v=1" -OutFile cast-demo.jpg
$m=Invoke-RestMethod "$base/$session/live.m3u8"
$part=[regex]::Match($m,"part\d+\.ts").Value
Invoke-WebRequest "$base/$session/$part" -OutFile cast-demo.ts
& "$bin/ffprobe.exe" -v error -show_entries stream=codec_name,width,height,sample_rate -of compact cast-demo.ts
& "$bin/ffprobe.exe" -v error -show_entries stream=codec_name,width,height -of compact cast-demo.jpg
Invoke-RestMethod "$base/$session/stop" -Method Post
if(!$p.WaitForExit(3000)){throw 'not stopped'}
'Pairing, rejection, test stream and disconnect checked.'
} finally {
 if(!$p.HasExited){$p.Kill()}
 Get-Content cast-test.err -Tail 3
 Pop-Location
}
