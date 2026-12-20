# AXION Inventory — Rust Workspace Validation
param(
    [switch]$Release
)

$ErrorActionPreference = "Stop"
$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$manifestPath = Join-Path $repoRoot "core\Cargo.toml"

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

Invoke-Step -Label "Rust formatting check (cargo fmt)" -Command {
    cargo fmt --manifest-path $manifestPath --all -- --check
}

Invoke-Step -Label "Rust static analysis (cargo clippy)" -Command {
    cargo clippy --manifest-path $manifestPath --workspace --all-targets -- -D warnings
}

if ($Release) {
    Invoke-Step -Label "Rust build (release)" -Command {
        cargo build --manifest-path $manifestPath --workspace --release
    }
} else {
    Invoke-Step -Label "Rust build (debug)" -Command {
        cargo build --manifest-path $manifestPath --workspace
    }
}

Invoke-Step -Label "Rust unit tests (cargo test)" -Command {
    cargo test --manifest-path $manifestPath --workspace
}

Write-Host "`nRust workspace validation passed." -ForegroundColor Green
exit 0
