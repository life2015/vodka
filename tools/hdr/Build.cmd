@echo off
setlocal
rem Use a Visual Studio x64 developer shell with a current Windows SDK.
cd /d "%~dp0" || exit /b 1
cl.exe /nologo /std:c++17 /O2 /W4 /EHsc /utf-8 /MT CheckHDR.cpp /Fe:CheckHDR.exe /link user32.lib dxgi.lib
exit /b %errorlevel%
