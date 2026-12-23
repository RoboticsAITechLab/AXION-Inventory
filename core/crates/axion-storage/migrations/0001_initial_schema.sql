-- ============================================================================
-- AXION Inventory — Phase 1 Initial Schema (v1)
-- SQLite STRICT tables with foreign keys, CHECK constraints, indexes,
-- and immutability triggers for audit-grade inventory and billing records.
--
-- Conventions:
--   * Entity IDs:   16-byte BLOB (UUIDv7 generated locally offline)
--   * Money:        INTEGER (signed 64-bit minor currency units, NEVER float)
--   * Quantities:   INTEGER (fixed-point scaled by 10,000 -> 4 decimal places)
--   * Timestamps:   INTEGER (UTC Unix epoch milliseconds)
--   * Tax/Discount: INTEGER basis points (100 bps = 1.00%)
-- ============================================================================

-- ----------------------------------------------------------------------------
-- 1. Business & Configuration
-- ----------------------------------------------------------------------------
CREATE TABLE businesses (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    name                TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    legal_name          TEXT,
    tax_identifier      TEXT,
    default_currency    TEXT    NOT NULL CHECK (length(default_currency) = 3),
    timezone            TEXT    NOT NULL DEFAULT 'UTC',
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL
) STRICT;

CREATE TABLE business_settings (
    business_id             BLOB    PRIMARY KEY REFERENCES businesses(id),
    default_tax_rate_bps    INTEGER NOT NULL DEFAULT 0 CHECK (default_tax_rate_bps >= 0 AND default_tax_rate_bps <= 10000),
    rounding_mode           TEXT    NOT NULL DEFAULT 'HALF_EVEN' CHECK (rounding_mode IN ('HALF_EVEN', 'HALF_AWAY_FROM_ZERO')),
    invoice_prefix          TEXT    NOT NULL DEFAULT 'INV',
    receipt_footer          TEXT,
    version                 INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at              INTEGER NOT NULL
) STRICT;

CREATE TABLE devices (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    device_code     TEXT    NOT NULL CHECK (length(trim(device_code)) > 0),
    label           TEXT    NOT NULL,
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at      INTEGER NOT NULL,
    last_seen_at    INTEGER NOT NULL,
    UNIQUE (business_id, device_code)
) STRICT;

CREATE TABLE user_roles (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    code            TEXT    NOT NULL CHECK (code IN ('OWNER', 'MANAGER', 'CASHIER', 'INVENTORY_CLERK')),
    display_name    TEXT    NOT NULL,
    created_at      INTEGER NOT NULL,
    UNIQUE (business_id, code)
) STRICT;

CREATE TABLE users (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    role_id         BLOB    NOT NULL REFERENCES user_roles(id),
    username        TEXT    NOT NULL CHECK (length(trim(username)) > 0),
    display_name    TEXT    NOT NULL,
    password_hash   TEXT    NOT NULL,
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    UNIQUE (business_id, username)
) STRICT;

-- ----------------------------------------------------------------------------
-- 2. Product Catalogue
-- ----------------------------------------------------------------------------
CREATE TABLE categories (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    parent_id       BLOB    REFERENCES categories(id),
    name            TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    version         INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    deleted_at      INTEGER
) STRICT;

CREATE TABLE brands (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    name            TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    version         INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    deleted_at      INTEGER,
    UNIQUE (business_id, name)
) STRICT;

CREATE TABLE units (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    code                TEXT    NOT NULL CHECK (length(trim(code)) > 0),
    name                TEXT    NOT NULL,
    allow_fractional    INTEGER NOT NULL DEFAULT 0 CHECK (allow_fractional IN (0, 1)),
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, code)
) STRICT;

CREATE TABLE products (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    category_id             BLOB    REFERENCES categories(id),
    brand_id                BLOB    REFERENCES brands(id),
    unit_id                 BLOB    NOT NULL REFERENCES units(id),
    sku                     TEXT    NOT NULL CHECK (length(trim(sku)) > 0),
    barcode                 TEXT,
    name                    TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    currency_code           TEXT    NOT NULL CHECK (length(currency_code) = 3),
    cost_price_minor        INTEGER NOT NULL DEFAULT 0 CHECK (cost_price_minor >= 0),
    sale_price_minor        INTEGER NOT NULL DEFAULT 0 CHECK (sale_price_minor >= 0),
    tax_rate_bps            INTEGER NOT NULL DEFAULT 0 CHECK (tax_rate_bps >= 0 AND tax_rate_bps <= 10000),
    reorder_level_scaled    INTEGER NOT NULL DEFAULT 0 CHECK (reorder_level_scaled >= 0),
    is_active               INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    version                 INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at              INTEGER NOT NULL,
    updated_at              INTEGER NOT NULL,
    deleted_at              INTEGER,
    UNIQUE (business_id, sku)
) STRICT;

CREATE INDEX idx_products_barcode ON products (business_id, barcode) WHERE barcode IS NOT NULL;
CREATE INDEX idx_products_active_name ON products (business_id, is_active, name);
CREATE INDEX idx_products_category ON products (business_id, category_id);

-- ----------------------------------------------------------------------------
-- 3. Business Parties
-- ----------------------------------------------------------------------------
CREATE TABLE customers (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    name                TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    phone               TEXT,
    email               TEXT,
    tax_identifier      TEXT,
    address             TEXT,
    credit_limit_minor  INTEGER NOT NULL DEFAULT 0 CHECK (credit_limit_minor >= 0),
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    version             INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL,
    deleted_at          INTEGER
) STRICT;

CREATE INDEX idx_customers_name ON customers (business_id, name);
CREATE INDEX idx_customers_phone ON customers (business_id, phone) WHERE phone IS NOT NULL;

CREATE TABLE suppliers (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    name            TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    contact_name    TEXT,
    phone           TEXT,
    email           TEXT,
    tax_identifier  TEXT,
    address         TEXT,
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    version         INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    deleted_at      INTEGER
) STRICT;

CREATE INDEX idx_suppliers_name ON suppliers (business_id, name);

-- ----------------------------------------------------------------------------
-- 4. Inventory Ledger (Immutable) & Materialized Stock Projection
-- ----------------------------------------------------------------------------
CREATE TABLE stock_movements (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    product_id              BLOB    NOT NULL REFERENCES products(id),
    movement_type           TEXT    NOT NULL CHECK (movement_type IN (
                                'OPENING_STOCK',
                                'PURCHASE_RECEIPT',
                                'SALE',
                                'CUSTOMER_RETURN',
                                'SUPPLIER_RETURN',
                                'STOCK_ADJUSTMENT',
                                'DAMAGED_GOODS',
                                'EXPIRED_GOODS'
                            )),
    quantity_delta_scaled   INTEGER NOT NULL CHECK (quantity_delta_scaled != 0),
    unit_cost_minor         INTEGER CHECK (unit_cost_minor IS NULL OR unit_cost_minor >= 0),
    source_document_type    TEXT    NOT NULL,
    source_document_id      BLOB    CHECK (source_document_id IS NULL OR length(source_document_id) = 16),
    device_id               BLOB    REFERENCES devices(id),
    actor_user_id           BLOB    REFERENCES users(id),
    reason                  TEXT,
    created_at              INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_stock_movements_product_time ON stock_movements (business_id, product_id, created_at DESC);
CREATE INDEX idx_stock_movements_source ON stock_movements (source_document_type, source_document_id);

-- Enforce strict append-only immutability on stock_movements.
CREATE TRIGGER trg_stock_movements_no_update
BEFORE UPDATE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock_movements is immutable; insert a compensating movement instead');
END;

CREATE TRIGGER trg_stock_movements_no_delete
BEFORE DELETE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock_movements is immutable; deletion is forbidden');
END;

-- Materialized on-hand projection updated atomically with stock_movements.
-- Can be audited/rebuilt at any time from SUM(stock_movements.quantity_delta_scaled).
CREATE TABLE stock_balances (
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    product_id              BLOB    NOT NULL REFERENCES products(id),
    on_hand_scaled          INTEGER NOT NULL DEFAULT 0,
    last_movement_id        BLOB    NOT NULL REFERENCES stock_movements(id),
    updated_at              INTEGER NOT NULL,
    PRIMARY KEY (business_id, product_id)
) STRICT;

-- ----------------------------------------------------------------------------
-- 5. Purchasing
-- ----------------------------------------------------------------------------
CREATE TABLE purchase_records (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    supplier_id         BLOB    NOT NULL REFERENCES suppliers(id),
    document_number     TEXT    NOT NULL CHECK (length(trim(document_number)) > 0),
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'FINALIZED', 'CANCELLED')),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    subtotal_minor      INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    discount_minor      INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    tax_minor           INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    total_minor         INTEGER NOT NULL CHECK (total_minor >= 0),
    device_id           BLOB    REFERENCES devices(id),
    actor_user_id       BLOB    REFERENCES users(id),
    notes               TEXT,
    finalized_at        INTEGER,
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, document_number)
) STRICT;

CREATE INDEX idx_purchases_supplier ON purchase_records (business_id, supplier_id, created_at DESC);

CREATE TABLE purchase_items (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    purchase_id             BLOB    NOT NULL REFERENCES purchase_records(id),
    product_id              BLOB    NOT NULL REFERENCES products(id),
    product_name_snapshot   TEXT    NOT NULL,
    quantity_scaled         INTEGER NOT NULL CHECK (quantity_scaled > 0),
    unit_cost_minor         INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    tax_rate_bps            INTEGER NOT NULL DEFAULT 0 CHECK (tax_rate_bps >= 0 AND tax_rate_bps <= 10000),
    line_tax_minor          INTEGER NOT NULL DEFAULT 0 CHECK (line_tax_minor >= 0),
    line_total_minor        INTEGER NOT NULL CHECK (line_total_minor >= 0)
) STRICT;

-- ----------------------------------------------------------------------------
-- 6. Sales & Payments (Immutable Once Finalized)
-- ----------------------------------------------------------------------------
CREATE TABLE sales (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    customer_id         BLOB    REFERENCES customers(id),
    document_number     TEXT    NOT NULL CHECK (length(trim(document_number)) > 0),
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'FINALIZED', 'REVERSED')),
    reverses_sale_id    BLOB    REFERENCES sales(id),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    subtotal_minor      INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    discount_minor      INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    tax_minor           INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    total_minor         INTEGER NOT NULL CHECK (total_minor >= 0),
    device_id           BLOB    REFERENCES devices(id),
    actor_user_id       BLOB    REFERENCES users(id),
    finalized_at        INTEGER,
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, document_number)
) STRICT;

CREATE INDEX idx_sales_finalized_at ON sales (business_id, finalized_at DESC);
CREATE INDEX idx_sales_customer ON sales (business_id, customer_id, created_at DESC);

CREATE TRIGGER trg_sales_no_update_finalized
BEFORE UPDATE ON sales
WHEN OLD.status = 'FINALIZED'
BEGIN
    SELECT RAISE(ABORT, 'finalized sales are immutable; create a reversal or return instead');
END;

CREATE TRIGGER trg_sales_no_delete_finalized
BEFORE DELETE ON sales
WHEN OLD.status = 'FINALIZED'
BEGIN
    SELECT RAISE(ABORT, 'finalized sales cannot be deleted');
END;

CREATE TABLE sale_items (
    id                          BLOB    PRIMARY KEY CHECK (length(id) = 16),
    sale_id                     BLOB    NOT NULL REFERENCES sales(id),
    product_id                  BLOB    NOT NULL REFERENCES products(id),
    sku_snapshot                TEXT    NOT NULL,
    product_name_snapshot       TEXT    NOT NULL,
    quantity_scaled             INTEGER NOT NULL CHECK (quantity_scaled > 0),
    unit_price_minor            INTEGER NOT NULL CHECK (unit_price_minor >= 0),
    unit_cost_snapshot_minor    INTEGER NOT NULL DEFAULT 0 CHECK (unit_cost_snapshot_minor >= 0),
    discount_minor              INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    tax_rate_bps                INTEGER NOT NULL DEFAULT 0 CHECK (tax_rate_bps >= 0 AND tax_rate_bps <= 10000),
    line_tax_minor              INTEGER NOT NULL DEFAULT 0 CHECK (line_tax_minor >= 0),
    line_total_minor            INTEGER NOT NULL CHECK (line_total_minor >= 0)
) STRICT;

CREATE INDEX idx_sale_items_sale ON sale_items (sale_id);

CREATE TABLE payments (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    direction           TEXT    NOT NULL CHECK (direction IN ('IN', 'OUT')),
    reference_type      TEXT    NOT NULL CHECK (reference_type IN ('SALE', 'PURCHASE', 'CUSTOMER_ACCOUNT', 'SUPPLIER_ACCOUNT')),
    reference_id        BLOB    NOT NULL CHECK (length(reference_id) = 16),
    method              TEXT    NOT NULL CHECK (method IN ('CASH', 'CARD', 'BANK_TRANSFER', 'WALLET_UPI', 'STORE_CREDIT')),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    amount_minor        INTEGER NOT NULL CHECK (amount_minor > 0),
    tendered_minor      INTEGER CHECK (tendered_minor IS NULL OR tendered_minor >= 0),
    change_minor        INTEGER CHECK (change_minor IS NULL OR change_minor >= 0),
    external_ref        TEXT,
    device_id           BLOB    REFERENCES devices(id),
    actor_user_id       BLOB    REFERENCES users(id),
    created_at          INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_payments_ref ON payments (reference_type, reference_id);
CREATE INDEX idx_payments_time ON payments (business_id, created_at DESC);

CREATE TRIGGER trg_payments_no_update
BEFORE UPDATE ON payments
BEGIN
    SELECT RAISE(ABORT, 'payments are immutable; record a reversal/refund instead');
END;

CREATE TRIGGER trg_payments_no_delete
BEFORE DELETE ON payments
BEGIN
    SELECT RAISE(ABORT, 'payments are immutable; deletion is forbidden');
END;

-- ----------------------------------------------------------------------------
-- 7. Returns & Refunds
-- ----------------------------------------------------------------------------
CREATE TABLE returns (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    sale_id             BLOB    NOT NULL REFERENCES sales(id),
    document_number     TEXT    NOT NULL CHECK (length(trim(document_number)) > 0),
    reason              TEXT,
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    total_return_minor  INTEGER NOT NULL CHECK (total_return_minor >= 0),
    device_id           BLOB    REFERENCES devices(id),
    actor_user_id       BLOB    REFERENCES users(id),
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, document_number)
) STRICT;

CREATE TABLE return_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    return_id           BLOB    NOT NULL REFERENCES returns(id),
    sale_item_id        BLOB    NOT NULL REFERENCES sale_items(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    quantity_scaled     INTEGER NOT NULL CHECK (quantity_scaled > 0),
    refund_minor        INTEGER NOT NULL CHECK (refund_minor >= 0),
    restock_flag        INTEGER NOT NULL DEFAULT 1 CHECK (restock_flag IN (0, 1))
) STRICT;

CREATE TABLE refunds (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    return_id       BLOB    NOT NULL REFERENCES returns(id),
    method          TEXT    NOT NULL CHECK (method IN ('CASH', 'CARD', 'BANK_TRANSFER', 'WALLET_UPI', 'STORE_CREDIT')),
    currency_code   TEXT    NOT NULL CHECK (length(currency_code) = 3),
    amount_minor    INTEGER NOT NULL CHECK (amount_minor > 0),
    device_id       BLOB    REFERENCES devices(id),
    actor_user_id   BLOB    REFERENCES users(id),
    created_at      INTEGER NOT NULL
) STRICT;

CREATE TRIGGER trg_refunds_no_update
BEFORE UPDATE ON refunds
BEGIN
    SELECT RAISE(ABORT, 'refunds are immutable');
END;

CREATE TRIGGER trg_refunds_no_delete
BEFORE DELETE ON refunds
BEGIN
    SELECT RAISE(ABORT, 'refunds are immutable');
END;

-- ----------------------------------------------------------------------------
-- 8. Audit Logs (Immutable)
-- ----------------------------------------------------------------------------
CREATE TABLE audit_logs (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    actor_user_id   BLOB    REFERENCES users(id),
    device_id       BLOB    REFERENCES devices(id),
    action          TEXT    NOT NULL,
    entity_type     TEXT    NOT NULL,
    entity_id       BLOB    CHECK (entity_id IS NULL OR length(entity_id) = 16),
    summary_json    TEXT,
    correlation_id  TEXT,
    created_at      INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_audit_entity ON audit_logs (entity_type, entity_id, created_at DESC);
CREATE INDEX idx_audit_actor ON audit_logs (business_id, actor_user_id, created_at DESC);

CREATE TRIGGER trg_audit_logs_no_update
BEFORE UPDATE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs is immutable');
END;

CREATE TRIGGER trg_audit_logs_no_delete
BEFORE DELETE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs is immutable');
END;

-- ----------------------------------------------------------------------------
-- 9. Synchronization Readiness (No Cloud Sync Worker in Phase 1)
-- ----------------------------------------------------------------------------
CREATE TABLE sync_outbox (
    seq_id          INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id        BLOB    NOT NULL UNIQUE CHECK (length(event_id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    idempotency_key TEXT    NOT NULL UNIQUE,
    event_type      TEXT    NOT NULL,
    entity_type     TEXT    NOT NULL,
    entity_id       BLOB    NOT NULL CHECK (length(entity_id) = 16),
    payload_json    TEXT    NOT NULL,
    status          TEXT    NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'IN_FLIGHT', 'ACKED', 'FAILED_RETRYABLE', 'REJECTED')),
    attempt_count   INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    next_retry_at   INTEGER,
    last_error      TEXT,
    created_at      INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_sync_outbox_pending ON sync_outbox (status, seq_id)
WHERE status IN ('PENDING', 'FAILED_RETRYABLE');

CREATE TABLE sync_cursors (
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    stream_name         TEXT    NOT NULL,
    last_server_seq     INTEGER NOT NULL DEFAULT 0 CHECK (last_server_seq >= 0),
    updated_at          INTEGER NOT NULL,
    PRIMARY KEY (business_id, stream_name)
) STRICT;
