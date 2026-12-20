# AXION Inventory — .NET Solution Validation
param(
    [ValidateSet("Debug", "Release")]
    [string]$Configuration = "Debug"
)

$ErrorActionPreference = "Stop"
$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$solutionPath = Join-Path $repoRoot "desktop\Axion.Inventory.slnx"

function Invoke-Step {
    param(
        [Parameter(Mandatory = $true)][string]$Label,
        [Parameter(Mandatory = $true)][scriptblock]$Command
    )
    Write-Host "`n=== $Label ===" -ForegroundColor Cyan
    & $Command
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[FAILED] $Label (exit code $LASTEXITCODE)" -ForegroundColor Red
        exit $LASTEXITCODE
    }
}

Invoke-Step -Label ".NET SDK version check" -Command {
    dotnet --version
}

Invoke-Step -Label ".NET format check" -Command {
    dotnet format $solutionPath --verify-no-changes --no-restore
}

Invoke-Step -Label ".NET build ($Configuration)" -Command {
    dotnet build $solutionPath --configuration $Configuration --nologo
}

Write-Host "`n.NET solution validation passed." -ForegroundColor Green
exit 0
