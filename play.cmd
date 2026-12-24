@echo off
rem Double-click to choose between the C# and Rust versions
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0play.ps1" %*
if errorlevel 1 pause
