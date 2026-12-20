# AXION Inventory — Environment Diagnostics
$ErrorActionPreference = "Stop"

$hasError = $false

function Test-Tool {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string[]]$VersionArgs
    )
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if (-not $cmd) {
        Write-Host "[MISSING] $Name was not found on PATH." -ForegroundColor Red
        $script:hasError = $true
        return
    }
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $output = & $Name @VersionArgs 2>&1
    $exitCode = $LASTEXITCODE
    $ErrorActionPreference = $prevPref
    if ($exitCode -ne 0) {
        Write-Host "[ERROR]   $Name failed to execute: $output" -ForegroundColor Red
        $script:hasError = $true
        return
    }
    Write-Host "[OK]      $Name -> $($output | Select-Object -First 1)" -ForegroundColor Green
}

Write-Host "=== AXION Inventory Environment Diagnostics ===" -ForegroundColor Cyan
Test-Tool -Name "git" -VersionArgs @("--version")
Test-Tool -Name "rustc" -VersionArgs @("--version")
Test-Tool -Name "cargo" -VersionArgs @("--version")
Test-Tool -Name "rustup" -VersionArgs @("--version")
Test-Tool -Name "dotnet" -VersionArgs @("--version")

if (Get-Command dotnet -ErrorAction SilentlyContinue) {
    Write-Host "`nInstalled .NET SDKs:" -ForegroundColor Cyan
    dotnet --list-sdks
}

if (Get-Command rustup -ErrorAction SilentlyContinue) {
    Write-Host "`nInstalled Rust components:" -ForegroundColor Cyan
    $components = rustup component list --installed
    $components | ForEach-Object { Write-Host "  $_" }
    if (-not ($components -match "clippy")) {
        Write-Host "[MISSING] rustup component 'clippy' is not installed. Run: rustup component add clippy" -ForegroundColor Red
        $hasError = $true
    }
    if (-not ($components -match "rustfmt")) {
        Write-Host "[MISSING] rustup component 'rustfmt' is not installed. Run: rustup component add rustfmt" -ForegroundColor Red
        $hasError = $true
    }
}

if ($hasError) {
    Write-Host "`nDiagnostics failed: install missing prerequisites above." -ForegroundColor Red
    exit 1
}

Write-Host "`nAll Phase 0 prerequisites are available." -ForegroundColor Green
exit 0
