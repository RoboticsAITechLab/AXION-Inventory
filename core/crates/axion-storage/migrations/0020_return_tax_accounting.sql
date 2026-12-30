-- ============================================================================
-- Migration 0020: Return Tax Accounting & Historical Invoice References
-- Forward-only additive migration. Historical return rows keep NULL
-- original_invoice_id and 0 tax_minor (never fabricated).
-- ============================================================================

ALTER TABLE returns ADD COLUMN original_invoice_id BLOB REFERENCES sales_invoices(id);
ALTER TABLE returns ADD COLUMN tax_minor INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0);
ALTER TABLE returns ADD COLUMN taxable_minor INTEGER NOT NULL DEFAULT 0 CHECK (taxable_minor >= 0);

CREATE INDEX idx_returns_original_invoice
    ON returns (business_id, original_invoice_id)
    WHERE original_invoice_id IS NOT NULL;

ALTER TABLE purchase_returns ADD COLUMN original_invoice_id BLOB REFERENCES purchase_invoices(id);
ALTER TABLE purchase_returns ADD COLUMN tax_minor INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0);
ALTER TABLE purchase_returns ADD COLUMN taxable_minor INTEGER NOT NULL DEFAULT 0 CHECK (taxable_minor >= 0);

CREATE INDEX idx_purchase_returns_original_invoice
    ON purchase_returns (business_id, original_invoice_id)
    WHERE original_invoice_id IS NOT NULL;

-- Immutable component-level tax reversal snapshot rows for audit & multi-component reconciliation.
CREATE TABLE return_tax_snapshot_lines (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    return_type         TEXT    NOT NULL CHECK (return_type IN ('SALES_RETURN', 'PURCHASE_RETURN')),
    return_id           BLOB    NOT NULL,
    original_invoice_id BLOB    NOT NULL,
    component_code      TEXT    NOT NULL,
    component_label     TEXT    NOT NULL,
    rate_bps            INTEGER NOT NULL CHECK (rate_bps >= 0 AND rate_bps <= 10000),
    reversed_tax_minor  INTEGER NOT NULL CHECK (reversed_tax_minor >= 0),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    created_at          INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_return_tax_snap_lookup
    ON return_tax_snapshot_lines (business_id, return_type, return_id);

CREATE INDEX idx_return_tax_snap_invoice
    ON return_tax_snapshot_lines (business_id, original_invoice_id);

-- Enforce true append-only immutability at the SQLite engine level.
CREATE TRIGGER trg_return_tax_snap_no_update
BEFORE UPDATE ON return_tax_snapshot_lines
BEGIN
    SELECT RAISE(ABORT, 'return_tax_snapshot_lines rows are immutable');
END;

CREATE TRIGGER trg_return_tax_snap_no_delete
BEFORE DELETE ON return_tax_snapshot_lines
BEGIN
    SELECT RAISE(ABORT, 'return_tax_snapshot_lines rows are immutable');
END;
