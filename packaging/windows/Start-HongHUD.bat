@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if not exist "HongHUD-D4.exe" (
    echo Please extract the full HongHUD-D4 ZIP.
    pause
    exit /b 1
)
start "" "%~dp0HongHUD-D4.exe"
exit /b %errorlevel%
