-- Batch 09: Optional HSN / SAC Tax Classification Table
-- Forward-only, STRICT table. Never fabricates codes; stores only explicitly entered classifications.

CREATE TABLE product_tax_classifications (
    product_id   BLOB    PRIMARY KEY CHECK (length(product_id) = 16) REFERENCES products(id),
    business_id  BLOB    NOT NULL REFERENCES businesses(id),
    hsn_sac_code TEXT    NOT NULL CHECK (length(trim(hsn_sac_code)) > 0),
    description  TEXT,
    updated_at   INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_prod_tax_class_hsn
    ON product_tax_classifications (business_id, hsn_sac_code);
