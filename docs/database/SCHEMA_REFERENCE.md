# Schema Reference — Migration v1 (`0001_initial_schema.sql`)

All tables are declared `STRICT` with explicit `CHECK`, `UNIQUE`, and `FOREIGN KEY` constraints.

## Encoding Conventions
- **Entity IDs:** `BLOB` (16 bytes, UUIDv7)
- **Money:** `INTEGER` (signed 64-bit minor currency units, never `REAL`)
- **Quantities:** `INTEGER` (fixed-point `qty × 10,000`, 4 decimal places)
- **Tax / Discount Rates:** `INTEGER` basis points (`100 bps = 1.00%`)
- **Timestamps:** `INTEGER` (UTC Unix epoch milliseconds)

## Implemented Tables (25 Total Including Infrastructure)

| Domain | Table | Purpose & Key Constraints |
|---|---|---|
| **Infrastructure** | `schema_migrations` | Tracks applied migration version, name, SHA-256 checksum, `applied_at` |
| **Business** | `businesses` | Root business/tenant record (`default_currency`, `timezone`) |
| **Business** | `business_settings` | Tax default bps, rounding mode, invoice prefix, optimistic `version` |
| **Business** | `devices` | Registered PCs (`UNIQUE(business_id, device_code)`) |
| **Business** | `user_roles` | `OWNER`, `MANAGER`, `CASHIER`, `INVENTORY_CLERK` |
| **Business** | `users` | Local operator accounts (`UNIQUE(business_id, username)`) |
| **Catalogue** | `categories` | Hierarchical product categories (self-referencing `parent_id`) |
| **Catalogue** | `brands` | Product brands (`UNIQUE(business_id, name)`) |
| **Catalogue** | `units` | Measurement units (`allow_fractional` flag) |
| **Catalogue** | `products` | Products (`UNIQUE(business_id, sku)`, partial barcode index, non-negative prices/tax) |
| **Parties** | `customers` | Customer directory (`credit_limit_minor >= 0`) |
| **Parties** | `suppliers` | Supplier directory |
| **Inventory** | `stock_movements` | **Immutable append-only ledger** (`BEFORE UPDATE/DELETE` abort triggers) |
| **Inventory** | `stock_balances` | Materialized on-hand projection updated atomically with `stock_movements` |
| **Purchasing** | `purchase_records` | Supplier purchase headers (`UNIQUE(business_id, document_number)`) |
| **Purchasing** | `purchase_items` | Purchase line snapshots |
| **Sales** | `sales` | Invoices (`BEFORE UPDATE/DELETE` abort triggers when `status = 'FINALIZED'`) |
| **Sales** | `sale_items` | Immutable line snapshots (includes `unit_cost_snapshot_minor`) |
| **Sales** | `payments` | **Immutable append-only** split/partial tenders (`IN` / `OUT`) |
| **Returns** | `returns` | Customer return headers referencing `sales(id)` |
| **Returns** | `return_items` | Line-level return references to `sale_items(id)` + `restock_flag` |
| **Returns** | `refunds` | **Immutable append-only** refund disbursements |
| **Audit** | `audit_logs` | **Immutable append-only** security & compliance log |
| **Sync Ready** | `sync_outbox` | Transactional outbox (`seq_id`, `event_id`, `idempotency_key`, partial pending index) |
| **Sync Ready** | `sync_cursors` | Last applied server cursor per `(business_id, stream_name)` |

## Note on Tax Compliance
Tax-rate and tax-amount columns store exact integer values for billing calculation. AXION Inventory does **not** claim statutory GST compliance merely because tax columns exist.
