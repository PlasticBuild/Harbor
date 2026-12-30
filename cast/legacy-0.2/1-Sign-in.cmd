@echo off
cd /d "%~dp0"
HarborCast.exe --sign-in
if errorlevel 1 pause
