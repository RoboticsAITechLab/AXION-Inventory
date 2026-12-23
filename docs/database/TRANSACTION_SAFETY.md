# Transaction Safety & Immutability

## Explicit Write Transactions
All write operations execute through `Database::with_write_tx`, which starts a `BEGIN IMMEDIATE` transaction:
- Acquires the reserved write lock up front, avoiding lazy read-to-write lock upgrade `SQLITE_BUSY` deadlocks.
- Automatically rolls back if the closure returns `Err` or panics.
- Keeps business calculations (`axion-domain`) outside the lock window.

## Atomic Stock Ledger Updates
`record_stock_movement` inserts into `stock_movements` and upserts `stock_balances` inside the caller's single `BEGIN IMMEDIATE` transaction. A stock balance can never diverge from its ledger, and `sum_ledger_balance` provides an authoritative reconciliation query summing `stock_movements.quantity_delta_scaled`.

## Database-Level Immutability Triggers
SQLite `BEFORE UPDATE` and `BEFORE DELETE` triggers enforce append-only history on:
- `stock_movements`
- `sales` (whenever `OLD.status = 'FINALIZED'`)
- `payments`
- `refunds`
- `audit_logs`

Corrections must use compensating records (adjustments, returns, reversals, refunds).
