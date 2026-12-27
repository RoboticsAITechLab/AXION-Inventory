-- Batch 06 Gap Closure: Supplier Payments, Allocations & Accounts Payable
-- Forward-only, STRICT tables using integer minor units only.

CREATE TABLE supplier_payments (
    id                BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id       BLOB    NOT NULL REFERENCES businesses(id),
    supplier_id       BLOB    NOT NULL REFERENCES suppliers(id),
    doc_number        TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    payment_date_ms   INTEGER NOT NULL,
    method            TEXT    NOT NULL CHECK (method IN ('CASH', 'BANK_TRANSFER', 'CARD', 'UPI', 'CHEQUE', 'OTHER')),
    currency_code     TEXT    NOT NULL CHECK (length(currency_code) = 3),
    amount_minor      INTEGER NOT NULL CHECK (amount_minor > 0),
    allocated_minor   INTEGER NOT NULL DEFAULT 0 CHECK (allocated_minor >= 0 AND allocated_minor <= amount_minor),
    reference_no      TEXT,
    notes             TEXT,
    status            TEXT    NOT NULL DEFAULT 'POSTED' CHECK (status IN ('POSTED', 'REVERSED')),
    reversed_at_ms    INTEGER,
    reversal_reason   TEXT,
    idempotency_key   TEXT,
    created_at        INTEGER NOT NULL,
    UNIQUE (business_id, doc_number),
    UNIQUE (business_id, idempotency_key)
) STRICT;

CREATE INDEX idx_supplier_payments_biz_sup
    ON supplier_payments (business_id, supplier_id, payment_date_ms DESC);

CREATE TABLE supplier_payment_allocations (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    payment_id          BLOB    NOT NULL REFERENCES supplier_payments(id),
    purchase_invoice_id BLOB    NOT NULL REFERENCES purchase_invoices(id),
    amount_minor        INTEGER NOT NULL CHECK (amount_minor > 0),
    status              TEXT    NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'REVERSED')),
    created_at          INTEGER NOT NULL,
    reversed_at_ms      INTEGER
) STRICT;

CREATE INDEX idx_sup_pay_alloc_payment
    ON supplier_payment_allocations (payment_id);

CREATE INDEX idx_sup_pay_alloc_invoice
    ON supplier_payment_allocations (purchase_invoice_id);
