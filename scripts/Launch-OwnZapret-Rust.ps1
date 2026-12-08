$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path $PSScriptRoot -Parent
$Exe = Join-Path $ProjectRoot 'dist\OwnZapret-Rust-UI\ownzapret.exe'
if (-not (Test-Path -LiteralPath $Exe)) {
    & (Join-Path $PSScriptRoot 'Build-OwnZapret-Rust.ps1') -OutputSuffix '-UI'
    if (-not (Test-Path -LiteralPath $Exe)) { throw 'Rust executable was not built.' }
}
Start-Process -FilePath $Exe -WorkingDirectory (Split-Path $Exe -Parent) -WindowStyle Hidden
