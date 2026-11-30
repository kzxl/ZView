<#
    publish.ps1 — Release Publish script for ZView (Pure Rust)
    Builds optimized release binary and packages portable distribution archive.
#>
[CmdletBinding()]
param(
    [string]$Runtime = 'win-x64',
    [string]$Version = 'v0.1.0'
)

$ErrorActionPreference = 'Stop'
$Root = $PSScriptRoot
$Dist = Join-Path $Root "publish"
$OutApp = Join-Path $Dist "zview"
$OutRelease = Join-Path $Dist "release"

# Clean up running instances to prevent file-locking during packaging
Get-Process -Name zview -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Write-Host ">>> Building ZView (Pure Rust Release)..." -ForegroundColor Cyan
cargo build --release --manifest-path (Join-Path $Root "Cargo.toml")
if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }

$BuiltExe = Join-Path $Root "target\release\zview.exe"
if (!(Test-Path $BuiltExe)) { throw "Expected binary not found: $BuiltExe" }

if (!(Test-Path $OutApp)) { New-Item -ItemType Directory -Path $OutApp -Force | Out-Null }
Copy-Item $BuiltExe (Join-Path $OutApp "zview.exe") -Force

$AssetsDir = Join-Path $Root "assets"
if (Test-Path $AssetsDir) {
    Copy-Item $AssetsDir (Join-Path $OutApp "assets") -Recurse -Force
}

if (!(Test-Path $OutRelease)) { New-Item -ItemType Directory -Path $OutRelease -Force | Out-Null }
$ZipName = "ZView-$Version-$Runtime.zip"
$ZipPath = Join-Path $OutRelease $ZipName
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }

Write-Host ">>> Packaging Release: $ZipPath..." -ForegroundColor Cyan
$ArchiveItems = @("$OutApp\zview.exe")
if (Test-Path "$OutApp\assets") { $ArchiveItems += "$OutApp\assets" }
Compress-Archive -Path $ArchiveItems -DestinationPath $ZipPath -Force

Write-Host "  ✔ ZView binary generated at: $OutApp\zview.exe" -ForegroundColor Green
Write-Host "  ✔ Release package generated: $ZipPath" -ForegroundColor Green
Write-Host ">>> ZView publish completed successfully!" -ForegroundColor Green
