# Database Architecture & Conceptual Design

> **Scope:** Conceptual data architecture only. No SQL schema files or database migrations are created in this foundation phase.

AXION Inventory uses **SQLite** as the primary local source of truth and **PostgreSQL** (optional cloud subscription) for backup, multi-device synchronization, and tenant-isolated cloud storage. Both engines follow the same domain modeling rules so records map cleanly without loss of precision.

---

## 1. Fundamental Data Conventions

### 1.1 Monetary Storage (No Floating Point)
- **Rule:** Never store prices, costs, taxes, discounts, totals, or payments as IEEE 754 `REAL`/`DOUBLE`/`FLOAT`.
- **Representation:** Store signed 64-bit integers (`INTEGER` in SQLite, `BIGINT` in PostgreSQL) representing **minor currency units** (e.g., `$19.99` → `1999` cents; `₹1,250.50` → `125050` paisa).
- **Companion Metadata:** Store ISO 4217 `currency_code` (e.g., `USD`, `INR`, `GBP`) on business settings and financial document headers.
- **Tax Rates & Percentages:** Store as integer **basis points** (`18.00%` → `1800` bps; `7.25%` → `725` bps; or `1/10,000` percent if finer precision is required) with explicit documented rounding mode (e.g., half-even / banker's rounding) executed exclusively in `axion-domain`.
- **Why Not PostgreSQL `money`:** Official PostgreSQL documentation notes locale-dependent formatting and division caveats; `BIGINT` minor units guarantee 1:1 parity with SQLite and deterministic cross-platform math.

### 1.2 Quantity Precision
- **Representation:** Fixed-point scaled 64-bit integers (`qty_scaled`) with scale factor **10,000** (4 decimal places):
  - `1` discrete unit = `10_000`
  - `0.750` kg = `7_500`
  - `2.1250` liters = `21_250`
- Supports both whole-unit retail items and fractional wholesale/bulk goods in one uniform column type.

### 1.3 Primary Keys & Identifiers
- **Format:** **UUIDv7** (time-ordered, globally unique, generated locally without server coordination).
  - SQLite: 16-byte `BLOB` (compact, fast B-tree locality)
  - PostgreSQL: native `UUID`
- **Human-Readable Document Numbers:** Separate from primary keys (e.g., `INV-2026-000142`), prefixed by `device_code` if multiple offline devices issue invoices concurrently so numbers never collide.

### 1.4 Timestamps
- **Format:** UTC ISO-8601 string or Unix epoch **milliseconds** (`INTEGER` / `BIGINT`), standardized as **UTC epoch milliseconds** for compact sorting, indexing, and sync comparison. Display conversion to local timezone happens strictly in the WPF UI layer.

### 1.5 Immutable Financial & Inventory Ledger
- **Rule:** Finalized financial documents and ledger rows are **append-only**. Never silently `UPDATE` or `DELETE` finalized sales, sale items, payments, returns, refunds, stock movements, or audit logs.
- **Corrections:** Mistakes are corrected with explicit compensating records:
  - Inventory count discrepancy → new `stock_movements` row (`ADJUSTMENT` reason code + note)
  - Returned item → `returns` + `return_items` + `stock_movements` (`RETURN_IN` if restockable) + `refunds`
  - Voided invoice → reversal credit note document referencing `reverses_sale_id`
- **Draft vs Finalized:** In-progress carts/drafts may be edited or discarded until finalized. Once marked `FINALIZED`, mutability is blocked at the domain and trigger/application level.

---

## 2. Conceptual Entity Overview

```mermaid
erDiagram
    CATEGORIES ||--o{ PRODUCTS : classifies
    PRODUCTS ||--o{ STOCK_MOVEMENTS : tracks
    PRODUCTS ||--o{ SALE_ITEMS : sold_in
    PRODUCTS ||--o{ PURCHASE_ITEMS : bought_in
    CUSTOMERS ||--o{ SALES : places
    SUPPLIERS ||--o{ PURCHASES : supplies
    SALES ||--|{ SALE_ITEMS : contains
    SALES ||--o{ PAYMENTS : settled_by
    SALES ||--o{ RETURNS : reversed_by
    PURCHASES ||--|{ PURCHASE_ITEMS : contains
    PURCHASES ||--o{ PAYMENTS : paid_by
    RETURNS ||--|{ RETURN_ITEMS : contains
    RETURNS ||--o{ REFUNDS : issues
    USERS ||--o{ AUDIT_LOGS : performs
    USERS ||--o{ SALES : creates
```

---

## 3. Core Domain Tables (Conceptual Specification)

### 3.1 Catalog (`categories`, `products`)
- **`categories`**: Hierarchical product categorization (`id`, `parent_id`, `name`, `is_active`, `version`, `updated_at`, `deleted_at` soft delete).
- **`products`**: Sellable/stockable items (`id`, `category_id`, `sku`, `barcode`, `name`, `unit_of_measure`, `allow_fractional_qty`, `cost_price_minor`, `sale_price_minor`, `tax_rate_bps`, `reorder_level_scaled`, `is_active`, `version`, `updated_at`, `deleted_at`).
  - *Note:* Product price changes affect **future** sales only; `sale_items` snapshots unit price, cost, and tax rate at sale time.

### 3.2 Parties (`customers`, `suppliers`)
- **`customers`**: Retail/wholesale buyers (`id`, `name`, `phone`, `email`, `tax_id`, `address`, `credit_limit_minor`, `is_active`, `version`, `updated_at`, `deleted_at`).
- **`suppliers`**: Vendors (`id`, `name`, `contact_name`, `phone`, `email`, `tax_id`, `address`, `is_active`, `version`, `updated_at`, `deleted_at`).

### 3.3 Inventory Ledger (`stock_movements`, `stock_balances`)
- **`stock_movements`** *(Immutable append-only)*: Every physical or administrative stock change (`id`, `product_id`, `location_id`, `movement_type` [`OPENING`, `PURCHASE_IN`, `SALE_OUT`, `RETURN_IN`, `ADJUSTMENT`, `DAMAGE_OUT`, `TRANSFER_IN`, `TRANSFER_OUT`], `quantity_delta_scaled` [signed], `unit_cost_minor`, `reference_type`, `reference_id`, `reason`, `created_by_user_id`, `device_id`, `created_at`).
- **`stock_balances`** *(Materialized projection)*: Current cached on-hand quantity per `(product_id, location_id)` updated atomically inside the **same transaction** as every `stock_movements` insert. Can be fully rebuilt and audited at any time by summing `stock_movements`.

### 3.4 Purchases (`purchases`, `purchase_items`)
- **`purchases`**: Supplier stock receipts / invoices (`id`, `supplier_id`, `document_number`, `status` [`DRAFT`, `FINALIZED`, `CANCELLED`], `currency_code`, `subtotal_minor`, `tax_minor`, `discount_minor`, `total_minor`, `notes`, `finalized_at`, `created_by_user_id`, `device_id`, `created_at`).
- **`purchase_items`**: Immutable line snapshot (`id`, `purchase_id`, `product_id`, `product_name_snapshot`, `quantity_scaled`, `unit_cost_minor`, `tax_rate_bps`, `line_tax_minor`, `line_total_minor`).

### 3.5 Sales (`sales`, `sale_items`)
- **`sales`**: Customer invoices/receipts (`id`, `customer_id` [nullable for walk-in], `document_number`, `status` [`DRAFT`, `FINALIZED`, `VOIDED`], `reverses_sale_id` [nullable], `currency_code`, `subtotal_minor`, `discount_minor`, `tax_minor`, `total_minor`, `created_by_user_id`, `device_id`, `finalized_at`, `created_at`).
- **`sale_items`**: Immutable line snapshot (`id`, `sale_id`, `product_id`, `sku_snapshot`, `product_name_snapshot`, `quantity_scaled`, `unit_price_minor`, `unit_cost_snapshot_minor`, `discount_minor`, `tax_rate_bps`, `line_tax_minor`, `line_total_minor`). Storing cost snapshot preserves accurate historical gross-profit reporting even after future supplier cost changes.

### 3.6 Payments (`payments`)
- **`payments`** *(Immutable append-only)*: Cash-in and cash-out entries linked to sales, purchases, or standalone account settlements (`id`, `direction` [`IN`, `OUT`], `reference_type` [`SALE`, `PURCHASE`, `CUSTOMER_ACCOUNT`, `SUPPLIER_ACCOUNT`], `reference_id`, `method` [`CASH`, `CARD`, `BANK_TRANSFER`, `UPI_OR_WALLET`, `STORE_CREDIT`], `amount_minor` [positive], `tendered_minor`, `change_minor`, `external_ref`, `created_by_user_id`, `device_id`, `created_at`).
- Split tenders are naturally modeled as multiple `payments` rows referencing the same `sale_id`.

### 3.7 Returns & Refunds (`returns`, `return_items`, `refunds`)
- **`returns`**: Return document referencing original `sale_id` (`id`, `sale_id`, `document_number`, `reason`, `status` [`FINALIZED`], `total_return_minor`, `created_by_user_id`, `device_id`, `created_at`).
- **`return_items`**: Returned lines with `restock_flag` (`id`, `return_id`, `sale_item_id`, `product_id`, `quantity_scaled`, `refund_amount_minor`, `restock_flag`). If `restock_flag = 1`, a matching `RETURN_IN` row is appended to `stock_movements`.
- **`refunds`**: Actual money returned to customer (`id`, `return_id`, `method`, `amount_minor`, `created_by_user_id`, `device_id`, `created_at`).

### 3.8 Business Settings (`business_settings`, `document_sequences`)
- **`business_settings`**: Typed key/value or single-row configuration (`business_name`, `address`, `tax_registration_no`, `currency_code`, `default_tax_rate_bps`, `rounding_mode`, `receipt_footer`, `version`, `updated_at`).
- **`document_sequences`**: Per-device local counters for human-readable invoice/purchase/return numbers.

### 3.9 Users & Permissions (`users`, `roles`, `permissions`, `role_permissions`)
- **`users`**: Local operator accounts (`id`, `username`, `display_name`, `password_hash` [Argon2id], `role_id`, `is_active`, `created_at`, `updated_at`).
- **`roles` / `permissions` / `role_permissions`**: Granular RBAC (e.g., `OWNER`, `MANAGER`, `CASHIER`, `INVENTORY_CLERK`) controlling discounts, voids, refunds, stock adjustments, cost-price visibility, exports, and backups.

### 3.10 Audit Logs (`audit_logs`)
- **`audit_logs`** *(Immutable append-only)*: Security- and compliance-relevant events (`id`, `actor_user_id`, `device_id`, `action`, `entity_type`, `entity_id`, `summary_json`, `correlation_id`, `created_at`). Never stores plaintext passwords or tokens.

### 3.11 Synchronization Metadata (`sync_outbox`, `sync_cursors`, `sync_conflicts`)
- **`sync_outbox`**: Events queued for upload inside the same local transaction as business writes (`seq_id` [local monotonic], `event_id` [UUIDv7], `idempotency_key`, `event_type`, `entity_type`, `entity_id`, `payload_json`, `status` [`PENDING`, `IN_FLIGHT`, `ACKED`, `FAILED_RETRYABLE`, `REJECTED`], `attempt_count`, `next_retry_at`, `last_error`, `created_at`).
- **`sync_cursors`**: Tracks the last durably applied remote server cursor per tenant/stream.
- **`sync_conflicts`**: Stores rejected or divergent sync items requiring merchant review/reconciliation so data is **never silently discarded**.

---

## 4. SQLite Configuration & Concurrency Strategy

Every connection opened by `axion-storage` applies:
- `PRAGMA foreign_keys = ON;` *(must be set per connection outside transactions)*
- `PRAGMA busy_timeout = 5000;` *(graceful wait on transient lock contention)*
- `PRAGMA temp_store = MEMORY;`
- Database-level initialization (once on creation/open): `PRAGMA journal_mode = WAL;`
- Durability mode: `PRAGMA synchronous = NORMAL` or `FULL` *(tracked under unresolved decision U-04)*.
- All tables declared with **`STRICT`** to reject invalid runtime data types.

### Transaction Discipline
- **Single serialized write connection** inside `axion-storage` (prevents multi-writer contention within the process).
- **Every write transaction begins with `BEGIN IMMEDIATE`**, acquiring the reserved write lock upfront and avoiding SQLite lock-upgrade deadlocks.
- **Dedicated read connection(s)** execute UI queries concurrently under WAL without blocking writers.
- **Keep write transactions short:** Compute totals/validations in `axion-domain` *before* acquiring the write lock.

---

## 5. Indexing Strategy

Index design prioritizes the hottest retail/POS and sync queries:
- `products`: unique index on `sku`, partial/index on `barcode` (fast scanner lookup), index on `(is_active, name)`.
- `stock_movements`: composite index on `(product_id, location_id, created_at DESC)` and `(reference_type, reference_id)`.
- `sales` / `purchases`: index on `(finalized_at DESC)`, `(customer_id, finalized_at DESC)` / `(supplier_id, finalized_at DESC)`, unique index on `document_number`.
- `payments`: index on `(reference_type, reference_id)` and `(created_at DESC)`.
- `audit_logs`: index on `(entity_type, entity_id, created_at DESC)` and `(actor_user_id, created_at DESC)`.
- `sync_outbox`: partial index on `(status, seq_id)` where `status IN ('PENDING', 'FAILED_RETRYABLE')` for O(log n) outbox draining.

---

## 6. Migration Strategy

### Local SQLite Migrations (`axion-storage`)
1. Track applied version using both **`PRAGMA user_version`** (fast header check) and an internal `schema_migrations` table storing `version`, `name`, `sha256_checksum`, and `applied_at`.
2. Embed numbered, forward-only SQL migrations inside the `axion-storage` binary (no loose `.sql` files in user directories).
3. Before applying any pending migration on an existing database, **automatically create a verified pre-migration backup snapshot** (`VACUUM INTO`).
4. Apply each migration inside a single transaction; roll back cleanly on failure and block app launch with a clear recovery prompt if corrupted.
5. Never alter an already-released migration file—checksum verification detects drift in tests and production.

### Cloud PostgreSQL Migrations (`axion-cloud-store`)
1. Managed via `sqlx migrate` (embedded forward-only migrations).
2. Prefer **expand-and-contract** migrations so rolling API deployments remain compatible with older desktop clients during staged rollouts.
3. Every tenant-scoped table enables **`ALTER TABLE ... ENABLE ROW LEVEL SECURITY;`** in the same migration that creates the table.
