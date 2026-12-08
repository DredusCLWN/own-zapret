@echo off
setlocal
set "OwnZapretExe=%~dp0dist\OwnZapret-Rust-UI\ownzapret.exe"
if not exist "%OwnZapretExe%" set "OwnZapretExe=%~dp0dist\OwnZapret-Rust\ownzapret.exe"
if exist "%OwnZapretExe%" (
    start "" /wait "%OwnZapretExe%" --quit
)
exit /b 0
