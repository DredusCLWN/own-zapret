@echo off
setlocal
chcp 65001 >nul
cd /d "%~dp0"

set "TARGET=%LOCALAPPDATA%\OwnZapret\zapret"
set "SOURCE=%~dp0flowseal"

if not exist "%SOURCE%\bin\winws.exe" (
    echo.
    echo Папка flowseal не найдена.
    echo.
    echo 1. Скачайте https://github.com/flowseal/zapret-discord-youtube/releases
    echo 2. Распакуйте в: %SOURCE%
    echo    ^(должен быть файл flowseal\bin\winws.exe^)
    echo 3. Запустите этот bat снова.
    echo.
    pause
    exit /b 1
)

echo Копирование в %TARGET% ...
mkdir "%TARGET%" 2>nul
xcopy /E /Y /I "%SOURCE%\*" "%TARGET%\" >nul
if errorlevel 1 (
    echo Ошибка копирования.
    pause
    exit /b 1
)

echo Готово. Запустите Start-OwnZapret.bat
pause
