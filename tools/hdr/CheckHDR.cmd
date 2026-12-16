@echo off
setlocal
pushd "%~dp0VODKA\DualSense-v076-HDR" || exit /b 1
if not exist "CheckHDR.exe" (
    echo Missing CheckHDR.exe.
    popd
    exit /b 2
)
"CheckHDR.exe"
set "rc=%errorlevel%"
popd
if /i not "%~1"=="--check" pause
exit /b %rc%
