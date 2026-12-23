-- ============================================================================
-- AXION Inventory — Migration v4: Procurement, Suppliers, Sales & Billing
-- Forward-only migration extending v1–v3 without altering historical migrations.
--
-- Conventions preserved:
--   * Entity IDs:   16-byte BLOB (UUIDv7)
--   * Money:        INTEGER minor currency units (NEVER float)
--   * Quantities:   INTEGER fixed-point scaled by 10,000
--   * Rates:        INTEGER basis points (100 bps = 1.00%)
--   * Timestamps:   INTEGER UTC Unix epoch milliseconds
-- ============================================================================

-- 1. Concurrency-safe configurable document numbering
CREATE TABLE document_sequences (
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    doc_type        TEXT    NOT NULL,
    prefix          TEXT    NOT NULL CHECK (length(trim(prefix)) > 0),
    next_number     INTEGER NOT NULL DEFAULT 1 CHECK (next_number >= 1),
    padding         INTEGER NOT NULL DEFAULT 5 CHECK (padding >= 1 AND padding <= 12),
    updated_at      INTEGER NOT NULL,
    PRIMARY KEY (business_id, doc_type)
) STRICT;

-- 2. Extend existing suppliers & customers with rich master-data fields
ALTER TABLE suppliers ADD COLUMN supplier_code TEXT;
ALTER TABLE suppliers ADD COLUMN legal_name TEXT;
ALTER TABLE suppliers ADD COLUMN city TEXT;
ALTER TABLE suppliers ADD COLUMN state TEXT;
ALTER TABLE suppliers ADD COLUMN country TEXT;
ALTER TABLE suppliers ADD COLUMN postal_code TEXT;
ALTER TABLE suppliers ADD COLUMN payment_terms_days INTEGER NOT NULL DEFAULT 0;
ALTER TABLE suppliers ADD COLUMN currency_code TEXT;
ALTER TABLE suppliers ADD COLUMN bank_details TEXT;
ALTER TABLE suppliers ADD COLUMN notes TEXT;
ALTER TABLE suppliers ADD COLUMN deleted_at_note TEXT;

CREATE UNIQUE INDEX idx_suppliers_code_unique
    ON suppliers (business_id, supplier_code)
    WHERE supplier_code IS NOT NULL AND deleted_at IS NULL;

ALTER TABLE customers ADD COLUMN customer_code TEXT;
ALTER TABLE customers ADD COLUMN customer_type TEXT NOT NULL DEFAULT 'INDIVIDUAL' CHECK (customer_type IN ('INDIVIDUAL', 'BUSINESS'));
ALTER TABLE customers ADD COLUMN shipping_address TEXT;
ALTER TABLE customers ADD COLUMN payment_terms_days INTEGER NOT NULL DEFAULT 0;
ALTER TABLE customers ADD COLUMN currency_code TEXT;
ALTER TABLE customers ADD COLUMN notes TEXT;

CREATE UNIQUE INDEX idx_customers_code_unique
    ON customers (business_id, customer_code)
    WHERE customer_code IS NOT NULL AND deleted_at IS NULL;

-- 3. Purchase Requisitions
CREATE TABLE purchase_requisitions (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'REJECTED', 'CONVERTED')),
    expected_date_ms    INTEGER,
    justification       TEXT,
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE TABLE purchase_requisition_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    requisition_id      BLOB    NOT NULL REFERENCES purchase_requisitions(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    quantity_scaled     INTEGER NOT NULL CHECK (quantity_scaled > 0),
    notes               TEXT
) STRICT;

-- 4. Purchase Orders
CREATE TABLE purchase_orders (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    supplier_id         BLOB    NOT NULL REFERENCES suppliers(id),
    requisition_id      BLOB    REFERENCES purchase_requisitions(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'APPROVED', 'SENT', 'PARTIALLY_RECEIVED', 'COMPLETED', 'CANCELLED')),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    subtotal_minor      INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    discount_minor      INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    tax_minor           INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    shipping_minor      INTEGER NOT NULL DEFAULT 0 CHECK (shipping_minor >= 0),
    total_minor         INTEGER NOT NULL CHECK (total_minor >= 0),
    expected_date_ms    INTEGER,
    notes               TEXT,
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE INDEX idx_po_business_status ON purchase_orders (business_id, status, created_at DESC);
CREATE INDEX idx_po_supplier ON purchase_orders (business_id, supplier_id);

CREATE TABLE purchase_order_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    po_id               BLOB    NOT NULL REFERENCES purchase_orders(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    ordered_scaled      INTEGER NOT NULL CHECK (ordered_scaled > 0),
    received_scaled     INTEGER NOT NULL DEFAULT 0 CHECK (received_scaled >= 0),
    unit_cost_minor     INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    discount_bps        INTEGER NOT NULL DEFAULT 0 CHECK (discount_bps >= 0 AND discount_bps <= 10000),
    tax_rate_bps        INTEGER NOT NULL DEFAULT 0 CHECK (tax_rate_bps >= 0 AND tax_rate_bps <= 10000),
    line_tax_minor      INTEGER NOT NULL DEFAULT 0 CHECK (line_tax_minor >= 0),
    line_total_minor    INTEGER NOT NULL CHECK (line_total_minor >= 0)
) STRICT;

-- 5. Goods Received Notes (GRN)
CREATE TABLE goods_receipts (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    po_id                   BLOB    NOT NULL REFERENCES purchase_orders(id),
    supplier_id             BLOB    NOT NULL REFERENCES suppliers(id),
    doc_number              TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    supplier_delivery_ref   TEXT,
    delivery_date_ms        INTEGER NOT NULL,
    notes                   TEXT,
    idempotency_key         TEXT,
    created_at              INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE UNIQUE INDEX idx_grn_idempotency
    ON goods_receipts (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE TABLE goods_receipt_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    grn_id              BLOB    NOT NULL REFERENCES goods_receipts(id),
    po_item_id          BLOB    NOT NULL REFERENCES purchase_order_items(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    received_scaled     INTEGER NOT NULL CHECK (received_scaled >= 0),
    accepted_scaled     INTEGER NOT NULL CHECK (accepted_scaled >= 0),
    rejected_scaled     INTEGER NOT NULL DEFAULT 0 CHECK (rejected_scaled >= 0),
    damaged_scaled      INTEGER NOT NULL DEFAULT 0 CHECK (damaged_scaled >= 0),
    returned_scaled     INTEGER NOT NULL DEFAULT 0 CHECK (returned_scaled >= 0),
    batch_or_serial     TEXT,
    notes               TEXT
) STRICT;

-- 6. Purchase Returns (against GRN)
CREATE TABLE purchase_returns (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    grn_id              BLOB    NOT NULL REFERENCES goods_receipts(id),
    supplier_id         BLOB    NOT NULL REFERENCES suppliers(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    credit_total_minor  INTEGER NOT NULL CHECK (credit_total_minor >= 0),
    reason              TEXT    NOT NULL,
    idempotency_key     TEXT,
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE UNIQUE INDEX idx_purchase_returns_idempotency
    ON purchase_returns (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE TABLE purchase_return_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    return_id           BLOB    NOT NULL REFERENCES purchase_returns(id),
    grn_item_id         BLOB    NOT NULL REFERENCES goods_receipt_items(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    quantity_scaled     INTEGER NOT NULL CHECK (quantity_scaled > 0),
    unit_cost_minor     INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    line_total_minor    INTEGER NOT NULL CHECK (line_total_minor >= 0)
) STRICT;

-- 7. Purchase Invoices (Supplier Invoices + 3-way match status)
CREATE TABLE purchase_invoices (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    supplier_id             BLOB    NOT NULL REFERENCES suppliers(id),
    po_id                   BLOB    REFERENCES purchase_orders(id),
    grn_id                  BLOB    REFERENCES goods_receipts(id),
    doc_number              TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    supplier_invoice_no     TEXT    NOT NULL CHECK (length(trim(supplier_invoice_no)) > 0),
    status                  TEXT    NOT NULL CHECK (status IN ('DRAFT', 'APPROVED', 'PARTIALLY_PAID', 'PAID', 'CANCELLED')),
    match_status            TEXT    NOT NULL DEFAULT 'MATCHED' CHECK (match_status IN ('MATCHED', 'QTY_MISMATCH', 'PRICE_MISMATCH', 'UNMATCHED')),
    currency_code           TEXT    NOT NULL CHECK (length(currency_code) = 3),
    subtotal_minor          INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    discount_minor          INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    tax_minor               INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    shipping_minor          INTEGER NOT NULL DEFAULT 0 CHECK (shipping_minor >= 0),
    total_minor             INTEGER NOT NULL CHECK (total_minor >= 0),
    paid_minor              INTEGER NOT NULL DEFAULT 0 CHECK (paid_minor >= 0),
    invoice_date_ms         INTEGER NOT NULL,
    due_date_ms             INTEGER,
    created_at              INTEGER NOT NULL,
    UNIQUE (business_id, doc_number),
    UNIQUE (business_id, supplier_id, supplier_invoice_no)
) STRICT;

-- 8. Sales Orders & Stock Reservations (Reservation != Stock Movement!)
CREATE TABLE sales_orders (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    customer_id         BLOB    REFERENCES customers(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'CONFIRMED', 'PARTIALLY_FULFILLED', 'FULFILLED', 'CANCELLED')),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    subtotal_minor      INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    discount_minor      INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    tax_minor           INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    shipping_minor      INTEGER NOT NULL DEFAULT 0 CHECK (shipping_minor >= 0),
    total_minor         INTEGER NOT NULL CHECK (total_minor >= 0),
    expected_date_ms    INTEGER,
    notes               TEXT,
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE INDEX idx_so_business_status ON sales_orders (business_id, status, created_at DESC);

CREATE TABLE sales_order_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    so_id               BLOB    NOT NULL REFERENCES sales_orders(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    ordered_scaled      INTEGER NOT NULL CHECK (ordered_scaled > 0),
    fulfilled_scaled    INTEGER NOT NULL DEFAULT 0 CHECK (fulfilled_scaled >= 0),
    reserved_scaled     INTEGER NOT NULL DEFAULT 0 CHECK (reserved_scaled >= 0),
    unit_price_minor    INTEGER NOT NULL CHECK (unit_price_minor >= 0),
    discount_bps        INTEGER NOT NULL DEFAULT 0 CHECK (discount_bps >= 0 AND discount_bps <= 10000),
    tax_rate_bps        INTEGER NOT NULL DEFAULT 0 CHECK (tax_rate_bps >= 0 AND tax_rate_bps <= 10000),
    line_tax_minor      INTEGER NOT NULL DEFAULT 0 CHECK (line_tax_minor >= 0),
    line_total_minor    INTEGER NOT NULL CHECK (line_total_minor >= 0)
) STRICT;

-- 9. Sales Fulfilments (actual stock deduction happens here via stock_movements)
CREATE TABLE sales_fulfilments (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    so_id               BLOB    NOT NULL REFERENCES sales_orders(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    shipment_ref        TEXT,
    status              TEXT    NOT NULL CHECK (status IN ('DISPATCHED', 'DELIVERED')),
    dispatch_date_ms    INTEGER NOT NULL,
    notes               TEXT,
    idempotency_key     TEXT,
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE UNIQUE INDEX idx_fulfilment_idempotency
    ON sales_fulfilments (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE TABLE sales_fulfilment_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    fulfilment_id       BLOB    NOT NULL REFERENCES sales_fulfilments(id),
    so_item_id          BLOB    NOT NULL REFERENCES sales_order_items(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    quantity_scaled     INTEGER NOT NULL CHECK (quantity_scaled > 0)
) STRICT;

-- 10. Sales Invoices (extend payment tracking on sales or dedicated link)
CREATE TABLE sales_invoices (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    customer_id         BLOB    REFERENCES customers(id),
    so_id               BLOB    REFERENCES sales_orders(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'ISSUED', 'PARTIALLY_PAID', 'PAID', 'OVERDUE', 'CANCELLED')),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    subtotal_minor      INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    discount_minor      INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    tax_minor           INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    shipping_minor      INTEGER NOT NULL DEFAULT 0 CHECK (shipping_minor >= 0),
    total_minor         INTEGER NOT NULL CHECK (total_minor >= 0),
    paid_minor          INTEGER NOT NULL DEFAULT 0 CHECK (paid_minor >= 0),
    invoice_date_ms     INTEGER NOT NULL,
    due_date_ms         INTEGER,
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE INDEX idx_sales_inv_status ON sales_invoices (business_id, status, due_date_ms);

CREATE TRIGGER trg_sales_invoices_no_delete_issued
BEFORE DELETE ON sales_invoices
WHEN OLD.status != 'DRAFT'
BEGIN
    SELECT RAISE(ABORT, 'issued sales invoices cannot be deleted');
END;

CREATE TABLE sales_invoice_items (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    invoice_id          BLOB    NOT NULL REFERENCES sales_invoices(id),
    product_id          BLOB    NOT NULL REFERENCES products(id),
    description_snap    TEXT    NOT NULL,
    quantity_scaled     INTEGER NOT NULL CHECK (quantity_scaled > 0),
    unit_price_minor    INTEGER NOT NULL CHECK (unit_price_minor >= 0),
    discount_bps        INTEGER NOT NULL DEFAULT 0 CHECK (discount_bps >= 0 AND discount_bps <= 10000),
    tax_rate_bps        INTEGER NOT NULL DEFAULT 0 CHECK (tax_rate_bps >= 0 AND tax_rate_bps <= 10000),
    line_tax_minor      INTEGER NOT NULL DEFAULT 0 CHECK (line_tax_minor >= 0),
    line_total_minor    INTEGER NOT NULL CHECK (line_total_minor >= 0)
) STRICT;

-- 11. Idempotency column on existing payments table for duplicate payment prevention
ALTER TABLE payments ADD COLUMN idempotency_key TEXT;
CREATE UNIQUE INDEX idx_payments_idempotency
    ON payments (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
