param(
    [string]$Tag = "v1.8.1",
    [switch]$Force
)

$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
$BundledDir = Join-Path $Root "bundled\tg-ws-proxy"
$SpecPath = Join-Path $Root "packaging\tg-ws-proxy\windows_engine.spec"
$CloneDir = Join-Path $env:TEMP "tg-ws-proxy-src"
$EngineName = "TgWsProxy_engine_windows.exe"
$OutputPath = Join-Path $BundledDir $EngineName

function Resolve-EngineName {
    if ([Environment]::Is64BitOperatingSystem -eq $false) {
        return "TgWsProxy_engine_windows_7_32bit.exe"
    }

    if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") {
        return "TgWsProxy_engine_windows_arm64.exe"
    }

    $os = [Environment]::OSVersion.Version
    if ($os.Major -lt 10) {
        return "TgWsProxy_engine_windows_7_64bit.exe"
    }

    return "TgWsProxy_engine_windows.exe"
}

$EngineName = Resolve-EngineName
$OutputPath = Join-Path $BundledDir $EngineName
$EngineBase = [System.IO.Path]::GetFileNameWithoutExtension($EngineName)

if ((Test-Path $OutputPath) -and -not $Force) {
    Write-Host "Engine already exists: $OutputPath"
    exit 0
}

foreach ($cmd in @("python", "py")) {
    if (Get-Command $cmd -ErrorAction SilentlyContinue) {
        $Python = $cmd
        break
    }
}

if (-not $Python) {
    throw "Python not found. Install Python 3.11+ and retry."
}

if (-not (Test-Path (Join-Path $CloneDir "proxy\tg_ws_proxy.py"))) {
    if (Test-Path $CloneDir) {
        Remove-Item $CloneDir -Recurse -Force
    }

    $archiveTag = $Tag.TrimStart('v')
    $zipPath = Join-Path $env:TEMP "tg-ws-proxy-$archiveTag.zip"
    $zipUrl = "https://github.com/Flowseal/tg-ws-proxy/archive/refs/tags/$Tag.zip"

    Write-Host "Downloading $zipUrl ..."
    Invoke-WebRequest -Uri $zipUrl -OutFile $zipPath -UseBasicParsing

    $extractRoot = Join-Path $env:TEMP "tg-ws-proxy-extract"
    if (Test-Path $extractRoot) {
        Remove-Item $extractRoot -Recurse -Force
    }
    Expand-Archive -Path $zipPath -DestinationPath $extractRoot -Force

    $extracted = Get-ChildItem $extractRoot -Directory | Select-Object -First 1
    if (-not $extracted) {
        throw "Archive extract failed: $zipPath"
    }

    Move-Item $extracted.FullName $CloneDir
    Remove-Item $extractRoot -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item $zipPath -Force -ErrorAction SilentlyContinue
}

Push-Location $CloneDir
try {
    & $Python -m pip install --upgrade pip setuptools wheel | Out-Null
    & $Python -m pip install . "pyinstaller>=6.15" | Out-Null
}
finally {
    Pop-Location
}

$env:TG_WS_PROXY_SRC = $CloneDir
$env:TG_WS_PROXY_ENGINE_NAME = $EngineBase

Push-Location $CloneDir
try {
    & $Python -m PyInstaller $SpecPath --noconfirm --distpath dist --workpath (Join-Path $env:TEMP "tg-ws-proxy-pyinstaller")
}
finally {
    Pop-Location
}

$BuiltExe = Join-Path $CloneDir "dist\$EngineBase.exe"
if (-not (Test-Path $BuiltExe)) {
    throw "Build failed: $BuiltExe not found"
}

New-Item -ItemType Directory -Force -Path $BundledDir | Out-Null
Copy-Item $BuiltExe $OutputPath -Force

$releaseOut = Join-Path $Root "OwnZapret.App\bin\Release\net8.0-windows\bundled\tg-ws-proxy"
$debugOut = Join-Path $Root "OwnZapret.App\bin\Debug\net8.0-windows\bundled\tg-ws-proxy"
foreach ($dir in @($releaseOut, $debugOut)) {
    if (Test-Path (Split-Path $dir -Parent)) {
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        Copy-Item $BuiltExe (Join-Path $dir $EngineName) -Force
    }
}

Write-Host "Built headless engine: $OutputPath"
