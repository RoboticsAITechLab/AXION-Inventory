-- Batch 07: Customer Groups, Extended CRM Profiles & Offline-First CRM Activities
-- Forward-only, STRICT tables using integer minor units only.

CREATE TABLE customer_groups (
    id                   BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id          BLOB    NOT NULL REFERENCES businesses(id),
    name                 TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    description          TEXT,
    default_discount_bps INTEGER NOT NULL DEFAULT 0 CHECK (default_discount_bps >= 0 AND default_discount_bps <= 10000),
    is_active            INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at           INTEGER NOT NULL,
    updated_at           INTEGER NOT NULL,
    UNIQUE (business_id, name)
) STRICT;

CREATE TABLE customer_crm_profiles (
    customer_id          BLOB    PRIMARY KEY CHECK (length(customer_id) = 16) REFERENCES customers(id),
    business_id          BLOB    NOT NULL REFERENCES businesses(id),
    group_id             BLOB    REFERENCES customer_groups(id),
    company_name         TEXT,
    contact_person       TEXT,
    billing_address      TEXT,
    shipping_address     TEXT,
    payment_terms_days   INTEGER NOT NULL DEFAULT 0 CHECK (payment_terms_days >= 0),
    preferred_currency   TEXT,
    default_discount_bps INTEGER NOT NULL DEFAULT 0 CHECK (default_discount_bps >= 0 AND default_discount_bps <= 10000),
    notes                TEXT,
    updated_at           INTEGER NOT NULL
) STRICT;

CREATE TABLE crm_activities (
    id               BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id      BLOB    NOT NULL REFERENCES businesses(id),
    customer_id      BLOB    NOT NULL REFERENCES customers(id),
    activity_type    TEXT    NOT NULL CHECK (activity_type IN ('NOTE', 'CALL', 'MEETING', 'TASK', 'FOLLOW_UP')),
    subject          TEXT    NOT NULL CHECK (length(trim(subject)) > 0),
    description      TEXT,
    due_date_ms      INTEGER,
    priority         TEXT    NOT NULL DEFAULT 'MEDIUM' CHECK (priority IN ('LOW', 'MEDIUM', 'HIGH')),
    status           TEXT    NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'COMPLETED', 'CANCELLED')),
    completed_at_ms  INTEGER,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_crm_activities_biz_status
    ON crm_activities (business_id, status, due_date_ms);

CREATE INDEX idx_crm_activities_customer
    ON crm_activities (customer_id, created_at DESC);
