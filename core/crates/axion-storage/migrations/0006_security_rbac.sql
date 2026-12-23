-- ============================================================================
-- AXION Inventory — Migration v6: Multi-User Identity, Flexible RBAC,
-- Secure Sessions, Approval Workflows & Append-Only Security Audit Events
--
-- Forward-only migration extending v1–v5 without altering historical migrations.
-- Preserves existing `users` and `user_roles` tables for FK compatibility.
-- ============================================================================

-- 1. Flexible RBAC Roles (supports 8 standard roles + custom roles)
CREATE TABLE security_roles (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    code                    TEXT    NOT NULL CHECK (length(trim(code)) > 0),
    display_name            TEXT    NOT NULL CHECK (length(trim(display_name)) > 0),
    description             TEXT,
    approval_limit_minor    INTEGER NOT NULL DEFAULT 0 CHECK (approval_limit_minor >= 0),
    is_system               INTEGER NOT NULL DEFAULT 0 CHECK (is_system IN (0, 1)),
    is_active               INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at              INTEGER NOT NULL,
    updated_at              INTEGER NOT NULL,
    UNIQUE (business_id, code)
) STRICT;

-- 2. Granular Permission Catalog
CREATE TABLE security_permissions (
    id              TEXT    PRIMARY KEY CHECK (length(trim(id)) > 0),
    module          TEXT    NOT NULL CHECK (length(trim(module)) > 0),
    description     TEXT    NOT NULL
) STRICT;

-- 3. Role ↔ Permission assignments (default-deny: absent = denied)
CREATE TABLE security_role_permissions (
    role_id             BLOB    NOT NULL REFERENCES security_roles(id) ON DELETE CASCADE,
    permission_id       TEXT    NOT NULL REFERENCES security_permissions(id) ON DELETE CASCADE,
    max_amount_minor    INTEGER CHECK (max_amount_minor IS NULL OR max_amount_minor >= 0),
    granted_at          INTEGER NOT NULL,
    PRIMARY KEY (role_id, permission_id)
) STRICT;

-- 4. Multi-Role User assignments
CREATE TABLE security_user_roles (
    user_id         BLOB    NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id         BLOB    NOT NULL REFERENCES security_roles(id) ON DELETE CASCADE,
    assigned_at     INTEGER NOT NULL,
    assigned_by     BLOB    REFERENCES users(id),
    PRIMARY KEY (user_id, role_id)
) STRICT;

-- 5. Extended User Profile & Lockout State (preserves v1 `users` table)
CREATE TABLE security_user_profiles (
    user_id                 BLOB    PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    email                   TEXT,
    phone                   TEXT,
    failed_login_count      INTEGER NOT NULL DEFAULT 0 CHECK (failed_login_count >= 0),
    locked_until_ms         INTEGER,
    last_login_at           INTEGER,
    password_changed_at     INTEGER NOT NULL,
    must_change_password    INTEGER NOT NULL DEFAULT 0 CHECK (must_change_password IN (0, 1))
) STRICT;

-- 6. Secure Sessions (stores SHA-256 hash of random token, NEVER plaintext)
CREATE TABLE security_sessions (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    user_id             BLOB    NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_sha256        TEXT    NOT NULL UNIQUE CHECK (length(token_sha256) = 64),
    device_label        TEXT    NOT NULL,
    created_at          INTEGER NOT NULL,
    last_activity_at    INTEGER NOT NULL,
    expires_at          INTEGER NOT NULL,
    revoked_at          INTEGER,
    revoked_reason      TEXT
) STRICT;

CREATE INDEX idx_security_sessions_user ON security_sessions (user_id, revoked_at, expires_at);

-- 7. Configurable Approval Workflow Requests (separation of duties enforced)
CREATE TABLE security_approval_requests (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    workflow_type           TEXT    NOT NULL CHECK (workflow_type IN (
                                'PURCHASE_ORDER',
                                'PURCHASE_RETURN',
                                'SALES_DISCOUNT',
                                'EXPENSE',
                                'PAYMENT',
                                'STOCK_ADJUSTMENT',
                                'JOURNAL_POST'
                            )),
    entity_type             TEXT    NOT NULL,
    entity_id               TEXT    NOT NULL,
    amount_minor            INTEGER NOT NULL DEFAULT 0 CHECK (amount_minor >= 0),
    threshold_minor         INTEGER NOT NULL DEFAULT 0 CHECK (threshold_minor >= 0),
    status                  TEXT    NOT NULL CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'CANCELLED')),
    requested_by_user_id    BLOB    NOT NULL REFERENCES users(id),
    decided_by_user_id      BLOB    REFERENCES users(id),
    reason                  TEXT    NOT NULL,
    decision_notes          TEXT,
    created_at              INTEGER NOT NULL,
    decided_at              INTEGER,
    CHECK (decided_by_user_id IS NULL OR decided_by_user_id != requested_by_user_id)
) STRICT;

CREATE INDEX idx_approval_requests_status ON security_approval_requests (business_id, status, created_at DESC);

-- 8. Business-Level Security Policies
CREATE TABLE security_policies (
    business_id                     BLOB    PRIMARY KEY REFERENCES businesses(id),
    max_failed_logins               INTEGER NOT NULL DEFAULT 5 CHECK (max_failed_logins >= 1 AND max_failed_logins <= 20),
    lockout_duration_ms             INTEGER NOT NULL DEFAULT 900000 CHECK (lockout_duration_ms >= 60000),
    session_ttl_ms                  INTEGER NOT NULL DEFAULT 43200000 CHECK (session_ttl_ms >= 300000),
    idle_timeout_ms                 INTEGER NOT NULL DEFAULT 1800000 CHECK (idle_timeout_ms >= 60000),
    max_concurrent_sessions         INTEGER NOT NULL DEFAULT 5 CHECK (max_concurrent_sessions >= 1 AND max_concurrent_sessions <= 50),
    po_approval_threshold_minor     INTEGER NOT NULL DEFAULT 1000000 CHECK (po_approval_threshold_minor >= 0),
    expense_approval_threshold_minor INTEGER NOT NULL DEFAULT 500000 CHECK (expense_approval_threshold_minor >= 0),
    payment_approval_threshold_minor INTEGER NOT NULL DEFAULT 1000000 CHECK (payment_approval_threshold_minor >= 0),
    journal_approval_threshold_minor INTEGER NOT NULL DEFAULT 5000000 CHECK (journal_approval_threshold_minor >= 0),
    updated_at                      INTEGER NOT NULL
) STRICT;

-- 9. Append-Only Security Audit Events (immutability triggers block UPDATE/DELETE)
CREATE TABLE security_events (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    actor_user_id   BLOB    REFERENCES users(id),
    action          TEXT    NOT NULL CHECK (length(trim(action)) > 0),
    outcome         TEXT    NOT NULL CHECK (outcome IN ('SUCCESS', 'DENIED', 'FAILED')),
    entity_type     TEXT,
    entity_id       TEXT,
    metadata_json   TEXT,
    created_at      INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_security_events_business_time ON security_events (business_id, created_at DESC);

CREATE TRIGGER trg_security_events_no_update
BEFORE UPDATE ON security_events
BEGIN
    SELECT RAISE(ABORT, 'security audit events are append-only and cannot be updated');
END;

CREATE TRIGGER trg_security_events_no_delete
BEFORE DELETE ON security_events
BEGIN
    SELECT RAISE(ABORT, 'security audit events are append-only and cannot be deleted');
END;
