$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path $PSScriptRoot -Parent
$NativeRoot = Join-Path $ProjectRoot 'native'
$Exe = Join-Path $ProjectRoot 'dist\OwnZapret-Rust-UI\ownzapret.exe'

# Пересобираем поставку не только когда exe отсутствует, но и когда исходники
# (включая иконку) новее собранного файла — иначе запускается устаревшая сборка.
$Stale = -not (Test-Path -LiteralPath $Exe)
if (-not $Stale) {
    $Built = (Get-Item -LiteralPath $Exe).LastWriteTimeUtc
    $Inputs = @()
    foreach ($path in @('src', 'tests', 'assets')) {
        $dir = Join-Path $NativeRoot $path
        if (Test-Path -LiteralPath $dir) {
            $Inputs += Get-ChildItem -LiteralPath $dir -Recurse -File |
                Where-Object { $_.Extension -in '.rs', '.toml', '.ico', '.png' }
        }
    }
    foreach ($file in @('Cargo.toml', 'Cargo.lock', 'build.rs')) {
        $full = Join-Path $NativeRoot $file
        if (Test-Path -LiteralPath $full) { $Inputs += Get-Item -LiteralPath $full }
    }
    $Stale = $null -ne ($Inputs | Where-Object { $_.LastWriteTimeUtc -gt $Built } | Select-Object -First 1)
}

$Running = Get-Process -Name ownzapret -ErrorAction SilentlyContinue
if ($Stale -and -not $Running) {
    & (Join-Path $PSScriptRoot 'Build-OwnZapret-Rust.ps1') -OutputSuffix '-UI'
}
if (-not (Test-Path -LiteralPath $Exe)) { throw 'Rust executable was not built.' }
Start-Process -FilePath $Exe -WorkingDirectory (Split-Path $Exe -Parent) -WindowStyle Hidden
