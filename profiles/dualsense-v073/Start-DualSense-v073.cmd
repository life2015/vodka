@echo off
setlocal
cd /d "%~dp0VODKA\DualSense-v073" || exit /b 1
if not exist "vodka-portable.txt" exit /b 1
if not exist "vodka-launcher.exe" exit /b 1
if not exist "vodka.exe" exit /b 1
if /i "%~1"=="--check" exit /b 0
for /f "tokens=1 delims==" %%G in ('set LARP_ 2^>nul') do set "%%G="
start "" "vodka-launcher.exe"
