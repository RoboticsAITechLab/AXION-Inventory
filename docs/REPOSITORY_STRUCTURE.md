# Repository Structure (Phase 0)

AXION Inventory uses the **dual Modular Monolith** layout established in [PROJECT_STRUCTURE.md](./architecture/PROJECT_STRUCTURE.md). No duplicate `apps/` or `crates/` trees were created.

```text
AXION-Inventory/
├── .github/workflows/ci.yml      # GitHub Actions CI (Rust core + .NET 10 desktop)
├── .editorconfig                 # Shared formatting rules (C#, Rust, XAML, PowerShell)
├── .gitattributes                # Line-ending rules (LF default, CRLF for .ps1)
├── .gitignore                    # Excludes build outputs, SQLite DBs, secrets, certs
├── global.json                   # Pins .NET 10 LTS SDK (10.0.404)
├── README.md                     # Project overview and quickstart
├── core/                         # Rust workspace (embedded engine -> axion_core.dll)
│   ├── Cargo.toml                # Workspace manifest & strict lint policy
│   ├── rustfmt.toml              # Rust formatting configuration
│   └── crates/
│       ├── axion-domain/         # Active (Phase 0): core constants & ABI version
│       ├── axion-ffi/            # Active (Phase 0): cdylib exporting axion_abi_version()
│       ├── axion-storage/        # Reserved for Phase 1 (SQLite owner)
│       └── axion-sync-client/    # Reserved for Phase 4 (optional sync)
├── desktop/                      # .NET 10 LTS WPF solution
│   ├── Directory.Build.props     # Nullable, LangVersion, TreatWarningsAsErrors
│   ├── Axion.Inventory.slnx      # Solution file
│   ├── Axion.Interop/            # Active (Phase 0): internal P/Invoke + public facade
│   ├── Axion.Services/           # Active (Phase 0): CoreRuntimeInfo wrapper
│   └── Axion.Desktop/            # Active (Phase 0): minimal WPF foundation shell
├── cloud/crates/                 # Reserved for Phase 4 (axion-cloud-api, axion-cloud-store)
├── shared/contracts/             # Reserved for versioned FFI/API schemas
├── tests/                        # Reserved for expanding desktop/core/cloud/e2e suites
├── scripts/                      # Windows PowerShell validation & build scripts
│   ├── doctor.ps1                # Environment diagnostics
│   ├── validate-rust.ps1         # fmt, clippy, build, test
│   ├── validate-dotnet.ps1       # format check, build
│   └── build-all.ps1             # Complete dev build
├── infra/                        # Reserved for CI/installer/docker definitions
└── docs/                         # Architecture, database, security, licensing, guides
```

## Phase 0 Boundary Rules

- `axion-storage`, `axion-sync-client`, and `cloud/` intentionally have **no placeholder `.rs` files** or unused dependencies (`rusqlite`, `axum`, `sqlx`).
- Desktop (`Axion.Desktop`, `Axion.Services`, `Axion.Interop`) has **zero SQLite access** and **zero business logic**.
- Dependency direction: `Axion.Desktop → Axion.Services → Axion.Interop → axion_core.dll (axion-ffi → axion-domain)`.
