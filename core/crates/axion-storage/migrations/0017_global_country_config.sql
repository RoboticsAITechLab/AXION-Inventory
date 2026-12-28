-- ============================================================================
-- AXION Inventory — Migration v17: Global Country Configuration &
-- Universal Business Tax Identifiers
--
-- Forward-only, STRICT migration. Does NOT alter historical migrations
-- (0001–0016), existing business settings, or historical invoice snapshots.
-- ============================================================================

CREATE TABLE business_tax_identifiers (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    identifier_type TEXT    NOT NULL CHECK (length(trim(identifier_type)) > 0),
    label           TEXT    NOT NULL CHECK (length(trim(label)) > 0),
    value           TEXT    NOT NULL CHECK (length(trim(value)) > 0),
    jurisdiction    TEXT,
    is_primary      INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0, 1)),
    is_required     INTEGER NOT NULL DEFAULT 0 CHECK (is_required IN (0, 1)),
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_biz_tax_ids_business
    ON business_tax_identifiers (business_id, is_primary DESC, identifier_type);
