param(
    [switch]$Build
)

$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
$AppProj = Join-Path $Root "OwnZapret.App\OwnZapret.App.csproj"
$ExeRelease = Join-Path $Root "OwnZapret.App\bin\Release\net8.0-windows\OwnZapret.App.exe"
$Utf8 = New-Object System.Text.UTF8Encoding $false

function Stop-OwnZapretQuiet {
    foreach ($null in 1..3) {
        Get-Process -Name "OwnZapret.App", "winws" -ErrorAction SilentlyContinue |
            Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 350
    }
}

function Test-OwnZapretRunning {
    return $null -ne (Get-Process -Name "OwnZapret.App" -ErrorAction SilentlyContinue | Select-Object -First 1)
}

function Set-SplashStatus([string]$Code) {
    $path = Join-Path $env:TEMP "OwnZapret-splash-status.txt"
    try {
        [System.IO.File]::WriteAllText($path, $Code, $Utf8)
    }
    catch {
        # Best-effort.
    }
}

function Start-EarlySplash([string]$ExePath) {
    if (-not (Test-Path $ExePath)) { return }
    Set-SplashStatus "START"
    Start-Process -FilePath $ExePath -ArgumentList "--early-splash" -WindowStyle Normal | Out-Null
    Start-Sleep -Milliseconds 350
}

function Dismiss-EarlySplash {
    Set-SplashStatus "DISMISS"
}

function Show-OwnZapretError([string]$Message) {
    Dismiss-EarlySplash
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.MessageBox]::Show(
        $Message,
        "Own Zapret",
        [System.Windows.Forms.MessageBoxButtons]::OK,
        [System.Windows.Forms.MessageBoxIcon]::Error) | Out-Null
}

function Test-StaleOwnZapretBuild([string]$ExePath) {
    if (-not (Test-Path $ExePath)) { return $true }

    $builtAt = (Get-Item $ExePath).LastWriteTimeUtc
    $roots = @(
        (Join-Path $Root "OwnZapret.App"),
        (Join-Path $Root "OwnZapret.Core")
    )

    foreach ($dir in $roots) {
        $newer = Get-ChildItem $dir -Recurse -File -ErrorAction SilentlyContinue |
            Where-Object { $_.Extension -in '.cs', '.xaml' -and $_.FullName -notmatch '\\(obj|bin)\\' } |
            Where-Object { $_.LastWriteTimeUtc -gt $builtAt } |
            Select-Object -First 1
        if ($newer) { return $true }
    }

    return $false
}

Stop-OwnZapretQuiet

if (-not (Get-Command dotnet -ErrorAction SilentlyContinue)) {
    Show-OwnZapretError ".NET 8 SDK not found.`nhttps://dotnet.microsoft.com/download/dotnet/8.0"
    exit 1
}

$exe = if (Test-Path $ExeRelease) { $ExeRelease } else { $null }
$needBuild = $Build -or (-not $exe) -or (Test-StaleOwnZapretBuild $exe)

function Ensure-TgWsProxyEngine {
    $engineScript = Join-Path $Root "scripts\Build-TgWsProxyEngine.ps1"
    if (-not (Test-Path $engineScript)) { return }

    $bundled = Join-Path $Root "bundled\tg-ws-proxy"
    $hasEngine = $false
    if (Test-Path $bundled) {
        $hasEngine = @(Get-ChildItem $bundled -Filter "TgWsProxy_engine*.exe" -ErrorAction SilentlyContinue).Count -gt 0
    }

    if (-not $hasEngine) {
        Write-Host "Building headless tg-ws-proxy engine (no tray icon)..."
        & $engineScript
        if ($LASTEXITCODE -ne 0) {
            Show-OwnZapretError @"
Не удалось собрать консольный движок tg-ws-proxy.
Установите Python 3.11+ и запустите:
scripts\Build-TgWsProxyEngine.ps1
"@
            exit 1
        }
    }
}

Ensure-TgWsProxyEngine

if ($needBuild) {
    Stop-OwnZapretQuiet

    if (Test-OwnZapretRunning) {
        Show-OwnZapretError @"
Не удалось собрать проект: Own Zapret всё ещё запущен.
Закройте через иконку в трее → «Выход» (или Диспетчер задач) и запустите снова.
"@
        exit 1
    }

    Set-SplashStatus "BUILD"
    & dotnet build $AppProj -c Release --nologo -v q
    if ($LASTEXITCODE -ne 0) {
        Show-OwnZapretError @"
Сборка не удалась.
Закройте все окна Own Zapret и winws, затем запустите снова.
Или соберите вручную:
dotnet build ""$AppProj"" -c Release
"@
        exit 1
    }

    $exe = if (Test-Path $ExeRelease) { $ExeRelease } else { $null }

    if (-not $exe) {
        Show-OwnZapretError "exe not found after build."
        exit 1
    }
}

if ($exe -and -not (Test-OwnZapretRunning)) {
    Start-EarlySplash $exe
}

Set-SplashStatus "UAC"
Start-Process -FilePath $exe -Verb RunAs | Out-Null
Start-Sleep -Seconds 12
$count = @(Get-Process -Name "OwnZapret.App" -ErrorAction SilentlyContinue).Count
if ($count -le 1) {
    Dismiss-EarlySplash
}
