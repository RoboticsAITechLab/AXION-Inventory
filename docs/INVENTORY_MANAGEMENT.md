# Inventory Management Architecture (Phase 4)

## Ledger Model & Policy Neutrality
- **`stock_movements` is strictly append-only** (enforced by SQLite `BEFORE UPDATE/DELETE` abort triggers).
- **`stock_balances` is a materialized projection** updated atomically inside the same `BEGIN IMMEDIATE` transaction as every ledger insert and audit log row.
- **Unresolved policies are NOT silently hardcoded:**
  - **Valuation (FIFO vs Weighted Average):** No valuation figure is fabricated or calculated on the Inventory screen.
  - **Negative-stock policy:** `stock_balances.on_hand_scaled` omits `CHECK (on_hand_scaled >= 0)`; manual Stock-Out is policy-neutral pending stakeholder approval.

## Migration v3 (`0003_inventory_management.sql`)
- Adds `previous_quantity_scaled`, `resulting_quantity_scaled`, and `idempotency_key` to `stock_movements`.
- Partial unique index `idx_stock_movements_idempotency` prevents duplicate submissions per `(business_id, idempotency_key)`.
- Partial unique index `idx_stock_movements_single_opening` prevents duplicate `OPENING_STOCK` entries per `(business_id, product_id)`.
- Query indexes for `(business_id, created_at DESC)`, `(business_id, movement_type, created_at DESC)`, and `(business_id, on_hand_scaled)`.

## Stock Status Calculation (`axion_domain::inventory::StockStatus`)
- `on_hand <= 0` → `OUT_OF_STOCK`
- `reorder_level > 0 && on_hand <= reorder_level` → `LOW_STOCK`
- otherwise (including when `reorder_level == 0` and `on_hand > 0`) → `IN_STOCK`

## Reconciliation
`reconcile_inventory` compares `stock_balances.on_hand_scaled` against `SUM(stock_movements.quantity_delta_scaled)` across all products and reports discrepancies read-only without mutating historical records.
