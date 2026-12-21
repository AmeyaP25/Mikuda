@echo off
rem Starts Glimpse with no black window. Nothing is installed.
start "" "%SystemRoot%\System32\conhost.exe" --headless "%~dp0mikuda.exe" app
