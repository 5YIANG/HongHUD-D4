@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if exist "scripts\dev\Start-HongHUD.ps1" goto dev
if not exist "HongHUD-D4.exe" goto missing
start "" "%~dp0HongHUD-D4.exe"
exit /b %errorlevel%

:dev
rem Let Windows PowerShell load its own modules when started from PowerShell 7.
set "PSModulePath="
powershell.exe -NoLogo -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\dev\Start-HongHUD.ps1"
if not errorlevel 1 exit /b 0
pause
exit /b 1

:missing
echo Please extract the full HongHUD-D4 ZIP or restore the source checkout.
pause
exit /b 1
