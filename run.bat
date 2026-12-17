@echo off
rem Double-click to open Mikuda. Double-click again to close it.
rem Only this folder's own build is used.
set "MIKUDA=%~dp0target\release\mikuda.exe"
if not exist "%MIKUDA%" (
    echo Mikuda is not built yet. Run: cargo build --release
    pause
    exit /b 1
)
rem conhost --headless runs it with no terminal window.
start "" conhost.exe --headless "%MIKUDA%" app --toggle
