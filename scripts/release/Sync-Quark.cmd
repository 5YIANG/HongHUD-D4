@echo off
setlocal
cd /d "%~dp0"
node "%~dp0sync-quark.cjs" %*
set "rc=%errorlevel%"
if "%~1"=="" pause
exit /b %rc%
