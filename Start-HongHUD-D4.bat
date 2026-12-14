@echo off
setlocal
cd /d "%~dp0"
set "STAGED="
if exist "HongHUD-D4.exe" (
    start "" "HongHUD-D4.exe"
    exit /b
)
if exist "dist\last-build.txt" (
    set /p "STAGED="<"dist\last-build.txt"
)
if defined STAGED if exist "%STAGED%\HongHUD-D4.exe" (
    start "" /d "%STAGED%" "%STAGED%\HongHUD-D4.exe"
    exit /b
)
echo Please extract the full HongHUD-D4 test ZIP or build it with scripts\Build-HongHUD.ps1.
pause
exit /b 1
