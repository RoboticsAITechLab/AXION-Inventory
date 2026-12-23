-- ============================================================================
-- AXION Inventory — Migration v2: Product Management Enhancements
-- Forward-only migration extending Phase 1 schema without altering v1.
-- ============================================================================

-- Add optional product description and safe relative image filename reference.
ALTER TABLE products ADD COLUMN description TEXT;
ALTER TABLE products ADD COLUMN image_ref TEXT;

-- Replace non-unique barcode index with a partial UNIQUE index so duplicate
-- non-null barcodes are rejected per business while products without barcodes
-- remain allowed. Leading zeros are preserved (TEXT storage, never INTEGER).
DROP INDEX IF EXISTS idx_products_barcode;
CREATE UNIQUE INDEX idx_products_barcode_unique
    ON products (business_id, barcode)
    WHERE barcode IS NOT NULL AND deleted_at IS NULL;

-- Fast status/archive filtering index for 50k+ product catalogues.
CREATE INDEX idx_products_status_filter
    ON products (business_id, deleted_at, is_active, name);

-- Fast search & filter indexes for category/brand management.
CREATE INDEX idx_categories_business_active
    ON categories (business_id, deleted_at, is_active, name);

CREATE INDEX idx_brands_business_active
    ON brands (business_id, deleted_at, is_active, name);
