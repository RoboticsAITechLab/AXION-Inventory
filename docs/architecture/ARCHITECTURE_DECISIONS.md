# Architecture Decision Records (ADRs)

This document records the significant architectural decisions for **AXION Inventory**, their rationale, alternatives considered, and open unresolved decisions that must be finalized before full implementation.

---

## ADR-001: Dual Modular Monolith Over Microservices

- **Status:** Accepted
- **Context:** AXION Inventory is a local-first commercial Windows desktop product with an optional paid cloud backend for backup, sync, and multi-device use.
- **Decision:** Build the desktop application as a modular monolith (WPF host + embedded Rust core DLL) and the optional cloud service as a single Rust Axum modular monolith backed by PostgreSQL.
- **Rationale:**
  - Microservices introduce distributed transactions, network latency, service discovery, and high hosting/ops costs that are unjustified for a small-business inventory product.
  - A modular monolith preserves strict bounded-context boundaries (via crates/projects and `FromRef` routers) while keeping deployment, local development, and debugging simple.
- **Consequences:** All cloud features deploy together; horizontal scaling is handled initially via stateless API replicas sharing PostgreSQL. Individual modules can be extracted later only if real load demands it.

---

## ADR-002: Clean Dependency Rule + Feature-Based (Vertical Slice) Organization

- **Status:** Accepted
- **Context:** Strict horizontal Clean Architecture often fragments small changes across many boilerplate files, whereas unstructured feature folders risk coupling UI directly to database internals.
- **Decision:** Enforce Clean Architecture **dependency direction** at the project/crate boundary (`UI → Services → Interop → FFI → Domain ← Storage`), and organize **inside** each project/crate by business feature (`catalog`, `inventory`, `sales`, `purchases`, `parties`, `payments`, `returns`, `settings`, `users`, `audit`, `sync`).
- **Rationale:** Keeps related domain logic cohesive and easy to navigate while strictly preventing framework or database leakage into domain invariants.
- **Consequences:** Requires code-review discipline and clear crate visibility rules so features do not bypass domain APIs.

---

## ADR-003: C# / .NET 10 LTS + WPF for Desktop UI

- **Status:** Accepted
- **Context:** Target users are small retailers and wholesalers on Windows who need fast keyboard navigation, barcode scanner workflows, reliable receipt/invoice printing, and low-friction commercial installers.
- **Decision:** Use C# on **.NET 10 LTS** with **WPF** and **MVVM (`CommunityToolkit.Mvvm`)**.
- **Rationale:**
  - .NET 10 is an LTS release with a 3-year Microsoft support window.
  - WPF is mature, fast on Windows desktop hardware, supports rich data binding and printing, and avoids WinUI 3 unpackaged deployment edge cases.
  - `CommunityToolkit.Mvvm` provides zero-reflection source generators (`[ObservableProperty]`, `[RelayCommand]`).
- **Alternatives Considered:** WinUI 3, Avalonia (cross-platform), Tauri (WebView-based), Electron. See [TECHNOLOGY_EVALUATION.md](./TECHNOLOGY_EVALUATION.md).
- **Consequences:** Windows-only desktop UI. If macOS/Linux support is ever requested, WPF views would need to be replaced while keeping `axion-domain`/`axion-storage` intact.

---

## ADR-004: Rust Core Engine as Sole Owner of Local SQLite

- **Status:** Accepted
- **Context:** Using both C# and Rust in a desktop app creates a risk of duplicated business logic and concurrent database lock contention if both languages access SQLite directly.
- **Decision:** Assign `axion-storage` (Rust) as the **sole owner, migrator, reader, and writer** of the local SQLite database. `axion-domain` (Rust) enforces all financial and inventory invariants.
- **Rationale:**
  - Eliminates dual-ORM drift and conflicting transaction rules.
  - Enables sharing pure domain types and invariant rules (`axion-domain`) with the Rust cloud backend (`axion-cloud-api`).
  - Avoids GC pauses during batch ledger calculations, backup snapshots, or sync serialization.
- **Consequences:** Developers must maintain both .NET and Rust toolchains, and every UI query/command must cross the C ABI wrapper (`Axion.Interop`).

---

## ADR-005: Versioned C ABI Boundary with Panic Isolation

- **Status:** Accepted
- **Context:** C# (.NET GC + exceptions) and Rust (manual ownership + stack unwinding panics) have incompatible runtimes. Unwinding across FFI is Undefined Behavior.
- **Decision:** Expose a minimal `extern "C"` C ABI in `axion-ffi` (`cdylib`), consumed via `[LibraryImport]` (with optional `csbindgen` generation) and wrapped in `SafeHandle` inside `Axion.Interop`. Every exported function must wrap logic in `std::panic::catch_unwind`. Memory allocated in Rust is freed only by Rust `_free` exports.
- **Rationale:** Guarantees ABI stability, memory safety, and predictable error reporting across the runtime boundary.
- **Consequences:** Requires serialization overhead (UTF-8 JSON envelopes) for complex command/query payloads—acceptable for desktop business workloads and easy to version/inspect. Can optimize hot paths later if profiling warrants it.

---

## ADR-006: SQLite with WAL Mode, `STRICT` Tables, Foreign Keys, and `BEGIN IMMEDIATE`

- **Status:** Accepted
- **Context:** Desktop inventory apps require zero-configuration ACID persistence, crash resilience, and safe concurrent UI reads while background workers read/sync.
- **Decision:** Configure SQLite with `PRAGMA journal_mode = WAL`, `PRAGMA foreign_keys = ON` on every connection, `PRAGMA synchronous = NORMAL` (or `FULL` — see unresolved decision U-04), `STRICT` tables, and `BEGIN IMMEDIATE` for every write transaction.
- **Rationale:** WAL allows concurrent readers alongside one writer; `STRICT` prevents silent dynamic type coercion bugs; `BEGIN IMMEDIATE` avoids mid-transaction `SQLITE_BUSY` upgrade deadlocks.
- **Consequences:** Database must reside on a local NTFS/SSD/HDD disk (WAL is unsafe on network shares/SMB).

---

## ADR-007: Integer-Based Money, Fixed-Point Quantities, and Immutable Ledger

- **Status:** Accepted
- **Context:** Floating-point arithmetic causes rounding drift in taxes, discounts, and balances. Mutable `stock_qty` columns destroy auditability and break offline sync.
- **Decision:**
  - Store money as signed 64-bit integers (`INTEGER` / `BIGINT`) in **minor currency units** (e.g., cents/paisa) paired with an ISO 4217 currency code.
  - Store quantities as fixed-point scaled integers (`qty × 10,000`, 4 decimal places).
  - Use **UUIDv7** identifiers generated on the client.
  - Model stock movements, sales, payments, returns, refunds, and audit logs as **append-only immutable records**; corrections use compensating entries.
- **Rationale:** Guarantees exact arithmetic, full financial auditability, collision-free offline ID generation, and conflict-safe delta synchronization.
- **Consequences:** Materialized/cached balance or on-hand stock projections must be maintained transactionally inside `BEGIN IMMEDIATE` alongside ledger appends.

---

## ADR-008: Optional Cloud Backend with Rust Axum, Tokio, and PostgreSQL RLS

- **Status:** Accepted
- **Context:** Paid cloud subscribers need encrypted backup, cross-device sync, and strict isolation between businesses (tenants).
- **Decision:** Build `axion-cloud-api` with Rust + Axum + Tokio + SQLx targeting PostgreSQL with **Row-Level Security (RLS)** enabled on all tenant-scoped tables.
- **Rationale:**
  - Shared language and domain crate (`axion-domain`) with the desktop engine.
  - PostgreSQL RLS provides database-enforced defense-in-depth against cross-tenant data leaks.
  - High efficiency and low memory footprint keep SaaS hosting costs low relative to small-business subscription pricing.
- **Consequences:** Requires disciplined transaction-scoped `SET LOCAL app.current_tenant_id` middleware before every database query.

---

## ADR-009: Transactional Outbox + Commutative Delta Sync

- **Status:** Accepted
- **Context:** Offline-first clients cannot reliably update remote APIs inside local user actions, and naive Last-Write-Wins (LWW) overwrites inventory counts.
- **Decision:** Write domain events to a local `sync_outbox` table inside the same `BEGIN IMMEDIATE` SQLite transaction. Drain the outbox asynchronously with idempotency keys. Sync inventory as additive/commutative **deltas** rather than absolute stock totals; use field-level/versioned conflict rules only for mutable catalog/settings metadata.
- **Rationale:** Prevents lost writes after crashes, ensures at-least-once delivery is safe via server-side idempotency, and prevents silent inventory resurrection/loss.
- **Consequences:** Multi-device oversell conflicts must be surfaced cleanly via reconciliation records and compensating adjustments.

---

## ADR-010: Independent Perpetual Desktop Licensing & Ed25519 Offline Tokens

- **Status:** Proposed (Architecture Finalized; Not Implemented)
- **Context:** AXION Inventory plans a **one-time perpetual Professional license (max 2 registered PCs per business)** distributed via Etsy/direct alongside an optional recurring cloud subscription. Local operations must remain resilient when licensing servers or internet connectivity are unavailable.
- **Decision:**
  - Verify Etsy purchases **manually initially**, with planned future **Etsy Seller API** automation for unique license issuance.
  - Use **Ed25519 asymmetric signing** for offline device-bound license tokens. Keep private signing keys exclusively server-side/HSM and embed only verification public keys (`kid` → public key) inside `axion-domain`.
  - Provide a self-service device management and transfer portal with rate-limited transfers and manual hardware-failure recovery.
  - Evaluate `desktop_perpetual` and `cloud_sync` independently. On `cloud_sync` expiry: notify pre-expiration, pause sync/backup, retain cloud data during a proposed **30-day grace period** (with export & renewal recovery), then purge cloud data post-grace. Local SQLite data remains accessible and exportable indefinitely.
- **Rationale:** Prevents client-side key extraction from forging tokens, supports offline/air-gapped activation, and guarantees cloud subscription expiry never locks or deletes local business records.
- **Consequences:** Full specification lives in [LICENSING_ARCHITECTURE.md](../security/LICENSING_ARCHITECTURE.md). Open commercial/legal items tracked as `L-01`–`L-07`.

---

## ADR-011: India-Compatible OV Authenticode Signing with CA-Approved Hardware Key Storage

- **Status:** Proposed (Architecture Finalized; No Certificate Purchased)
- **Context:** Commercial Windows distribution requires publicly trusted Authenticode signatures. Official Microsoft Learn documentation confirms **Azure Artifact Signing (Trusted Signing) Public Trust is NOT available for entities or individuals in India**. Under CA/Browser Forum Baseline Requirements (effective June 1, 2023), both OV and EV private keys must reside in a qualifying hardware cryptographic module (FIPS 140-2 Level 2+, Common Criteria EAL 4+, CA-approved hardware token, cloud HSM, or attested TPM where permitted—not every permitted USB token route is exclusively defined by FIPS alone).
- **Decision:** Evaluate **DigiCert**, **Sectigo**, and **GlobalSign** for an India-eligible, Microsoft-trusted **OV Code-Signing Certificate**. Select an initial CA-approved physical USB token **only after CA approval**, with a planned future migration to **Cloud HSM** for automated CI/CD signing. Sign every shipped native DLL (`axion_core.dll`), .NET binary, uninstaller, and installer with `SignTool` using `/fd SHA256` and RFC 3161 `/tr ... /td SHA256` timestamping.
- **Rationale:** Complies with CA/B Forum baseline requirements, works for India-based entities, builds SmartScreen publisher reputation consistently, and keeps signing keys non-exportable.
- **Consequences:** Full specification, CA comparison, SmartScreen/Defender false-positive remediation, and update rollback strategy live in [WINDOWS_TRUST_AND_SIGNING.md](../security/WINDOWS_TRUST_AND_SIGNING.md). Open operational items tracked as `T-01`–`T-05`.

---

## Unresolved Decisions

The following decisions are intentionally deferred for explicit stakeholder sign-off before Phase 1/2 implementation:

| ID | Topic | Options Under Consideration | Owner / Target Phase |
|---|---|---|---|
| **U-01** | **Local SQLite encryption at rest** | Plain SQLite (relying on OS BitLocker + ACLs) vs **SQLCipher** (key stored via Windows DPAPI) | Security / Before Phase 1 schema |
| **U-02** | **Etsy commercial licensing delivery & policy** | Resolved technically via Ed25519 offline tokens (ADR-010); commercial delivery/version/refund policies tracked in `L-01`–`L-07` in [LICENSING_ARCHITECTURE.md](../security/LICENSING_ARCHITECTURE.md) | Product & Legal / Before Phase 3 |
| **U-03** | **Windows installer & auto-updater** | **Inno Setup** (+ optional Velopack) vs **MSIX** (signed) vs WiX Toolset (see `T-03`) | Release Engineering / Phase 2–3 |
| **U-04** | **SQLite `PRAGMA synchronous` level** | `NORMAL` (faster, safe against app crash; small risk on sudden OS power loss) vs `FULL` (maximum durability for POS power-cut scenarios) | Database / Phase 1 testing |
| **U-05** | **Tax & multi-currency scope for v1** | Single-currency + configurable flat/compound tax rates (e.g., GST/VAT/sales tax) vs full multi-currency invoices in v1 | Product / Before Phase 1 |
| **U-06** | **FFI payload encoding** | UTF-8 JSON (simple, debuggable, stable) vs MessagePack/CBOR (smaller/faster if profiling later requires it) | Architecture / Phase 1 |
| **U-07** | **Cloud hosting & auth provider** | Managed Postgres (Neon/RDS/Supabase) + self-hosted Argon2/JWT auth vs external OIDC/Clerk provider | Cloud / Before Phase 4 |
| **U-08** | **Code signing CA & key storage (India)** | Publicly trusted OV cert required (Azure Artifact Signing Public Trust **unavailable in India**); vendor & HSM vs USB token tracked in `T-01`–`T-05` in [WINDOWS_TRUST_AND_SIGNING.md](../security/WINDOWS_TRUST_AND_SIGNING.md) | Release / Before commercial launch |
| **U-09** | **Multi-location / warehouse support** | Single default location in v1 (with `location_id` column future-proofed) vs full multi-warehouse transfers in v1 | Product / Before Phase 1 |
