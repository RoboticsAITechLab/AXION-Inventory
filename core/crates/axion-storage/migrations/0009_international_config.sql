-- ============================================================================
-- AXION Inventory — Migration v9: International Foundation, Business Profile,
-- Multi-Currency Regional Settings, Extensible Tax Configuration &
-- Cloud-Ready Mode Configuration
--
-- Forward-only migration extending v1–v8 without altering historical migrations.
-- ============================================================================

-- 1. Extended Business Profile (extends v1 `businesses` without altering it)
CREATE TABLE business_profiles (
    business_id         BLOB    PRIMARY KEY REFERENCES businesses(id),
    address_line1       TEXT,
    city                TEXT,
    state_province      TEXT,
    postal_code         TEXT,
    country_code        TEXT    NOT NULL DEFAULT 'US' CHECK (length(country_code) = 2),
    phone               TEXT,
    email               TEXT,
    website             TEXT,
    logo_ref            TEXT,
    tax_registration_id TEXT,
    updated_at          INTEGER NOT NULL
) STRICT;

-- 2. Regional & Multi-Currency Configuration
CREATE TABLE regional_settings (
    business_id         BLOB    PRIMARY KEY REFERENCES businesses(id),
    country_code        TEXT    NOT NULL DEFAULT 'US' CHECK (length(country_code) = 2),
    currency_code       TEXT    NOT NULL DEFAULT 'USD' CHECK (length(currency_code) = 3),
    currency_symbol     TEXT    NOT NULL DEFAULT '$',
    timezone            TEXT    NOT NULL DEFAULT 'UTC',
    date_format         TEXT    NOT NULL DEFAULT 'yyyy-MM-dd',
    time_format         TEXT    NOT NULL DEFAULT 'HH:mm',
    decimal_separator   TEXT    NOT NULL DEFAULT '.' CHECK (length(decimal_separator) = 1),
    thousands_separator TEXT    NOT NULL DEFAULT ',',
    measurement_system  TEXT    NOT NULL DEFAULT 'IMPERIAL' CHECK (measurement_system IN ('IMPERIAL', 'METRIC')),
    updated_at          INTEGER NOT NULL
) STRICT;

-- 3. Extensible Regional Tax Profiles (USA, Canada, Europe, India, Custom)
CREATE TABLE tax_profiles (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    region_code         TEXT    NOT NULL CHECK (region_code IN ('US', 'CA', 'EU', 'IN', 'CUSTOM')),
    name                TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    is_inclusive        INTEGER NOT NULL DEFAULT 0 CHECK (is_inclusive IN (0, 1)),
    is_exempt           INTEGER NOT NULL DEFAULT 0 CHECK (is_exempt IN (0, 1)),
    is_default          INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    effective_from_ms   INTEGER,
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, name)
) STRICT;

CREATE INDEX idx_tax_profiles_business ON tax_profiles (business_id, is_active);

-- 4. Multi-Component Tax Definitions (Sales Tax, GST/HST/PST/QST, VAT, CGST/SGST/IGST)
CREATE TABLE tax_components (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    tax_profile_id  BLOB    NOT NULL REFERENCES tax_profiles(id) ON DELETE CASCADE,
    code            TEXT    NOT NULL CHECK (length(trim(code)) > 0),
    label           TEXT    NOT NULL CHECK (length(trim(label)) > 0),
    rate_bps        INTEGER NOT NULL DEFAULT 0 CHECK (rate_bps >= 0 AND rate_bps <= 10000),
    jurisdiction    TEXT,
    hsn_sac_code    TEXT,
    sort_order      INTEGER NOT NULL DEFAULT 0
) STRICT;

-- 5. Cloud-Readiness Configuration (Desktop-Only by default; no live cloud sync yet)
CREATE TABLE cloud_configuration (
    business_id         BLOB    PRIMARY KEY REFERENCES businesses(id),
    operating_mode      TEXT    NOT NULL DEFAULT 'DESKTOP_ONLY' CHECK (operating_mode IN ('DESKTOP_ONLY', 'CLOUD_READY')),
    sync_endpoint_url   TEXT,
    tenant_id           TEXT,
    version             INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at          INTEGER NOT NULL
) STRICT;
