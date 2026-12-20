# AXION Inventory

**AXION Inventory** is a commercial, local-first, offline-first Windows desktop application for inventory management, billing, and small-business operations—built for retailers, wholesalers, and independent merchants.

> **Project Status:** Phase 0 engineering foundation complete (minimal Rust workspace + .NET 10 WPF shell + build/validation scripts + CI workflow). No business features, SQLite schemas, or migrations have been implemented yet.

## Quickstart (Phase 0)

```powershell
.\scripts\doctor.ps1          # Verify Git, Rust, Clippy, rustfmt, .NET 10 LTS
.\scripts\validate-rust.ps1   # fmt, clippy (-D warnings), build, test
.\scripts\validate-dotnet.ps1 # format check, build (0 warnings)
.\scripts\build-all.ps1       # Full Phase 0 build
```

See [Development Setup](./docs/DEVELOPMENT_SETUP.md), [Repository Structure](./docs/REPOSITORY_STRUCTURE.md), [Coding Standards](./docs/CODING_STANDARDS.md), [Build and Test](./docs/BUILD_AND_TEST.md), and [Phase 0 Completion Report](./docs/PHASE_0_COMPLETION_REPORT.md).

## Core Product Principles

- **Local-first & offline-first:** Every business operation (catalog, stock movements, sales, billing, purchases, returns, reporting) runs entirely against the local SQLite database with zero dependency on network availability.
- **Ledger-grade data integrity:** Financial amounts use exact minor-unit integers, quantities use fixed-point scaled integers, and finalized financial/stock records are append-only immutable entries.
- **Optional cloud subscription:** Cloud backup, synchronization, and multi-device access are strictly opt-in. Unsubscribed or offline installations operate indefinitely with full local capability.
- **Commercial maintainability:** Modular monoliths on both desktop and cloud keep deployment, testing, and debugging lean—no premature microservices.
- **Distribution:** Packaged for commercial Windows desktop distribution via Etsy (see [Unresolved Decisions](./docs/architecture/ARCHITECTURE_DECISIONS.md#unresolved-decisions) for licensing and installer selection).

## Technology Stack (Approved Baseline)

| Layer | Technology | Role |
|---|---|---|
| Desktop UI | **C# / .NET 10 LTS + WPF** | Native Windows UI using MVVM (`CommunityToolkit.Mvvm`) |
| Desktop Host & Services | **.NET 10 LTS** | Dependency injection, background sync/backup scheduling, printing, OS integration |
| Native Interop | **C ABI (`extern "C"`) + `[LibraryImport]` / `csbindgen`** | Safe, versioned boundary between C# and Rust |
| Core Engine | **Rust** (`axion-domain`, `axion-storage`, `axion-sync-client`, `axion-ffi`) | Deterministic business rules, ledger invariants, sole local SQLite owner, sync packaging |
| Local Database | **SQLite** (WAL mode, `STRICT` tables, `foreign_keys = ON`) | Primary local source of truth and transactional outbox |
| Cloud API (Optional) | **Rust + Axum + Tokio** | Multi-tenant REST/sync ingestion API with minimal hosting footprint |
| Cloud Database (Optional) | **PostgreSQL** (with Row-Level Security) | Durable cloud backup, global ledger store, tenant-isolated sync |

## Documentation Index

### Architecture
- [System Architecture](./docs/architecture/SYSTEM_ARCHITECTURE.md) — High-level diagram, layer boundaries, dependency rules, data flows, background jobs, logging, error handling.
- [Architecture Decision Records (ADRs)](./docs/architecture/ARCHITECTURE_DECISIONS.md) — Formal ADR log and explicit unresolved architectural decisions.
- [Project Structure](./docs/architecture/PROJECT_STRUCTURE.md) — Repository layout, crate/project ownership, and future growth path.
- [Technology Evaluation](./docs/architecture/TECHNOLOGY_EVALUATION.md) — Evidence-based evaluation of each chosen technology, alternatives, and citations.

### Data, Security, Licensing & Sync
- [Database Design](./docs/database/DATABASE_DESIGN.md) — Conceptual domain schema, integer money/quantity rules, immutable ledger, SQLite/PostgreSQL strategy, migrations, indexing.
- [Security Architecture](./docs/security/SECURITY_ARCHITECTURE.md) — Threat model, Windows DPAPI/Credential Manager, auth & device management, tenant isolation (RLS), backup/recovery.
- [Licensing Architecture](./docs/security/LICENSING_ARCHITECTURE.md) — Proposed perpetual Professional licensing (max 2 PCs), manual + future Etsy API verification, Ed25519 offline tokens, and independent cloud expiry / 30-day grace policy.
- [Windows Trust & Code Signing](./docs/security/WINDOWS_TRUST_AND_SIGNING.md) — DigiCert/Sectigo/GlobalSign India OV comparison, CA-approved hardware token → Cloud HSM path, SmartScreen/Defender false positives, and signed update rollback.
- [Synchronization Architecture](./docs/sync/SYNC_ARCHITECTURE.md) — Transactional outbox, UUIDv7 ordering, idempotency, incremental cursor sync, conflict resolution for inventory & finances.

### Quality & Delivery
- [Test Strategy](./docs/testing/TEST_STRATEGY.md) — Test pyramid across Rust core, FFI boundary, WPF ViewModels, cloud API/RLS, and offline-sync E2E scenarios.
- [Development Roadmap](./docs/roadmap/DEVELOPMENT_ROADMAP.md) — Phased implementation plan, milestones, and release/CI-CD strategy.

## Next Step

Proceed to **Phase 1: Foundation & Vertical Slice** as outlined in [DEVELOPMENT_ROADMAP.md](./docs/roadmap/DEVELOPMENT_ROADMAP.md) once the unresolved decisions listed in [ARCHITECTURE_DECISIONS.md](./docs/architecture/ARCHITECTURE_DECISIONS.md#unresolved-decisions) are signed off.
