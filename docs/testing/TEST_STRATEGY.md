# Testing Strategy

AXION Inventory protects real merchant money and inventory records. Testing is prioritized around **financial correctness**, **ledger invariants**, **FFI memory/panic safety**, **offline crash recovery**, and **multi-tenant isolation**.

---

## 1. Test Pyramid

| Tier | Location | Tooling | Focus |
|---|---|---|---|
| **Domain Unit Tests** | `tests/core/` | `cargo test` | Integer money math, tax/discount rounding, quantity scaling, RBAC, ledger invariants, state transitions |
| **Property-Based Tests** | `tests/core/` | `proptest` (optional) | Commutativity of stock movement deltas, balance = sum(movements), rounding never drops/creates pennies |
| **SQLite Storage & Migration Tests** | `tests/core/` | `cargo test` (temp/in-memory DB) | `STRICT` type enforcement, `foreign_keys`, `BEGIN IMMEDIATE` concurrency, outbox atomicity, migrations + pre-migration backup + `VACUUM INTO` restore |
| **FFI Boundary & Safety Tests** | `tests/core/` + `tests/desktop/` | `cargo test` + `xUnit` | Valid/null pointers, malformed UTF-8/JSON, `catch_unwind` panic containment, zero handle/buffer leaks across repeated calls |
| **Desktop ViewModel & Services Tests** | `tests/desktop/` | `xUnit` (+ mock `IInteropClient`) | MVVM commands, validation states, barcode flow, error translation, backup scheduling, offline status indicators |
| **Cloud API & RLS Isolation Tests** | `tests/cloud/` | `cargo test` + test PostgreSQL (Docker) | Axum handlers, JWT/refresh rotation, idempotency deduplication, **strict Tenant A vs Tenant B RLS isolation** |
| **End-to-End Offline Sync Tests** | `tests/e2e/` | Automated integration harness | Two simulated offline devices creating concurrent sales/stock edits → reconnect → push/pull → verify convergent balances and conflict alerts |

---

## 2. Mandatory Critical Test Scenarios

### Financial & Inventory Invariants
- Split tender payments summing exactly to invoice total, with accurate change calculation.
- Line-item discounts + tax calculation matching document totals across rounding boundaries (half-even / configured rule).
- Partial return with mixed `restock_flag = true` and `false` items accurately updates `stock_movements`, `stock_balances`, and `refunds`.
- Attempting to mutate or delete a finalized sale/payment/stock movement is rejected.
- `stock_balances` rebuilt from `stock_movements` matches materialized projection 100% after randomized operation sequences.

### SQLite Reliability & Recovery
- Simulated failure mid-transaction leaves zero partial rows (no sale without `stock_movements` or `sync_outbox`).
- Database upgrade from schema `v1` → `vN` creates a verified pre-migration backup first.
- Backup created under active WAL writes passes `PRAGMA integrity_check` and restores cleanly with `journal_mode = WAL` re-applied.
- Opening a DB file on a simulated invalid/corrupted state fails gracefully with structured error code (no crash).

### FFI & Memory Safety
- Passing null pointers, zero lengths, oversized lengths, or invalid UTF-8 to `axion-ffi` returns deterministic error codes.
- Triggering a test panic inside Rust across `extern "C"` is caught by `catch_unwind` and returned as `INTERNAL_PANIC` without crashing the .NET host process.
- Repeated create/query/dispose loops confirm `SafeHandle` releases native allocations properly.

### Synchronization & Cloud Isolation
- Retrying an identical `idempotency_key` batch returns `DUPLICATE` with zero duplicate ledger rows.
- Two devices selling the last unit offline both preserve their sales and trigger an oversell reconciliation entry upon sync.
- Catalog edit conflicts preserve losing edit details inside `sync_conflicts`.
- Cloud API rejects requests with missing/expired tokens and proves PostgreSQL RLS blocks cross-tenant queries even if a handler query omits an explicit `tenant_id` filter.

---

## 3. CI Quality Gates (Planned in `infra/ci/`)

On every Pull Request:
1. **Rust Core (`core/`):** `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
2. **Rust Cloud (`cloud/`):** `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` (with ephemeral PostgreSQL service container).
3. **.NET Desktop (`desktop/`):** `dotnet format --verify-no-changes`, `dotnet build` (warnings as errors on release), `dotnet test`.
4. **FFI Contract Check:** Verify `shared/contracts/` versions and generated bindings (`csbindgen` / `[LibraryImport]`) match `axion-ffi` exports.
5. **Migration Checksum Check:** Confirm released migrations are untouched.

On Release Tag:
- Build release `axion_core.dll` (`--release`, MSVC target `x86_64-pc-windows-msvc`).
- Publish `Axion.Desktop` (.NET 10 LTS).
- Execute smoke test launching packaged build against a fresh SQLite database.
- Code-sign binaries and installer (once U-08 is resolved).
