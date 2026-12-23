-- ============================================================================
-- AXION Inventory — Migration v7: Enterprise Data Protection, Encrypted
-- Backups, Scheduler, Retention, Recovery History & Database Maintenance
--
-- Forward-only migration extending v1–v6 without altering historical migrations.
-- ============================================================================

-- 1. Backup Manifests & Verification Status
CREATE TABLE backup_manifests (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    backup_type         TEXT    NOT NULL CHECK (backup_type IN (
                            'FULL', 'MANUAL', 'SCHEDULED',
                            'PRE_MAINTENANCE', 'PRE_RESTORE', 'PRE_MIGRATION'
                        )),
    file_path           TEXT    NOT NULL CHECK (length(trim(file_path)) > 0),
    file_size_bytes     INTEGER NOT NULL DEFAULT 0 CHECK (file_size_bytes >= 0),
    sha256_checksum     TEXT,
    schema_version      INTEGER NOT NULL CHECK (schema_version >= 1),
    app_version         TEXT    NOT NULL,
    is_encrypted        INTEGER NOT NULL DEFAULT 0 CHECK (is_encrypted IN (0, 1)),
    encryption_algo     TEXT,
    verification_status TEXT    NOT NULL CHECK (verification_status IN ('PENDING', 'VERIFIED_L1', 'VERIFIED_L2', 'FAILED')),
    status              TEXT    NOT NULL CHECK (status IN ('COMPLETED', 'FAILED')),
    duration_ms         INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
    error_message       TEXT,
    is_protected        INTEGER NOT NULL DEFAULT 0 CHECK (is_protected IN (0, 1)),
    created_at          INTEGER NOT NULL,
    verified_at         INTEGER
) STRICT;

CREATE INDEX idx_backup_manifests_created ON backup_manifests (business_id, created_at DESC);

-- 2. Persistent Backup Scheduler & Retention Policy
CREATE TABLE backup_schedule (
    business_id         BLOB    PRIMARY KEY REFERENCES businesses(id),
    enabled             INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    frequency           TEXT    NOT NULL DEFAULT 'DAILY' CHECK (frequency IN ('DAILY', 'WEEKLY', 'MONTHLY')),
    destination_dir     TEXT    NOT NULL,
    run_hour_utc        INTEGER NOT NULL DEFAULT 2 CHECK (run_hour_utc >= 0 AND run_hour_utc <= 23),
    retain_daily        INTEGER NOT NULL DEFAULT 7 CHECK (retain_daily >= 1),
    retain_weekly       INTEGER NOT NULL DEFAULT 4 CHECK (retain_weekly >= 1),
    retain_monthly      INTEGER NOT NULL DEFAULT 6 CHECK (retain_monthly >= 1),
    max_backups         INTEGER NOT NULL DEFAULT 30 CHECK (max_backups >= 1),
    encrypt_backups     INTEGER NOT NULL DEFAULT 0 CHECK (encrypt_backups IN (0, 1)),
    last_run_at         INTEGER,
    next_run_at         INTEGER,
    updated_at          INTEGER NOT NULL
) STRICT;

-- 3. Disaster Recovery History
CREATE TABLE recovery_history (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    backup_id           BLOB    REFERENCES backup_manifests(id) ON DELETE SET NULL,
    backup_path         TEXT    NOT NULL,
    target_path         TEXT    NOT NULL,
    safety_backup_path  TEXT,
    status              TEXT    NOT NULL CHECK (status IN ('COMPLETED', 'FAILED')),
    error_message       TEXT,
    actor_user_id       BLOB    REFERENCES users(id),
    created_at          INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_recovery_history_created ON recovery_history (business_id, created_at DESC);

-- 4. Database Maintenance & Diagnostics History
CREATE TABLE maintenance_history (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    operation       TEXT    NOT NULL CHECK (operation IN (
                        'INTEGRITY_CHECK', 'FOREIGN_KEY_CHECK',
                        'WAL_CHECKPOINT', 'OPTIMIZE', 'DIAGNOSTICS'
                    )),
    status          TEXT    NOT NULL CHECK (status IN ('OK', 'WARNING', 'FAILED')),
    duration_ms     INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
    details         TEXT,
    created_at      INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_maintenance_history_created ON maintenance_history (business_id, created_at DESC);
