# AXION Inventory — Complete Development Build
param(
    [ValidateSet("Debug", "Release")]
    [string]$Configuration = "Debug"
)

$ErrorActionPreference = "Stop"
$rustScript = Join-Path $PSScriptRoot "validate-rust.ps1"
$dotnetScript = Join-Path $PSScriptRoot "validate-dotnet.ps1"

Write-Host "=== AXION Inventory Complete Build ($Configuration) ===" -ForegroundColor Cyan

if ($Configuration -eq "Release") {
    & $rustScript -Release
} else {
    & $rustScript
}
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

& $dotnetScript -Configuration $Configuration
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

Write-Host "`nComplete AXION Inventory Phase 0 build succeeded." -ForegroundColor Green
exit 0
