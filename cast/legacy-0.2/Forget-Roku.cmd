@echo off
cd /d "%~dp0"
choice /M "Revoke the remembered Roku and stop the host (keeps your Brave profile)"
if errorlevel 2 exit /b
HarborCast.exe --forget
pause
