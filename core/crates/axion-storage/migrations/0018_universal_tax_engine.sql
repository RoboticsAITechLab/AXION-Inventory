-- ============================================================================
-- AXION Inventory — Migration v18: Universal Tax Engine Breakdown Snapshots
--
-- Forward-only, STRICT table storing immutable component-level tax breakdowns
-- per document line (Sales Order, Sales Invoice, Purchase Order, Purchase Invoice).
-- Does NOT alter historical migrations (0001–0017) or existing invoice records.
-- ============================================================================

CREATE TABLE tax_breakdown_lines (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    document_type   TEXT    NOT NULL CHECK (document_type IN ('SALES_ORDER', 'SALES_INVOICE', 'PURCHASE_ORDER', 'PURCHASE_INVOICE')),
    document_id     BLOB    NOT NULL CHECK (length(document_id) = 16),
    line_id         BLOB    NOT NULL CHECK (length(line_id) = 16),
    tax_profile_id  BLOB    REFERENCES tax_profiles(id),
    component_code  TEXT    NOT NULL CHECK (length(trim(component_code)) > 0),
    component_label TEXT    NOT NULL CHECK (length(trim(component_label)) > 0),
    jurisdiction    TEXT,
    rate_bps        INTEGER NOT NULL CHECK (rate_bps >= 0 AND rate_bps <= 10000),
    is_inclusive    INTEGER NOT NULL DEFAULT 0 CHECK (is_inclusive IN (0, 1)),
    taxable_minor   INTEGER NOT NULL,
    tax_minor       INTEGER NOT NULL,
    currency_code   TEXT    NOT NULL CHECK (length(currency_code) = 3),
    created_at      INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_tax_breakdown_doc
    ON tax_breakdown_lines (business_id, document_type, document_id);
