@echo off
powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "%~dp0scripts\Launch-OwnZapret-Rust.ps1"
exit /b 0
