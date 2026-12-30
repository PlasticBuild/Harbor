@echo off
cd /d "%~dp0"
echo This creates a minimized Harbor Cast shortcut in your Windows Startup folder.
echo Run this after pairing your Roku. Keep this folder in its current location.
choice /M "Enable automatic startup at sign-in"
if errorlevel 2 exit /b
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $exe=(Get-Item -LiteralPath '.\HarborCast.exe').FullName; $p=Join-Path ([Environment]::GetFolderPath('Startup')) 'Harbor Cast TV.lnk'; if(Test-Path -LiteralPath $p){throw 'A startup shortcut already exists. Check shell:startup first.'}; $s=(New-Object -ComObject WScript.Shell).CreateShortcut($p); $s.TargetPath=$exe; $s.WorkingDirectory=Split-Path -Parent $exe; $s.WindowStyle=7; $s.Save(); Write-Output 'Startup enabled. To disable, remove Harbor Cast TV from shell:startup.'"
pause
