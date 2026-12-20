# Project Structure

This repository is organized as a **monorepo** housing the Windows desktop shell, the Rust core engine, the optional Rust cloud API, shared contracts, test suites, and infrastructure definitions.

Every directory exists for a specific, active ownership boundary—no empty placeholder abstractions or duplicate layers are created.

## Repository Tree

```text
AXION-Inventory/
├── README.md
├── docs/
│   ├── architecture/
│   │   ├── SYSTEM_ARCHITECTURE.md       # Overall architecture, diagrams, data flows
│   │   ├── ARCHITECTURE_DECISIONS.md    # ADR log + unresolved decisions
│   │   ├── PROJECT_STRUCTURE.md         # This document
│   │   └── TECHNOLOGY_EVALUATION.md     # Research findings & alternatives with citations
│   ├── database/
│   │   └── DATABASE_DESIGN.md           # Conceptual schema, ledger, migrations, indexing
│   ├── security/
│   │   └── SECURITY_ARCHITECTURE.md     # Threat model, DPAPI, auth, RLS, backups
│   ├── sync/
│   │   └── SYNC_ARCHITECTURE.md         # Outbox, cursors, idempotency, conflict resolution
│   ├── testing/
│   │   └── TEST_STRATEGY.md             # Test pyramid & quality gates
│   └── roadmap/
│       └── DEVELOPMENT_ROADMAP.md       # Phased delivery & release plan
│
├── desktop/                             # .NET 10 LTS Solution (Windows Desktop)
│   ├── Axion.Desktop/                   # WPF UI: Views (XAML), ViewModels, Navigation, DI Host
│   ├── Axion.Interop/                   # C# SafeHandle, LibraryImport/csbindgen, Error Mapping
│   └── Axion.Services/                  # Background sync worker, backups, printing, DPAPI, logging
│
├── core/                                # Rust Workspace (Embedded Core Engine -> axion_core.dll)
│   └── crates/
│       ├── axion-domain/                # Pure domain models, value objects, ledger invariants
│       ├── axion-storage/               # Sole SQLite owner (WAL, migrations, outbox, queries)
│       ├── axion-sync-client/           # Outbox batching, HTTPS sync client, delta application
│       └── axion-ffi/                   # cdylib C ABI exports, catch_unwind, handle lifecycle
│
├── cloud/                               # Rust Workspace (Optional Paid Cloud Platform)
│   └── crates/
│       ├── axion-cloud-api/             # Axum + Tokio HTTP server, auth, middleware, routers
│       └── axion-cloud-store/           # PostgreSQL + SQLx, RLS tenant context, cloud migrations
│
├── shared/
│   └── contracts/                       # Versioned FFI/API schemas & OpenAPI specifications
│
├── tests/
│   ├── desktop/                         # xUnit tests for ViewModels, Axion.Services, Interop
│   ├── core/                            # Rust tests for domain invariants, SQLite, FFI safety
│   ├── cloud/                           # Rust tests for Axum routes, auth, PostgreSQL RLS
│   └── e2e/                             # End-to-end offline-first sync & workflow scenarios
│
└── infra/
    ├── ci/                              # CI/CD workflow definitions (GitHub Actions)
    ├── installer/                       # Windows packaging, signing & auto-update manifests
    └── docker/                          # Local PostgreSQL & cloud container definitions
```

## Ownership & Boundary Matrix

| Directory | Runtime / Language | Primary Owner / Responsibility | Build Output |
|---|---|---|---|
| `desktop/Axion.Desktop/` | C# / .NET 10 / WPF | UI rendering, XAML views, MVVM state, keyboard/barcode UX, app startup | `Axion.Desktop.exe` |
| `desktop/Axion.Services/` | C# / .NET 10 | OS integrations (DPAPI, printing, files), background timers, logging | `Axion.Services.dll` |
| `desktop/Axion.Interop/` | C# / .NET 10 | Safe P/Invoke boundary, native lifetime (`SafeHandle`), DTO/error marshaling | `Axion.Interop.dll` |
| `core/crates/axion-domain/` | Rust (pure) | Money/Qty math, UUIDv7, validation, ledger rules, feature use cases | `rlib` (shared conceptually with cloud) |
| `core/crates/axion-storage/` | Rust | SQLite WAL lifecycle, migrations, `BEGIN IMMEDIATE`, outbox, backups | `rlib` |
| `core/crates/axion-sync-client/` | Rust | Sync protocol client, cursor state, retry/backoff, remote delta apply | `rlib` |
| `core/crates/axion-ffi/` | Rust | Narrow `extern "C"` ABI surface, panic isolation, buffer free routines | `axion_core.dll` (`cdylib`) |
| `cloud/crates/axion-cloud-api/` | Rust (Tokio/Axum) | Cloud HTTP endpoints, JWT/device auth, rate limiting, sync ingestion | `axion-cloud-api` binary |
| `cloud/crates/axion-cloud-store/` | Rust (SQLx/Postgres) | Cloud PostgreSQL schema, RLS enforcement, idempotency, global ledger | `rlib` |
| `shared/contracts/` | JSON Schema / OpenAPI | Single source of truth for versioned FFI envelopes and cloud HTTP payloads | Documentation / codegen inputs |
| `tests/` | xUnit / `cargo test` | Automated verification at unit, integration, contract, and E2E tiers | CI test reports |
| `infra/` | YAML / Dockerfile / scripts | Reproducible builds, code signing, installer generation, local dev Postgres | Release artifacts |

## Internal Feature Organization Convention

Inside `axion-domain`, `axion-storage`, `Axion.Desktop`, and `axion-cloud-api`, organize code by **business feature** rather than generic technical buckets:

```text
core/crates/axion-domain/src/
├── money.rs            # Shared exact integer Money value object
├── quantity.rs         # Shared fixed-point Quantity value object
├── catalog/            # Products, categories, SKUs, tax profiles
├── parties/            # Customers, suppliers
├── inventory/          # Stock movements, on-hand calculations, adjustments
├── sales/              # Invoices, line items, discounts, finalization invariants
├── purchases/          # Supplier purchases, goods receipt, cost basis
├── payments/           # Payments, split tenders, balances
├── returns/            # Returns, restocking, refunds
├── settings/           # Business configuration, invoice sequences
├── users/              # Local operators, role/permission checks
└── audit/              # Immutable audit event types
```

*(Note: Source files above are documented as future layout conventions; they are not created during the architecture foundation phase.)*

## Why This Structure Scales Without Premature Microservices

- **Clear compiler-enforced boundaries:** Rust crate boundaries and .NET project references make invalid dependencies fail at compile time rather than relying on documentation alone.
- **Zero duplicate `core/` / `cloud/` repos:** Keeping `core/` and `cloud/` in one monorepo lets `axion-cloud-api` directly depend on `axion-domain` without publishing private packages or letting invariants drift between desktop and cloud.
- **Clean growth path:** Future capabilities (e.g., `axion-reports` for heavy PDF/export generation, or a dedicated cloud background worker crate) can be added as new crates inside `core/crates/` or `cloud/crates/` without restructuring existing code.
