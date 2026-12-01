<#
    publish.ps1 — Release Publish script for ZView (Pure Rust)
    Builds optimized release binary and packages portable distribution archive.
#>
[CmdletBinding()]
param(
    [string]$Runtime = 'win-x64',
    [string]$Version = 'v0.1.0',
    [ValidateSet('Full', 'Modular')]
    [string]$Mode = 'Full'
)

$ErrorActionPreference = 'Stop'
$Root = $PSScriptRoot
$Dist = Join-Path $Root "publish"
$OutApp = Join-Path $Dist "zview"
$OutRelease = Join-Path $Dist "release"

# Clean up running instances to prevent file-locking during packaging
Get-Process -Name zview -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

if ($Mode -eq 'Modular') {
    Write-Host ">>> Building ZView Core + ZEXT Pro Codec Extension ($Runtime)..." -ForegroundColor Cyan
    cargo build --release --no-default-features --manifest-path (Join-Path $Root "Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "cargo build Core failed with exit code $LASTEXITCODE" }

    $ZeroRustToml = Join-Path (Split-Path (Split-Path $Root -Parent) -Parent) "ZeroRust\Cargo.toml"
    cargo build --release --manifest-path $ZeroRustToml -p zero-ext-codecs
    if ($LASTEXITCODE -ne 0) { throw "cargo build zero-ext-codecs failed with exit code $LASTEXITCODE" }
} else {
    Write-Host ">>> Building ZView Full Static Release ($Runtime)..." -ForegroundColor Cyan
    cargo build --release --manifest-path (Join-Path $Root "Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }
}

$BuiltExe = Join-Path $Root "target\release\zview.exe"
if (!(Test-Path $BuiltExe)) { throw "Expected binary not found: $BuiltExe" }

if (Test-Path $OutApp) { Remove-Item $OutApp -Recurse -Force }
New-Item -ItemType Directory -Path $OutApp -Force | Out-Null
Copy-Item $BuiltExe (Join-Path $OutApp "zview.exe") -Force

$AssetsDir = Join-Path $Root "assets"
if (Test-Path $AssetsDir) {
    Copy-Item $AssetsDir (Join-Path $OutApp "assets") -Recurse -Force
}

if ($Mode -eq 'Modular') {
    $ZeroRustRoot = Join-Path (Split-Path (Split-Path $Root -Parent) -Parent) "ZeroRust"
    $PkgDir = Join-Path $OutApp "extensions\zext.codec.pro"
    $BinDir = Join-Path $PkgDir "bin\$Runtime"
    New-Item -ItemType Directory -Path $BinDir -Force | Out-Null
    Copy-Item (Join-Path $ZeroRustRoot "crates\media\zero-ext-codecs\manifest.json") (Join-Path $PkgDir "manifest.json") -Force
    Copy-Item (Join-Path $ZeroRustRoot "target\release\zext_codec_pro.dll") (Join-Path $BinDir "zext_codec_pro.dll") -Force
}

if (!(Test-Path $OutRelease)) { New-Item -ItemType Directory -Path $OutRelease -Force | Out-Null }
$Suffix = if ($Mode -eq 'Modular') { "-modular" } else { "" }
$ZipName = "ZView-$Version-$Runtime$Suffix.zip"
$ZipPath = Join-Path $OutRelease $ZipName
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }

Write-Host ">>> Packaging Release: $ZipPath..." -ForegroundColor Cyan
$ArchiveItems = @("$OutApp\zview.exe")
if (Test-Path "$OutApp\assets") { $ArchiveItems += "$OutApp\assets" }
if (Test-Path "$OutApp\extensions") { $ArchiveItems += "$OutApp\extensions" }
Compress-Archive -Path $ArchiveItems -DestinationPath $ZipPath -Force

Write-Host "  ZView binary generated at: $OutApp\zview.exe" -ForegroundColor Green
Write-Host "  Release package generated: $ZipPath" -ForegroundColor Green
Write-Host ">>> ZView publish ($Mode) completed successfully!" -ForegroundColor Green
