-- ============================================================================
-- Migration 0012: Part 3 — Purchase & Supplier Management Completion
-- Forward-only migration; preserves historical migrations 0001-0011 intact.
-- Only adds genuinely new columns not already present in migrations 0001/0004.
-- ============================================================================

-- 1. Add genuinely new commercial profile fields to suppliers.
ALTER TABLE suppliers ADD COLUMN website             TEXT;
ALTER TABLE suppliers ADD COLUMN billing_address     TEXT;
ALTER TABLE suppliers ADD COLUMN shipping_address    TEXT;
ALTER TABLE suppliers ADD COLUMN credit_limit_minor  INTEGER NOT NULL DEFAULT 0 CHECK (credit_limit_minor >= 0);
ALTER TABLE suppliers ADD COLUMN lead_time_days      INTEGER NOT NULL DEFAULT 0 CHECK (lead_time_days >= 0);

-- 2. Supplier-specific product catalogue & purchasing metadata.
CREATE TABLE supplier_products (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    supplier_id         BLOB    NOT NULL REFERENCES suppliers(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    supplier_sku        TEXT,
    moq_scaled          INTEGER NOT NULL DEFAULT 10000 CHECK (moq_scaled > 0),
    lead_time_days      INTEGER NOT NULL DEFAULT 0 CHECK (lead_time_days >= 0),
    last_price_minor    INTEGER NOT NULL DEFAULT 0 CHECK (last_price_minor >= 0),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    is_preferred        INTEGER NOT NULL DEFAULT 0 CHECK (is_preferred IN (0, 1)),
    notes               TEXT,
    updated_at          INTEGER NOT NULL,
    UNIQUE (business_id, supplier_id, product_id)
) STRICT;

CREATE INDEX idx_supplier_products_lookup
    ON supplier_products (business_id, product_id, is_preferred DESC);
