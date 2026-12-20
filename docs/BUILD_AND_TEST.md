# Build and Test Guide

All commands below run from the repository root (`D:\AXION-Inventory`) in Windows PowerShell.

## Quick Commands

| Task | Command |
|---|---|
| Environment diagnostics | `.\scripts\doctor.ps1` |
| Validate Rust core (fmt, clippy, build, test) | `.\scripts\validate-rust.ps1` |
| Validate Rust core (release) | `.\scripts\validate-rust.ps1 -Release` |
| Validate .NET 10 solution (format, build) | `.\scripts\validate-dotnet.ps1` |
| Validate .NET 10 solution (release) | `.\scripts\validate-dotnet.ps1 -Configuration Release` |
| Complete Phase 0 build (Debug) | `.\scripts\build-all.ps1` |
| Complete Phase 0 build (Release) | `.\scripts\build-all.ps1 -Configuration Release` |

## Continuous Integration

GitHub Actions workflow is defined in [.github/workflows/ci.yml](../.github/workflows/ci.yml):
- Triggers on pushes and pull requests to `main` and `develop`.
- Uses least-privilege `permissions: contents: read`.
- Runs two jobs on `windows-latest`:
  1. `rust-core`: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo build --workspace`, `cargo test --workspace`.
  2. `dotnet-desktop`: `dotnet build desktop/Axion.Inventory.slnx --configuration Release --nologo`.
- Requires **no** production secrets, signing certificates, license keys, or cloud credentials.
