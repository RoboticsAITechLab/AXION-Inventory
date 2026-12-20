# Development Setup

This guide covers the prerequisites and first-time setup for **AXION Inventory** on **Windows 10/11 x64**.

## Required Prerequisites

| Tool | Expected Version | Notes |
|---|---|---|
| **Windows** | Windows 10/11 x64 | Primary target OS |
| **Git** | 2.40+ | Source control |
| **Rust (`rustup`, `rustc`, `cargo`)** | Stable (`x86_64-pc-windows-msvc`) | Must include `clippy` and `rustfmt` components |
| **.NET SDK** | **.NET 10 LTS** (`10.0.404` pinned in `global.json`) | Uses `rollForward: "latestFeature"` |
| **Visual Studio / Build Tools** | MSVC C++ Build Tools | Required by Rust MSVC target linker |

No Docker, Node.js, Electron, or cloud credentials are required for Phase 0 local development.

## Verify Your Environment

Run the environment diagnostics script from the repository root in PowerShell:

```powershell
.\scripts\doctor.ps1
```

If `clippy` or `rustfmt` are missing, install them with:

```powershell
rustup component add clippy rustfmt
```

## SDK Pinning

The repository root contains [global.json](../global.json), pinning the .NET SDK to `10.0.404` (`latestFeature` roll-forward). Even if .NET 11 or other SDKs are installed globally, `dotnet` commands inside this repository resolve to **.NET 10 LTS**.

## Security & Secrets Hygiene

- Never commit `.env`, `.pfx`, `.pem`, `.key`, `.lic`, or real SQLite `.db` files.
- All Phase 0 builds and CI checks run without any signing certificates, license keys, or cloud credentials.
