$ErrorActionPreference="Stop"
Set-Location $PSScriptRoot
pnpm.cmd exec rk build --compile-ts
if($LASTEXITCODE){throw "Roku build failed"}
$dir="dist-build/bundle"
$hbc="$dir/source/compiled/index.hbc"
if(!(Test-Path $hbc) -or (Get-Item $hbc).LastWriteTime -lt (Get-Item "$dir/source/compiled/index.js").LastWriteTime){
    # SDK 2.20.0 can fail to quote the compiler path on Windows.
    & "./node_modules/@roku-sdk/tooling/bin/win32/x64/hermesc.exe" -emit-binary -w -g0 -fstrip-function-names "$dir/source/compiled/index.js" -out $hbc
    if($LASTEXITCODE){throw "Hermes compilation failed"}
}
if((Get-Item $hbc).Length -lt 1000){throw "Missing bytecode"}
Copy-Item NOTICES.txt $dir
Push-Location $dir
try {
    $zip="../Harbor-Reader-RSG-0.5.0.zip"
    if(Test-Path $zip){throw "Move the previous ZIP before building again"}
    7z a -tzip -mx=9 $zip manifest NOTICES.txt components images source '-xr!*.map' '-xr!*.js'
    if($LASTEXITCODE){throw "ZIP failed"}
} finally {Pop-Location}
