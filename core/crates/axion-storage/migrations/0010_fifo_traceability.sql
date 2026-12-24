-- ============================================================================
-- Migration 0010: FIFO Cost-Layer Consumption & Sales Return Traceability
-- Tracks exact per-layer FIFO consumption for every sales fulfilment and
-- exact per-layer restoration for every restocked sales return.
-- Forward-only migration; preserves historical migrations 0001-0009 intact.
-- ============================================================================

-- Records which FIFO cost layer(s) were consumed by each sales fulfilment.
CREATE TABLE inventory_valuation_layer_consumptions (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    fulfilment_id           BLOB    NOT NULL REFERENCES sales_fulfilments(id),
    product_id              BLOB    NOT NULL REFERENCES products(id),
    layer_id                BLOB    NOT NULL REFERENCES inventory_valuation_layers(id),
    qty_consumed_scaled     INTEGER NOT NULL CHECK (qty_consumed_scaled > 0),
    qty_returned_scaled     INTEGER NOT NULL DEFAULT 0 CHECK (qty_returned_scaled >= 0 AND qty_returned_scaled <= qty_consumed_scaled),
    unit_cost_minor         INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    currency_code           TEXT    NOT NULL CHECK (length(currency_code) = 3),
    consumed_at             INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_layer_consumptions_fulfilment
    ON inventory_valuation_layer_consumptions (business_id, fulfilment_id, product_id);

CREATE INDEX idx_layer_consumptions_product
    ON inventory_valuation_layer_consumptions (business_id, product_id, consumed_at DESC);

-- Records exact FIFO layer restorations performed by sales returns.
CREATE TABLE inventory_valuation_layer_returns (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    return_id               BLOB    NOT NULL REFERENCES returns(id),
    fulfilment_id           BLOB    REFERENCES sales_fulfilments(id),
    consumption_id          BLOB    REFERENCES inventory_valuation_layer_consumptions(id),
    layer_id                BLOB    REFERENCES inventory_valuation_layers(id),
    product_id              BLOB    NOT NULL REFERENCES products(id),
    qty_restored_scaled     INTEGER NOT NULL CHECK (qty_restored_scaled > 0),
    unit_cost_minor         INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    currency_code           TEXT    NOT NULL CHECK (length(currency_code) = 3),
    idempotency_key         TEXT,
    returned_at             INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX idx_layer_returns_idem
    ON inventory_valuation_layer_returns (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE INDEX idx_layer_returns_return
    ON inventory_valuation_layer_returns (business_id, return_id);
