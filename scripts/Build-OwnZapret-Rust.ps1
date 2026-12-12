param([switch]$SkipBuild, [switch]$SkipTelegram, [ValidatePattern('^(-[A-Za-z0-9]+)*$')][string]$OutputSuffix = '-UI')
$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path $PSScriptRoot -Parent
$NativeRoot = Join-Path $ProjectRoot 'native'
$Target = 'x86_64-pc-windows-msvc'
$Name = if ($SkipTelegram) { 'OwnZapret-Rust-Lite' } else { 'OwnZapret-Rust' }
$Name += $OutputSuffix
$DistRoot = Join-Path $ProjectRoot 'dist'
$Output = Join-Path $DistRoot $Name
$BuiltExe = Join-Path $NativeRoot "target\$Target\release\ownzapret.exe"
if (-not $SkipBuild) {
    $PreviousFlags = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
    try {
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
        & cargo build --manifest-path (Join-Path $NativeRoot 'Cargo.toml') --locked --release --target $Target
        if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed.' }
    } finally { $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $PreviousFlags }
}
if (-not (Test-Path -LiteralPath $BuiltExe)) { throw "Missing executable: $BuiltExe" }
$OutputExe = Join-Path $Output 'ownzapret.exe'
$RunningOutput = Get-Process -Name ownzapret -ErrorAction SilentlyContinue | Where-Object { $_.Path -and [IO.Path]::GetFullPath($_.Path) -eq [IO.Path]::GetFullPath($OutputExe) }
if ($RunningOutput) { throw "The output application is running. Close it or use -OutputSuffix to package separately: $OutputExe" }
if (Test-Path -LiteralPath $Output) {
    # Only remove the exact named output folder, after checking its resolved location.
    $ResolvedOutput = (Resolve-Path -LiteralPath $Output).Path
    $ExpectedOutput = [IO.Path]::GetFullPath((Join-Path $DistRoot $Name))
    if ($ResolvedOutput -ne $ExpectedOutput -or (Split-Path $ResolvedOutput -Parent) -ne [IO.Path]::GetFullPath($DistRoot)) { throw 'Unexpected output directory.' }
    Remove-Item -LiteralPath $ResolvedOutput -Recurse -Force
}
New-Item -ItemType Directory -Path $Output -Force | Out-Null
Copy-Item -LiteralPath $BuiltExe -Destination (Join-Path $Output 'ownzapret.exe')
Copy-Item -LiteralPath (Join-Path $ProjectRoot 'flowseal') -Destination $Output -Recurse
# Retain the usable ipset backup: bootstrap replaces the vendor placeholder with it.
$ServiceBat = Join-Path $Output 'flowseal\service.bat'
if (Test-Path -LiteralPath $ServiceBat) { Remove-Item -LiteralPath $ServiceBat }
$Assets = Join-Path $Output 'Assets'
New-Item -ItemType Directory -Path $Assets -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $NativeRoot 'assets\icon.ico') -Destination (Join-Path $Assets 'app.ico')
if (-not $SkipTelegram) {
    $Engine = Join-Path $ProjectRoot 'bundled\tg-ws-proxy\TgWsProxy_engine_windows.exe'
    if (-not (Test-Path -LiteralPath $Engine)) { throw 'Build the headless Telegram engine first.' }
    $EngineOutput = Join-Path $Output 'bundled\tg-ws-proxy'
    New-Item -ItemType Directory -Path $EngineOutput -Force | Out-Null
    Copy-Item -LiteralPath $Engine -Destination $EngineOutput
}
Copy-Item -LiteralPath (Join-Path $NativeRoot 'README.md') -Destination (Join-Path $Output 'README.md')
# Include license files provided by Cargo dependencies without shipping source/build artifacts.
$Licenses = Join-Path $Output 'licenses'
New-Item -ItemType Directory -Path $Licenses -Force | Out-Null
$MetadataText = & cargo metadata --manifest-path (Join-Path $NativeRoot 'Cargo.toml') --locked --filter-platform $Target --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed.' }
$Metadata = $MetadataText | ConvertFrom-Json
foreach ($Package in $Metadata.packages) {
    $PackageDir = Split-Path $Package.manifest_path -Parent
    $Files = Get-ChildItem -LiteralPath $PackageDir -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE)'
    if ($Files) {
        $LicenseOutput = Join-Path $Licenses "$($Package.name)-$($Package.version)"
        New-Item -ItemType Directory -Path $LicenseOutput -Force | Out-Null
        $Files | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $LicenseOutput }
    }
}
$ProxyLicense = Join-Path $ProjectRoot 'packaging\tg-ws-proxy\LICENSE'
if ((-not $SkipTelegram) -and (Test-Path -LiteralPath $ProxyLicense)) { Copy-Item -LiteralPath $ProxyLicense -Destination (Join-Path $Licenses 'tg-ws-proxy-LICENSE') }
$Zip = Join-Path $DistRoot "$Name.zip"
# Cargo registry files can carry pre-1980 timestamps, outside ZIP's range.
Get-ChildItem -LiteralPath $Output -Recurse -File | Where-Object { $_.LastWriteTime.Year -lt 1980 -or $_.LastWriteTime.Year -gt 2107 } | ForEach-Object { $_.LastWriteTime = [datetime]'2000-01-01' }
Compress-Archive -LiteralPath $Output -DestinationPath $Zip -Force -CompressionLevel Optimal
$Bytes = (Get-ChildItem -LiteralPath $Output -Recurse -File | Measure-Object Length -Sum).Sum
[pscustomobject]@{ Folder=$Output; ExeMB=[math]::Round((Get-Item -LiteralPath (Join-Path $Output 'ownzapret.exe')).Length/1MB,2); InstalledMB=[math]::Round($Bytes/1MB,2); ZipMB=[math]::Round((Get-Item -LiteralPath $Zip).Length/1MB,2) } | Format-List
