-- ============================================================================
-- Migration 0011: Multi-Line Non-Restocked Return Tracking &
--                 Warehouse-Level FIFO Cost-Layer Ownership
-- Forward-only migration; preserves historical migrations 0001-0010 intact.
-- Legacy business-level FIFO layers keep warehouse_id = NULL (never fabricated).
-- ============================================================================

-- 1. Extend inventory_valuation_layers with warehouse ownership & transfer lineage.
ALTER TABLE inventory_valuation_layers
    ADD COLUMN warehouse_id BLOB REFERENCES warehouses(id);

ALTER TABLE inventory_valuation_layers
    ADD COLUMN source_type TEXT NOT NULL DEFAULT 'GRN'
        CHECK (source_type IN ('GRN', 'TRANSFER_IN', 'OPENING_STOCK', 'ADJUSTMENT', 'LEGACY'));

ALTER TABLE inventory_valuation_layers
    ADD COLUMN source_layer_id BLOB REFERENCES inventory_valuation_layers(id);

ALTER TABLE inventory_valuation_layers
    ADD COLUMN status TEXT NOT NULL DEFAULT 'OPEN'
        CHECK (status IN ('OPEN', 'EXHAUSTED', 'UNALLOCATED'));

CREATE INDEX idx_valuation_layers_warehouse_fifo
    ON inventory_valuation_layers (business_id, warehouse_id, product_id, received_at ASC, id ASC);

-- Mark pre-existing business-level layers honestly as UNALLOCATED (never guessed).
UPDATE inventory_valuation_layers
SET status = 'UNALLOCATED',
    source_type = 'LEGACY'
WHERE warehouse_id IS NULL;

-- 2. Track every FIFO cost-layer transfer between warehouses atomically.
CREATE TABLE inventory_valuation_layer_transfers (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    transfer_id             BLOB    NOT NULL REFERENCES warehouse_transfers(id),
    product_id              BLOB    NOT NULL REFERENCES products(id),
    from_warehouse_id       BLOB    NOT NULL REFERENCES warehouses(id),
    to_warehouse_id         BLOB    NOT NULL REFERENCES warehouses(id),
    source_layer_id         BLOB    NOT NULL REFERENCES inventory_valuation_layers(id),
    dest_layer_id           BLOB    NOT NULL REFERENCES inventory_valuation_layers(id),
    qty_transferred_scaled  INTEGER NOT NULL CHECK (qty_transferred_scaled > 0),
    unit_cost_minor         INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    currency_code           TEXT    NOT NULL CHECK (length(currency_code) = 3),
    transferred_at          INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_layer_transfers_business
    ON inventory_valuation_layer_transfers (business_id, product_id, transferred_at DESC);

CREATE INDEX idx_layer_transfers_transfer
    ON inventory_valuation_layer_transfers (business_id, transfer_id);

-- 3. Track warehouse on sales_fulfilments (nullable for pre-v11 historical shipments).
ALTER TABLE sales_fulfilments
    ADD COLUMN warehouse_id BLOB REFERENCES warehouses(id);

-- 4. Track warehouse on goods_receipts (nullable for pre-v11 historical receipts).
ALTER TABLE goods_receipts
    ADD COLUMN warehouse_id BLOB REFERENCES warehouses(id);

-- 5. Separate business return tracking from physical FIFO layer restoration.
-- Every accepted return line (restocked OR non-restocked) inserts one row here,
-- ensuring accurate remaining returnable quantities and preventing double returns.
CREATE TABLE sales_return_line_links (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    return_id           BLOB    NOT NULL REFERENCES returns(id),
    return_item_id      BLOB    NOT NULL REFERENCES return_items(id),
    fulfilment_id       BLOB    NOT NULL REFERENCES sales_fulfilments(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    quantity_scaled     INTEGER NOT NULL CHECK (quantity_scaled > 0),
    refund_minor        INTEGER NOT NULL CHECK (refund_minor >= 0),
    restock_flag        INTEGER NOT NULL CHECK (restock_flag IN (0, 1)),
    idempotency_key     TEXT,
    created_at          INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_sales_return_links_fulfilment
    ON sales_return_line_links (business_id, fulfilment_id, product_id);

CREATE INDEX idx_sales_return_links_return
    ON sales_return_line_links (business_id, return_id);

-- 6. Document-level idempotency table for multi-line sales returns.
CREATE TABLE sales_return_idempotency (
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    idempotency_key     TEXT    NOT NULL,
    return_id           BLOB    NOT NULL REFERENCES returns(id),
    doc_number          TEXT    NOT NULL,
    created_at          INTEGER NOT NULL,
    PRIMARY KEY (business_id, idempotency_key)
) STRICT;
