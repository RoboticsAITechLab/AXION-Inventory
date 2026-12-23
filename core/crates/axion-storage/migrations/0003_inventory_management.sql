-- ============================================================================
-- AXION Inventory — Migration v3: Inventory Management Enhancements
-- Forward-only migration extending Phase 1 & Phase 3 schemas without altering
-- historical migrations (0001, 0002).
--
-- Policy-neutrality:
--   * No CHECK (on_hand_scaled >= 0) is added (negative-stock policy unresolved).
--   * No FIFO / Weighted Average valuation tables are created (valuation unresolved).
-- ============================================================================

-- Track before/after stock snapshot on every new ledger entry and support
-- idempotent request deduplication on retried UI/API submissions.
ALTER TABLE stock_movements ADD COLUMN previous_quantity_scaled INTEGER;
ALTER TABLE stock_movements ADD COLUMN resulting_quantity_scaled INTEGER;
ALTER TABLE stock_movements ADD COLUMN idempotency_key TEXT;

-- Prevent duplicate submissions sharing the same idempotency key per business.
CREATE UNIQUE INDEX idx_stock_movements_idempotency
    ON stock_movements (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

-- Prevent accidental duplicate OPENING_STOCK entries for the same product.
CREATE UNIQUE INDEX idx_stock_movements_single_opening
    ON stock_movements (business_id, product_id)
    WHERE movement_type = 'OPENING_STOCK';

-- Query-pattern indexes for inventory history filtering and alerts.
CREATE INDEX idx_stock_movements_business_time
    ON stock_movements (business_id, created_at DESC);

CREATE INDEX idx_stock_movements_business_type_time
    ON stock_movements (business_id, movement_type, created_at DESC);

CREATE INDEX idx_stock_balances_business_onhand
    ON stock_balances (business_id, on_hand_scaled);
