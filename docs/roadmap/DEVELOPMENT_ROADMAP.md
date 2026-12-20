# Development Roadmap

This roadmap sequences AXION Inventory into small, shippable, verifiable milestones—starting strictly offline-first before introducing optional cloud services.

---

## Pre-Implementation Gate: Resolve Open Decisions

Before writing production code, confirm the Phase 1 unresolved decisions in [ARCHITECTURE_DECISIONS.md](../architecture/ARCHITECTURE_DECISIONS.md#unresolved-decisions):
- **U-01:** Plain SQLite + ACLs vs SQLCipher.
- **U-04:** SQLite `PRAGMA synchronous` (`NORMAL` vs `FULL`).
- **U-05:** Single-currency vs multi-currency v1 scope & tax model.
- **U-06:** FFI envelope encoding (UTF-8 JSON baseline vs binary).
- **U-09:** Single default location vs multi-warehouse in v1.

---

## Phase 1: Core Foundation & Vertical Slice (Offline)

**Goal:** Prove the entire desktop → FFI → Rust → SQLite stack end-to-end with one complete vertical slice (`catalog`).

- Set up Cargo workspace in `core/` and .NET 10 LTS solution in `desktop/`.
- Implement `axion-domain` core value objects (`Money`, `Quantity`, `UuidV7`, error types).
- Implement `axion-storage` SQLite initialization (`WAL`, `STRICT`, `foreign_keys = ON`, `BEGIN IMMEDIATE`), migration runner, and pre-migration backup helper.
- Implement `axion-ffi` handle lifecycle, `catch_unwind` wrapper, buffer free export, and version handshake.
- Implement `Axion.Interop` (`SafeHandle`, `[LibraryImport]` / `csbindgen`, `Result<T, AxionError>`).
- Implement minimal `Axion.Desktop` WPF shell (DI host, navigation, logging, error banner) and `catalog` CRUD slice.
- Set up `infra/ci/` automated build + test checks for both Rust and .NET.

**Exit Criteria:** Adding, editing, and searching products works offline end-to-end with automated unit, storage, FFI panic-safety, and ViewModel tests passing.

---

## Phase 2: Commercial MVP — Billing, Inventory & Local Reliability

**Goal:** Complete standalone offline commercial product ready for initial retail/wholesale beta testing.

- Features in `axion-domain` / `axion-storage` / `Axion.Desktop`:
  - Customers & Suppliers (`parties`).
  - Purchases & goods receipt (`purchases` → `PURCHASE_IN` stock movements).
  - Sales / POS billing with barcode scanning, discounts, taxes, split tenders (`sales`, `payments` → `SALE_OUT`).
  - Returns, restocking & refunds (`returns`, `refunds` → `RETURN_IN`).
  - Stock adjustments, reorder alerts, and ledger history views (`inventory`).
  - Local operator login (Argon2id), RBAC, and immutable `audit_logs` (`users`, `audit`).
  - Business settings & invoice numbering sequences (`settings`).
  - Receipt/invoice printing and PDF/CSV export (`Axion.Services`).
  - Automated rolling local backups (`VACUUM INTO`), integrity check, and restore UI.
- Write `sync_outbox` rows atomically for all finalized mutations (ready for Phase 4 even while cloud is disabled).

**Exit Criteria:** Full retail sales cycle works offline reliably; backup/restore verified; core reports match immutable ledger sums.

---

## Phase 3: Commercial Packaging & Etsy Launch Preparation

**Goal:** Package AXION Inventory for commercial distribution to Etsy customers.

- Finalize **U-02** (commercial licensing), **U-03** (installer & auto-update: Inno Setup / Velopack / MSIX), and **U-08** (code signing).
- Create user documentation, quick-start guide, and diagnostic support bundle export.
- Run clean-VM Windows 10/11 install, upgrade, uninstall, and SmartScreen verification tests.
- Launch **Offline Edition (v1.0)** on Etsy.

---

## Phase 4: Optional Cloud API & Multi-Device Sync (Paid Subscription)

**Goal:** Add opt-in cloud backup, sync, and multi-device support without disrupting offline-only customers.

- Finalize **U-07** (cloud hosting & auth provider).
- Build `cloud/crates/axion-cloud-store` (PostgreSQL schema, RLS policies, `sqlx` migrations, idempotent event store).
- Build `cloud/crates/axion-cloud-api` (Axum + Tokio, auth/device management, JWT + rotating refresh tokens, `/v1/sync/push`, `/v1/sync/pull`, subscription gating).
- Build `core/crates/axion-sync-client` (outbox drainer, exponential backoff, cursor checkpointing, conflict capture).
- Integrate background sync worker, DPAPI token storage, device revocation UI, and sync conflict review screen in `Axion.Services` / `Axion.Desktop`.
- Run full `tests/cloud/` RLS isolation tests and `tests/e2e/` two-device offline sync tests.

**Exit Criteria:** Two Windows PCs work offline, reconnect, converge accurately, preserve oversell/edit conflicts, and maintain strict tenant isolation.

---

## Phase 5: Post-Launch Enhancements (Driven by Customer Feedback)

- Advanced analytics & profit/margin dashboards.
- Multi-location/warehouse transfers (if deferred in U-09).
- Optional encrypted cloud snapshot archive export.
- Hardware integrations (label printers, cash drawers, weighing scales).
- Potential cross-platform UI client reusing `axion-domain` and `axion-storage` if market demand warrants it.
