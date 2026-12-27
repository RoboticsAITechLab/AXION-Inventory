-- Batch 07 Gap Closure: Customer-Specific Per-SKU Pricing Override Matrix
-- Forward-only, STRICT table using integer minor units only.

CREATE TABLE customer_sku_prices (
    id                BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id       BLOB    NOT NULL REFERENCES businesses(id),
    customer_id       BLOB    NOT NULL REFERENCES customers(id),
    product_id        BLOB    NOT NULL REFERENCES products(id),
    pricing_type      TEXT    NOT NULL CHECK (pricing_type IN ('FIXED_PRICE', 'DISCOUNT_PERCENT')),
    fixed_price_minor INTEGER CHECK (fixed_price_minor IS NULL OR fixed_price_minor >= 0),
    discount_bps      INTEGER NOT NULL DEFAULT 0 CHECK (discount_bps >= 0 AND discount_bps <= 10000),
    currency_code     TEXT    NOT NULL CHECK (length(currency_code) = 3),
    effective_from_ms INTEGER,
    effective_to_ms   INTEGER,
    is_active         INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at        INTEGER NOT NULL,
    updated_at        INTEGER NOT NULL
) STRICT;

-- Prevent duplicate active pricing rules for the same customer and SKU.
CREATE UNIQUE INDEX uq_active_customer_sku_price
    ON customer_sku_prices (business_id, customer_id, product_id)
    WHERE is_active = 1;

CREATE INDEX idx_cust_sku_price_lookup
    ON customer_sku_prices (business_id, customer_id, product_id, is_active);
