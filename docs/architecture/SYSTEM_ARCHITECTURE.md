# System Architecture

## 1. Architectural Style

AXION Inventory uses a **dual Modular Monolith** architecture:

1. **Desktop Client (Local-First Modular Monolith):** A single installable Windows application combining a WPF (.NET 10 LTS) presentation/orchestration shell with an embedded Rust native engine (`axion_core.dll`) over a strict C ABI boundary. The local SQLite database is the primary source of truth.
2. **Cloud Service (Optional Modular Monolith):** A single deployable Rust binary (`axion-cloud-api`) built with Axum and Tokio, backed by PostgreSQL with Row-Level Security (RLS). It exists purely to serve optional paid cloud backup, multi-device sync, and subscription/device management.

Inside each deployable unit, code is organized by **Clean Architecture dependency rules** on the outside and **feature-based vertical slices** (`catalog`, `inventory`, `sales`, `purchases`, `parties`, `payments`, `returns`, `settings`, `users`, `audit`, `sync`) on the inside. This avoids both the scattering overhead of rigid horizontal layers and the operational complexity of premature microservices.

## 2. High-Level Architecture Diagram

```mermaid
flowchart TB
    subgraph Desktop["Windows Desktop Application (Single Installer)"]
        direction TB
        WPF["Axion.Desktop\n(WPF UI, Views, ViewModels, MVVM)"]
        SVC["Axion.Services\n(Background Sync, Backup Scheduler, Printing, Logging)"]
        INTEROP["Axion.Interop\n(SafeHandle, LibraryImport / csbindgen, Error Mapping)"]

        subgraph RustCore["Rust Core Engine (axion_core.dll)"]
            direction TB
            FFI["axion-ffi\n(extern C ABI, catch_unwind, Memory Ownership)"]
            SYNC["axion-sync-client\n(Outbox Drainer, Delta Framing, Retry/Backoff)"]
            DOM["axion-domain\n(Value Objects, Ledger Invariants, Use Cases)"]
            STOR["axion-storage\n(SQLite WAL, BEGIN IMMEDIATE, Migrations, Outbox)"]
        end

        SQLITE[("Local SQLite DB\n(Primary Source of Truth)")]
        DPAPI["Windows DPAPI /\nCredential Manager"]
        BACKUP["Local Backup Store\n(VACUUM INTO / Snapshots)"]
    end

    subgraph Cloud["Optional Cloud Platform (Paid Subscription)"]
        direction TB
        API["axion-cloud-api\n(Rust + Axum + Tokio + Tower)"]
        CSTORE["axion-cloud-store\n(SQLx + PostgreSQL + RLS)"]
        PG[("PostgreSQL\n(Multi-Tenant Ledger & Backups)")]
    end

    WPF --> SVC
    WPF --> INTEROP
    SVC --> INTEROP
    SVC --> DPAPI
    INTEROP -->|"Versioned C ABI"| FFI
    FFI --> DOM
    FFI --> SYNC
    FFI --> STOR
    SYNC --> DOM
    SYNC --> STOR
    STOR --> SQLITE
    STOR --> BACKUP
    SYNC -.->|"HTTPS + Idempotency Keys\n(Optional, Async)"| API
    API --> CSTORE
    CSTORE --> PG
```

## 3. Dependency Direction Rules

Dependencies **always point inward** toward stable domain rules and never backward toward UI, frameworks, or transport layers:

| Component | May Depend On | Must NOT Depend On |
|---|---|---|
| `Axion.Desktop` (WPF) | `Axion.Services`, `Axion.Interop` | Direct SQLite access, `axion-storage` internals, cloud HTTP directly |
| `Axion.Services` | `Axion.Interop`, OS APIs (DPAPI, printer, filesystem) | WPF Views/Controls (`Axion.Desktop`) |
| `Axion.Interop` | Generated/verified C ABI bindings to `axion_core.dll` | Business logic, SQLite, UI frameworks |
| `axion-ffi` | `axion-domain`, `axion-storage`, `axion-sync-client` | WPF/.NET concepts, Axum/HTTP server |
| `axion-sync-client` | `axion-domain`, `axion-storage`, HTTP client abstraction | `axion-ffi`, UI concerns |
| `axion-storage` | `axion-domain`, SQLite driver | `axion-ffi`, `axion-sync-client`, cloud API |
| `axion-domain` | Standard library + minimal deterministic crates (e.g., UUID, serde) | SQLite, HTTP, Tokio, Windows APIs, `axion-ffi` |
| `axion-cloud-api` | `axion-cloud-store`, `axion-domain` (shared types/invariants) | `axion-storage` (SQLite), `axion-ffi` |
| `axion-cloud-store` | `axion-domain`, PostgreSQL (`sqlx`) | Axum HTTP handlers, desktop crates |

> **Single-Writer Rule for SQLite:** Only `axion-storage` (Rust) opens, migrates, reads, and writes the local SQLite database. C# **must never** open the SQLite file via EF Core, Dapper, or `Microsoft.Data.Sqlite`. This eliminates dual-ORM schema drift, competing write locks, and split business invariant enforcement.

## 4. Layer & Module Responsibilities

### 4.1 Desktop Shell (`desktop/`)
- **`Axion.Desktop`:** WPF views (XAML), `CommunityToolkit.Mvvm` ViewModels, navigation, keyboard/barcode-scanner input handling, localization, theming, and application startup via `Microsoft.Extensions.Hosting`. No business math or SQL.
- **`Axion.Services`:** Cross-cutting desktop services orchestrated on background threads:
  - Periodic backup trigger and retention pruning.
  - Periodic sync trigger (when subscribed and online) with exponential backoff.
  - Receipt/invoice printing and PDF export.
  - Structured logging sink (`Serilog` / `Microsoft.Extensions.Logging`) with local rolling log files and PII redaction.
  - Windows Credential Manager / DPAPI token storage.
- **`Axion.Interop`:** Thin managed facade over `axion_core.dll`. Owns `SafeHandle` wrappers for opaque Rust handles, `[LibraryImport]` P/Invoke declarations (optionally generated via `csbindgen`), buffer pinning/marshaling, and translation of structured FFI error codes into typed C# result objects (`Result<T, AxionError>`).

### 4.2 Rust Core Engine (`core/crates/`)
- **`axion-domain`:** Pure, deterministic business logic organized by feature module:
  - `catalog` (products, categories, SKUs, barcodes, tax rules)
  - `inventory` (stock movements, on-hand projection rules, adjustment invariants)
  - `parties` (customers, suppliers)
  - `sales` (sale creation, line-item math, discounts, taxes, invoice numbering)
  - `purchases` (purchase orders/receipts, supplier cost tracking)
  - `payments` (split tenders, receivables/payables, change calculation)
  - `returns` (return authorizations, restock vs write-off, refund ledger entries)
  - `settings` (business profile, currency, tax defaults, numbering sequences)
  - `users` (local operator accounts, RBAC permission checks)
  - `audit` (immutable audit event models)
- **`axion-storage`:** SQLite connection management (one serialized writer connection + bounded read connection(s) in WAL mode), pragma initialization, checksummed schema migrations, `BEGIN IMMEDIATE` transaction helpers, transactional outbox writer, query projections for UI pagination/search, and online backup execution (`VACUUM INTO` / Online Backup API).
- **`axion-sync-client`:** Batches pending `sync_outbox` rows, attaches device ID and idempotency keys, communicates with `axion-cloud-api` over HTTPS, applies server-acknowledged cursors, and processes incoming remote events into local ledger tables idempotently.
- **`axion-ffi`:** Compiled as a `cdylib` (`axion_core.dll`). Exposes a narrow, versioned `extern "C"` API. Every entry point wraps execution in `std::panic::catch_unwind`, validates pointers and UTF-8 bounds, and enforces allocator-symmetric `_free` routines.

### 4.3 Optional Cloud Platform (`cloud/crates/`)
- **`axion-cloud-api`:** Axum + Tokio HTTP server using modular `Router::nest` routes and `FromRef` sub-states. Tower middleware provides request tracing, timeouts, compression, rate limiting, and JWT/device authentication. Returns typed JSON errors via `IntoResponse`.
- **`axion-cloud-store`:** PostgreSQL persistence via `sqlx`. Sets transaction-scoped tenant context (`SET LOCAL app.current_tenant_id = ...`) on every request to enforce PostgreSQL Row-Level Security (RLS). Handles idempotent event ingestion, monotonic server cursor generation, conflict evaluation, and backup artifact metadata.

## 5. Communication Contracts & FFI Strategy

### C# ↔ Rust Boundary (`axion-ffi` ↔ `Axion.Interop`)
1. **Handle Lifecycle:** Desktop creates one opaque `AxionEngineHandle` on startup (passing the local DB path and app config) and disposes it gracefully on shutdown via `SafeHandle`.
2. **Command/Query Envelope:** To keep the C ABI surface small and stable without duplicating dozens of `#[repr(C)]` structs per feature:
   - High-frequency scalar/lifecycle functions use direct `extern "C"` signatures with primitive arguments.
   - Domain commands and queries pass UTF-8 encoded JSON (or MessagePack/CBOR if profiling later justifies it) in caller-pinned byte slices `(ptr, len)` and receive a Rust-allocated output buffer freed via a single `axion_buffer_free(ptr, len)` export.
   - Every response carries an ABI version check and a machine-readable status code (`0 = OK`, non-zero = typed domain/storage/validation/panic error).
3. **No Unwinding Across FFI:** Rust panics never cross the C ABI. `catch_unwind` converts unexpected panics into a structured `INTERNAL_PANIC` error with diagnostic details logged internally.
4. **Blocking & UI Thread Safety:** All FFI calls that perform disk I/O or queries execute off the WPF UI dispatcher thread via `Task.Run` / dedicated background worker queue in `Axion.Services`.

### Desktop ↔ Cloud Boundary (`axion-sync-client` ↔ `axion-cloud-api`)
- HTTPS/TLS 1.3 only, versioned JSON API (`/v1/...`), defined in `shared/contracts/`.
- Authenticated via short-lived JWT access tokens + rotating device-bound refresh tokens.
- Mutating sync endpoints require an `Idempotency-Key` and return per-event dispositions (`ACCEPTED`, `DUPLICATE`, `REJECTED_INVARIANT`, `RECONCILE`).

## 6. Core Data Flows

### 6.1 Offline Write Path (e.g., Finalizing a Sale)
1. Cashier completes sale in `Axion.Desktop` (WPF ViewModel validates UI input state).
2. ViewModel dispatches a `FinalizeSaleCommand` through `Axion.Interop` (off the UI thread).
3. `axion-ffi` deserializes command inside `catch_unwind` and invokes `axion-domain` use case.
4. `axion-domain` computes exact integer totals, taxes, discounts, and stock movement deltas, verifying business invariants.
5. `axion-storage` opens a single `BEGIN IMMEDIATE` SQLite transaction and atomically writes:
   - `sales` + `sale_items`
   - `stock_movements` (immutable delta rows)
   - `payments`
   - `audit_logs`
   - `sync_outbox` (pending event envelope with UUIDv7 and idempotency key)
6. Transaction commits. Success result returns to WPF; UI updates immediately from local read projection.
7. Optionally, `Axion.Services` notifies the background sync worker (no-op if offline or unsubscribed).

### 6.2 Incremental Read Path (e.g., Product Search / Ledger View)
1. ViewModel requests paginated read query with filters via `Axion.Interop`.
2. `axion-storage` executes indexed query on a WAL read connection without blocking any active writer.
3. Result returns to WPF as an immutable DTO list mapped into observable ViewModel items.

## 7. Background Jobs

All desktop background jobs are hosted inside `Axion.Services` using `IHostedService` / `BackgroundService`:
- **Sync Worker:** Drains `sync_outbox` when online and subscribed; pulls remote deltas using last committed server cursor; backs off exponentially on transient failures.
- **Local Backup Job:** Schedules consistent snapshots via SQLite `VACUUM INTO` / Online Backup API to a user-configured backup directory; retains rolling daily/weekly copies and verifies SQLite `PRAGMA quick_check`.
- **Diagnostic Log Rotation:** Rolls structured log files by size/age so merchant disks are never exhausted.
- **WAL Checkpoint Maintenance:** Periodic passive checkpointing inside `axion-storage` to keep `-wal` file size bounded during heavy sales sessions.

## 8. Error Handling Strategy

- **Rust Core (`axion-domain` / `axion-storage`):** Typed error enums (`thiserror`) categorized into: `Validation`, `InvariantViolation`, `NotFound`, `Conflict`, `Authorization`, `Storage`, `Migration`, `Serialization`, `SyncTransport`, `InternalPanic`.
- **FFI Boundary:** Errors map deterministically to integer status codes plus a UTF-8 structured error payload `{ code, category, message, correlation_id, field_errors }`.
- **C# Interop & Services:** Translates FFI responses into `Result<T, AxionError>`. Exceptions are reserved for truly unrecoverable host failures—expected business/validation errors are returned as values.
- **WPF UI:** Displays clear, actionable merchant-friendly messages while logging full correlation IDs and diagnostic context (never raw stack traces or sensitive tokens).
- **Cloud API:** Unified `AppError` implementing Axum's `IntoResponse`, returning RFC 9457-style Problem Details JSON with request correlation IDs and proper HTTP status codes.

## 9. Logging & Diagnostics

- **Desktop:** Structured JSON rolling logs in `%LOCALAPPDATA%\AXION\logs\` using `Microsoft.Extensions.Logging` + file sink, enriched with `app_version`, `device_id`, `correlation_id`, and `user_id` (no passwords, tokens, or payment secrets).
- **Rust Core:** Emits structured diagnostic events via `tracing` routed through an optional FFI log callback or dedicated core log file sharing the same correlation ID.
- **Cloud API:** `tracing` + `tower-http` `TraceLayer` outputting structured JSON logs for container/platform aggregation, with tenant ID and request ID on every span.
- **Support Bundle:** Future desktop feature allowing merchants to export a redacted diagnostic ZIP (app version, schema version, recent logs, DB integrity check summary) for Etsy customer support without exposing business PII.

## 10. References

- Microsoft Learn — [Common web application architectures](https://learn.microsoft.com/dotnet/architecture/modern-web-apps-azure/common-web-application-architectures)
- Microsoft Learn — [MVVM Toolkit overview](https://learn.microsoft.com/dotnet/communitytoolkit/mvvm/)
- The Rustonomicon — [Foreign Function Interface (FFI)](https://doc.rust-lang.org/nomicon/ffi.html)
- SQLite Documentation — [Write-Ahead Logging](https://www.sqlite.org/wal.html)
- Axum Documentation — [`axum::Router` and state management](https://docs.rs/axum/latest/axum/)
