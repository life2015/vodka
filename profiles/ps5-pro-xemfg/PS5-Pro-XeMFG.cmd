@echo off
setlocal
cd /d "%~dp0PS5-Pro-XeMFG" || exit /b 1
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules"
set "check="
if /i "%~1"=="--check" set "check=-CheckOnly"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File ".\Start-XeMfg.ps1" %check%
set "result=%errorlevel%"
if not "%result%"=="0" if not defined check pause
exit /b %result%
