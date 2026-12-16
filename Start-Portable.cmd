@echo off
setlocal DisableDelayedExpansion
set "RT=%~dp0runtime"
if not exist "%RT%\velocity_cef.exe" goto failed
if not exist "%RT%\libcef.dll" goto failed
if exist "%RT%\user-data" goto failed
if exist "%RT%\Default" goto failed
"%SystemRoot%\System32\icacls.exe" "%RT%" /grant "*S-1-15-2-1:(OI)(CI)(RX)" "*S-1-15-2-2:(OI)(CI)(RX)" /T /Q /L >nul
if errorlevel 1 goto failed
start "" /D "%RT%" "%RT%\velocity_cef.exe" --velocity-profile="%~dp0user-data"
exit /b 0
:failed
echo Cannot prepare CEF. Extract the entire ZIP into a new writable NTFS folder. See INSTALL.md.
pause
exit /b 1
