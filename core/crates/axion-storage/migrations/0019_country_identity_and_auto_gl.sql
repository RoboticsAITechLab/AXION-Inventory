-- ============================================================================
-- AXION Inventory — Migration v19: Tax Profile ISO Country Identity &
-- Automatic GL Posting Configuration
--
-- Forward-only, backward-compatible migration extending v1–v18 without
-- altering historical migrations, invoices, or existing tax profiles.
-- ============================================================================

-- 1. Nullable ISO 3166-1 alpha-2 country identity on tax_profiles.
--    Preserves legacy region_code (`US`, `CA`, `EU`, `IN`, `CUSTOM`) intact.
--    Legacy `EU` / `CUSTOM` rows stay NULL rather than fabricating a country.
ALTER TABLE tax_profiles
    ADD COLUMN country_code TEXT CHECK (country_code IS NULL OR length(country_code) = 2);

-- Backfill only unambiguous single-country legacy region codes.
UPDATE tax_profiles
SET country_code = region_code
WHERE country_code IS NULL AND region_code IN ('US', 'CA', 'IN');

CREATE INDEX idx_tax_profiles_country
    ON tax_profiles (business_id, country_code, is_active);

-- 2. Accounting automation settings (`auto_post_gl` defaults to enabled = 1).
CREATE TABLE accounting_settings (
    business_id     BLOB    PRIMARY KEY REFERENCES businesses(id),
    auto_post_gl    INTEGER NOT NULL DEFAULT 1 CHECK (auto_post_gl IN (0, 1)),
    updated_at      INTEGER NOT NULL
) STRICT;
