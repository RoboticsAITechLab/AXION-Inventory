-- ============================================================================
-- AXION Inventory — Migration v8: Multi-Warehouse Management, Inter-Warehouse
-- Transfers & Physical Stock Verification (Cycle Counting)
--
-- Forward-only migration extending v1–v7 without altering historical migrations.
-- ============================================================================

-- 1. Warehouses / Storage Locations
CREATE TABLE warehouses (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    code            TEXT    NOT NULL CHECK (length(trim(code)) > 0),
    name            TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    address         TEXT,
    is_default      INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    UNIQUE (business_id, code)
) STRICT;

-- 2. Per-Warehouse Stock Allocation & Bin Location
CREATE TABLE warehouse_stock (
    warehouse_id    BLOB    NOT NULL REFERENCES warehouses(id),
    product_id      BLOB    NOT NULL REFERENCES products(id),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    quantity_scaled INTEGER NOT NULL DEFAULT 0,
    location_bin    TEXT,
    updated_at      INTEGER NOT NULL,
    PRIMARY KEY (warehouse_id, product_id)
) STRICT;

CREATE INDEX idx_warehouse_stock_business ON warehouse_stock (business_id, warehouse_id);

-- 3. Inter-Warehouse Transfers
CREATE TABLE warehouse_transfers (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    from_warehouse_id   BLOB    NOT NULL REFERENCES warehouses(id),
    to_warehouse_id     BLOB    NOT NULL REFERENCES warehouses(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    quantity_scaled     INTEGER NOT NULL CHECK (quantity_scaled > 0),
    status              TEXT    NOT NULL CHECK (status IN ('PENDING', 'COMPLETED', 'CANCELLED')),
    notes               TEXT,
    idempotency_key     TEXT,
    created_at          INTEGER NOT NULL,
    completed_at        INTEGER,
    CHECK (from_warehouse_id != to_warehouse_id),
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE UNIQUE INDEX idx_wh_transfers_idempotency
    ON warehouse_transfers (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

-- 4. Stock Verification (Physical Count) Sessions
CREATE TABLE stock_verifications (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    doc_number      TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    warehouse_id    BLOB    REFERENCES warehouses(id),
    status          TEXT    NOT NULL CHECK (status IN ('OPEN', 'POSTED', 'CANCELLED')),
    notes           TEXT,
    created_at      INTEGER NOT NULL,
    posted_at       INTEGER,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE TABLE stock_verification_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    verification_id     BLOB    NOT NULL REFERENCES stock_verifications(id) ON DELETE CASCADE,
    product_id          BLOB    NOT NULL REFERENCES products(id),
    expected_scaled     INTEGER NOT NULL,
    counted_scaled      INTEGER NOT NULL CHECK (counted_scaled >= 0),
    variance_scaled     INTEGER NOT NULL,
    notes               TEXT,
    UNIQUE (verification_id, product_id)
) STRICT;
