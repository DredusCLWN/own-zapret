@echo off
setlocal
chcp 65001 >nul

call "%~dp0Kill-OwnZapret.bat" nopause
timeout /t 1 /nobreak >nul

cd /d "%~dp0"
call "%~dp0Start-OwnZapret.bat"
