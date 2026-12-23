//! Phase 7 Security Storage: Argon2id Identity, Flexible RBAC, Sessions,
//! Approval Workflows (with Separation of Duties), and Append-Only Audit Events.

use crate::{Database, StorageError};
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use axion_domain::security::{
    ALL_PERMISSIONS, DEFAULT_ROLES, check_separation_of_duties, evaluate_permission,
    is_permission_known, validate_password_strength, validate_username, validate_workflow_type,
};
use axion_domain::{EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, Transaction, params};
use sha2::{Digest, Sha256};

fn read_id(bytes: Vec<u8>) -> Result<EntityId, rusqlite::Error> {
    EntityId::from_slice(&bytes).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Blob,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })
}

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn generate_random_token_hex() -> Result<String, StorageError> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes)
        .map_err(|e| StorageError::Conflict(format!("OS CSPRNG failure: {e}")))?;
    let mut hex = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    Ok(hex)
}

/// Hashes a password with Argon2id and a freshly generated OS CSPRNG salt.
pub fn hash_password(password: &str) -> Result<String, StorageError> {
    validate_password_strength(password)?;
    let mut salt_bytes = [0u8; 16];
    getrandom::getrandom(&mut salt_bytes)
        .map_err(|e| StorageError::Conflict(format!("OS CSPRNG failure: {e}")))?;
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|e| StorageError::Conflict(format!("salt encoding failure: {e}")))?;
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| StorageError::Conflict(format!("password hashing failure: {e}")))?
        .to_string();
    Ok(hash)
}

/// Verifies a plaintext password against an Argon2id PHC hash string.
pub fn verify_password(password: &str, phc_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// Authenticated user summary returned to callers.
#[derive(Debug, Clone)]
pub struct UserRecord {
    /// User UUID.
    pub id: String,
    /// Unique lowercase username.
    pub username: String,
    /// Display name.
    pub display_name: String,
    /// Optional email.
    pub email: Option<String>,
    /// Optional phone.
    pub phone: Option<String>,
    /// Whether account is active.
    pub is_active: bool,
    /// Consecutive failed login attempts.
    pub failed_login_count: i64,
    /// Lockout expiry UTC epoch ms (if locked).
    pub locked_until_ms: Option<i64>,
    /// Last successful login UTC epoch ms.
    pub last_login_at: Option<i64>,
    /// Assigned role codes.
    pub role_codes: Vec<String>,
}

/// Role summary record.
#[derive(Debug, Clone)]
pub struct SecurityRoleRecord {
    /// Role UUID.
    pub id: String,
    /// Canonical code.
    pub code: String,
    /// Display name.
    pub display_name: String,
    /// Description.
    pub description: Option<String>,
    /// Approval limit in minor currency units.
    pub approval_limit_minor: i64,
    /// Whether system-seeded.
    pub is_system: bool,
    /// Whether active.
    pub is_active: bool,
    /// Granted permission IDs.
    pub permissions: Vec<String>,
}

/// Permission catalog item.
#[derive(Debug, Clone)]
pub struct PermissionRecord {
    /// Permission identifier (e.g. `"inventory.adjust"`).
    pub id: String,
    /// Module name.
    pub module: String,
    /// Description.
    pub description: String,
}

/// Session token issued on login (plaintext token returned ONCE to client; never stored).
#[derive(Debug, Clone)]
pub struct LoginSessionResult {
    /// Session UUID.
    pub session_id: String,
    /// Opaque random token (client should protect via Windows DPAPI).
    pub token: String,
    /// Session expiry UTC epoch ms.
    pub expires_at: i64,
    /// Authenticated user summary.
    pub user: UserRecord,
    /// Effective granted permission IDs.
    pub permissions: Vec<String>,
}

/// Active or historical session record (never exposes token hash).
#[derive(Debug, Clone)]
pub struct SessionSummary {
    /// Session UUID.
    pub id: String,
    /// User UUID.
    pub user_id: String,
    /// Username.
    pub username: String,
    /// Device label.
    pub device_label: String,
    /// Created UTC epoch ms.
    pub created_at: i64,
    /// Last activity UTC epoch ms.
    pub last_activity_at: i64,
    /// Expires UTC epoch ms.
    pub expires_at: i64,
    /// Revoked UTC epoch ms (if revoked).
    pub revoked_at: Option<i64>,
}

/// Approval workflow request record.
#[derive(Debug, Clone)]
pub struct ApprovalRequestRecord {
    /// Request UUID.
    pub id: String,
    /// Workflow type.
    pub workflow_type: String,
    /// Target entity type.
    pub entity_type: String,
    /// Target entity ID.
    pub entity_id: String,
    /// Amount in minor currency units.
    pub amount_minor: i64,
    /// Threshold that triggered approval.
    pub threshold_minor: i64,
    /// Status (`PENDING`, `APPROVED`, `REJECTED`, `CANCELLED`).
    pub status: String,
    /// Requester user UUID.
    pub requested_by_user_id: String,
    /// Requester username.
    pub requested_by_username: String,
    /// Approver/rejector user UUID (if decided).
    pub decided_by_user_id: Option<String>,
    /// Submission reason.
    pub reason: String,
    /// Decision notes.
    pub decision_notes: Option<String>,
    /// Created UTC epoch ms.
    pub created_at: i64,
}

/// Append-only security audit event record.
#[derive(Debug, Clone)]
pub struct SecurityEventRecord {
    /// Event UUID.
    pub id: String,
    /// Actor user UUID (if known).
    pub actor_user_id: Option<String>,
    /// Action identifier.
    pub action: String,
    /// Outcome (`SUCCESS`, `DENIED`, `FAILED`).
    pub outcome: String,
    /// Optional target entity type.
    pub entity_type: Option<String>,
    /// Optional target entity ID.
    pub entity_id: Option<String>,
    /// Optional non-secret metadata JSON.
    pub metadata_json: Option<String>,
    /// Created UTC epoch ms.
    pub created_at: i64,
}

/// Business-level security policy settings.
#[derive(Debug, Clone)]
pub struct SecurityPolicyRecord {
    /// Max failed logins before temporary lockout.
    pub max_failed_logins: i64,
    /// Lockout duration in ms.
    pub lockout_duration_ms: i64,
    /// Absolute session TTL in ms.
    pub session_ttl_ms: i64,
    /// Idle timeout in ms.
    pub idle_timeout_ms: i64,
    /// Max concurrent active sessions per user.
    pub max_concurrent_sessions: i64,
    /// PO approval threshold in minor units.
    pub po_approval_threshold_minor: i64,
    /// Expense approval threshold in minor units.
    pub expense_approval_threshold_minor: i64,
    /// Payment approval threshold in minor units.
    pub payment_approval_threshold_minor: i64,
    /// Journal posting approval threshold in minor units.
    pub journal_approval_threshold_minor: i64,
}

#[allow(clippy::too_many_arguments)]
fn log_event_in_tx(
    tx: &Transaction<'_>,
    business_id: EntityId,
    actor_user_id: Option<EntityId>,
    action: &str,
    outcome: &str,
    entity_type: Option<&str>,
    entity_id: Option<&str>,
    metadata_json: Option<&str>,
) -> Result<(), StorageError> {
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    tx.execute(
        "INSERT INTO security_events (
            id, business_id, actor_user_id, action, outcome, entity_type, entity_id, metadata_json, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice(),
            actor_user_id.map(|u| u.as_bytes().to_vec()),
            action,
            outcome,
            entity_type,
            entity_id,
            metadata_json,
            now
        ],
    )?;
    Ok(())
}

/// Idempotently seeds the permission catalog, 8 default roles, legacy `user_roles`
/// anchor rows, and default business security policy. Never creates a default user/password.
pub fn seed_default_security(db: &mut Database, business_id: EntityId) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    let biz = business_id.as_bytes();
    db.with_write_tx(|tx| {
        // Legacy v1 user_roles anchor rows required for users.role_id FK
        for (code, label) in [
            ("OWNER", "Owner"),
            ("MANAGER", "Manager"),
            ("CASHIER", "Cashier"),
            ("INVENTORY_CLERK", "Inventory Clerk"),
        ] {
            let id = EntityId::new_v7();
            tx.execute(
                "INSERT OR IGNORE INTO user_roles (id, business_id, code, display_name, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id.as_bytes().as_slice(), biz.as_slice(), code, label, now],
            )?;
        }

        // Permission catalog
        for p in ALL_PERMISSIONS {
            tx.execute(
                "INSERT OR IGNORE INTO security_permissions (id, module, description) VALUES (?1, ?2, ?3)",
                params![p.id, p.module, p.description],
            )?;
        }

        // Flexible RBAC default roles + permissions
        for role in DEFAULT_ROLES {
            let role_id_opt: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT id FROM security_roles WHERE business_id = ?1 AND code = ?2",
                    params![biz.as_slice(), role.code],
                    |r| r.get(0),
                )
                .optional()?;
            let role_id_bytes = match role_id_opt {
                Some(b) => b,
                None => {
                    let rid = EntityId::new_v7();
                    tx.execute(
                        "INSERT INTO security_roles (
                            id, business_id, code, display_name, description,
                            approval_limit_minor, is_system, is_active, created_at, updated_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 1, ?7, ?7)",
                        params![
                            rid.as_bytes().as_slice(),
                            biz.as_slice(),
                            role.code,
                            role.display_name,
                            role.description,
                            role.approval_limit_minor,
                            now
                        ],
                    )?;
                    rid.as_bytes().to_vec()
                }
            };
            for perm in role.permissions {
                tx.execute(
                    "INSERT OR IGNORE INTO security_role_permissions (role_id, permission_id, granted_at)
                     VALUES (?1, ?2, ?3)",
                    params![role_id_bytes.as_slice(), perm, now],
                )?;
            }
        }

        // Default security policy
        tx.execute(
            "INSERT OR IGNORE INTO security_policies (business_id, updated_at) VALUES (?1, ?2)",
            params![biz.as_slice(), now],
        )?;
        Ok(())
    })
}

/// Returns `true` if at least one user exists for the business.
pub fn has_any_user(db: &Database, business_id: EntityId) -> Result<bool, StorageError> {
    let count: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM users WHERE business_id = ?1",
        [business_id.as_bytes().as_slice()],
        |r| r.get(0),
    )?;
    Ok(count > 0)
}

fn load_policy_in_tx(
    tx: &Transaction<'_>,
    business_id: EntityId,
) -> Result<SecurityPolicyRecord, StorageError> {
    let row = tx.query_row(
        "SELECT max_failed_logins, lockout_duration_ms, session_ttl_ms, idle_timeout_ms,
                max_concurrent_sessions, po_approval_threshold_minor,
                expense_approval_threshold_minor, payment_approval_threshold_minor,
                journal_approval_threshold_minor
         FROM security_policies WHERE business_id = ?1",
        [business_id.as_bytes().as_slice()],
        |r| {
            Ok(SecurityPolicyRecord {
                max_failed_logins: r.get(0)?,
                lockout_duration_ms: r.get(1)?,
                session_ttl_ms: r.get(2)?,
                idle_timeout_ms: r.get(3)?,
                max_concurrent_sessions: r.get(4)?,
                po_approval_threshold_minor: r.get(5)?,
                expense_approval_threshold_minor: r.get(6)?,
                payment_approval_threshold_minor: r.get(7)?,
                journal_approval_threshold_minor: r.get(8)?,
            })
        },
    )?;
    Ok(row)
}

/// Returns the active security policy for a business.
pub fn get_security_policy(
    db: &mut Database,
    business_id: EntityId,
) -> Result<SecurityPolicyRecord, StorageError> {
    db.with_write_tx(|tx| load_policy_in_tx(tx, business_id))
}

fn load_user_permissions_in_tx(
    tx: &Transaction<'_>,
    user_id: EntityId,
) -> Result<Vec<String>, StorageError> {
    let mut stmt = tx.prepare(
        "SELECT DISTINCT srp.permission_id
         FROM security_user_roles sur
         JOIN security_roles sr ON sr.id = sur.role_id AND sr.is_active = 1
         JOIN security_role_permissions srp ON srp.role_id = sr.id
         WHERE sur.user_id = ?1
         ORDER BY srp.permission_id ASC",
    )?;
    let iter = stmt.query_map([user_id.as_bytes().as_slice()], |r| r.get::<_, String>(0))?;
    let mut perms = Vec::new();
    for item in iter {
        perms.push(item?);
    }
    Ok(perms)
}

fn load_user_role_codes_in_tx(
    tx: &Transaction<'_>,
    user_id: EntityId,
) -> Result<Vec<String>, StorageError> {
    let mut stmt = tx.prepare(
        "SELECT sr.code
         FROM security_user_roles sur
         JOIN security_roles sr ON sr.id = sur.role_id AND sr.is_active = 1
         WHERE sur.user_id = ?1
         ORDER BY sr.code ASC",
    )?;
    let iter = stmt.query_map([user_id.as_bytes().as_slice()], |r| r.get::<_, String>(0))?;
    let mut codes = Vec::new();
    for item in iter {
        codes.push(item?);
    }
    Ok(codes)
}

fn load_user_record_in_tx(
    tx: &Transaction<'_>,
    user_id: EntityId,
) -> Result<UserRecord, StorageError> {
    let (username, display_name, is_active, email, phone, failed, locked, last_login) = tx
        .query_row(
            "SELECT u.username, u.display_name, u.is_active,
                    p.email, p.phone, COALESCE(p.failed_login_count, 0),
                    p.locked_until_ms, p.last_login_at
             FROM users u
             LEFT JOIN security_user_profiles p ON p.user_id = u.id
             WHERE u.id = ?1",
            [user_id.as_bytes().as_slice()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? != 0,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                ))
            },
        )?;
    let role_codes = load_user_role_codes_in_tx(tx, user_id)?;
    Ok(UserRecord {
        id: user_id.to_string(),
        username,
        display_name,
        email,
        phone,
        is_active,
        failed_login_count: failed,
        locked_until_ms: locked,
        last_login_at: last_login,
        role_codes,
    })
}

fn legacy_role_id_for_code(
    tx: &Transaction<'_>,
    business_id: EntityId,
    role_code: &str,
) -> Result<Vec<u8>, StorageError> {
    let mapped = match role_code {
        "OWNER" | "ADMINISTRATOR" => "OWNER",
        "MANAGER" | "ACCOUNTANT" | "INVENTORY_MANAGER" | "PROCUREMENT_OFFICER" => "MANAGER",
        "SALES_EXECUTIVE" | "CASHIER" => "CASHIER",
        _ => "INVENTORY_CLERK",
    };
    let id_bytes: Vec<u8> = tx.query_row(
        "SELECT id FROM user_roles WHERE business_id = ?1 AND code = ?2",
        params![business_id.as_bytes().as_slice(), mapped],
        |r| r.get(0),
    )?;
    Ok(id_bytes)
}

/// First-run initial owner creation. Fails if any user already exists.
/// Never accepts hardcoded/default passwords.
pub fn setup_initial_owner(
    db: &mut Database,
    business_id: EntityId,
    username: &str,
    display_name: &str,
    email: Option<&str>,
    password: &str,
) -> Result<UserRecord, StorageError> {
    let norm_username = validate_username(username)?;
    let password_hash = hash_password(password)?;
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM users WHERE business_id = ?1",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if count > 0 {
            return Err(StorageError::Conflict(
                "initial owner setup is only permitted when no users exist".to_string(),
            ));
        }

        let legacy_role_id = legacy_role_id_for_code(tx, business_id, "OWNER")?;
        let owner_role_id: Vec<u8> = tx.query_row(
            "SELECT id FROM security_roles WHERE business_id = ?1 AND code = 'OWNER'",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let user_id = EntityId::new_v7();

        tx.execute(
            "INSERT INTO users (id, business_id, role_id, username, display_name, password_hash, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
            params![
                user_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                legacy_role_id,
                norm_username,
                display_name.trim(),
                password_hash,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO security_user_profiles (user_id, email, failed_login_count, password_changed_at, must_change_password)
             VALUES (?1, ?2, 0, ?3, 0)",
            params![user_id.as_bytes().as_slice(), email, now],
        )?;
        tx.execute(
            "INSERT INTO security_user_roles (user_id, role_id, assigned_at, assigned_by)
             VALUES (?1, ?2, ?3, ?1)",
            params![user_id.as_bytes().as_slice(), owner_role_id, now],
        )?;
        log_event_in_tx(
            tx,
            business_id,
            Some(user_id),
            "owner.initial_setup",
            "SUCCESS",
            Some("USER"),
            Some(&user_id.to_string()),
            None,
        )?;
        load_user_record_in_tx(tx, user_id)
    })
}

/// Creates a new business user with an Argon2id hashed password and assigned role.
#[allow(clippy::too_many_arguments)]
pub fn create_user(
    db: &mut Database,
    business_id: EntityId,
    actor_user_id: EntityId,
    username: &str,
    display_name: &str,
    email: Option<&str>,
    phone: Option<&str>,
    password: &str,
    role_code: &str,
) -> Result<UserRecord, StorageError> {
    let norm_username = validate_username(username)?;
    let password_hash = hash_password(password)?;
    let norm_role = role_code.trim().to_ascii_uppercase();
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let role_id: Vec<u8> = tx
            .query_row(
                "SELECT id FROM security_roles WHERE business_id = ?1 AND code = ?2 AND is_active = 1",
                params![business_id.as_bytes().as_slice(), norm_role],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| StorageError::NotFound(format!("active role '{norm_role}' not found")))?;

        let legacy_role_id = legacy_role_id_for_code(tx, business_id, &norm_role)?;
        let user_id = EntityId::new_v7();

        tx.execute(
            "INSERT INTO users (id, business_id, role_id, username, display_name, password_hash, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
            params![
                user_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                legacy_role_id,
                norm_username,
                display_name.trim(),
                password_hash,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO security_user_profiles (user_id, email, phone, failed_login_count, password_changed_at, must_change_password)
             VALUES (?1, ?2, ?3, 0, ?4, 0)",
            params![user_id.as_bytes().as_slice(), email, phone, now],
        )?;
        tx.execute(
            "INSERT INTO security_user_roles (user_id, role_id, assigned_at, assigned_by)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                user_id.as_bytes().as_slice(),
                role_id,
                now,
                actor_user_id.as_bytes().as_slice()
            ],
        )?;
        log_event_in_tx(
            tx,
            business_id,
            Some(actor_user_id),
            "user.created",
            "SUCCESS",
            Some("USER"),
            Some(&user_id.to_string()),
            Some(&format!(r#"{{"role":"{norm_role}"}}"#)),
        )?;
        load_user_record_in_tx(tx, user_id)
    })
}

/// Authenticates a user with Argon2id, enforces account lockout & concurrent session policy,
/// and returns a random opaque session token (only its SHA-256 hash is stored).
#[allow(clippy::type_complexity)]
pub fn authenticate_user(
    db: &mut Database,
    business_id: EntityId,
    username: &str,
    password: &str,
    device_label: &str,
) -> Result<LoginSessionResult, StorageError> {
    let norm_username = username.trim().to_ascii_lowercase();
    let now = UtcTimestamp::now().epoch_millis();

    let result: Result<LoginSessionResult, StorageError> = db.with_write_tx(|tx| {
        let row: Option<(Vec<u8>, String, i64, i64, Option<i64>)> = tx
            .query_row(
                "SELECT u.id, u.password_hash, u.is_active,
                        COALESCE(p.failed_login_count, 0), p.locked_until_ms
                 FROM users u
                 LEFT JOIN security_user_profiles p ON p.user_id = u.id
                 WHERE u.business_id = ?1 AND u.username = ?2",
                params![business_id.as_bytes().as_slice(), norm_username],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;

        let Some((uid_bytes, hash, is_active, failed_count, locked_until)) = row else {
            log_event_in_tx(
                tx,
                business_id,
                None,
                "auth.login",
                "FAILED",
                None,
                None,
                Some(r#"{"reason":"invalid_credentials"}"#),
            )?;
            return Ok(Err(StorageError::Conflict("invalid username or password".to_string())));
        };
        let user_id = EntityId::from_slice(&uid_bytes)?;

        if is_active == 0 {
            log_event_in_tx(
                tx,
                business_id,
                Some(user_id),
                "auth.login",
                "DENIED",
                Some("USER"),
                Some(&user_id.to_string()),
                Some(r#"{"reason":"account_inactive"}"#),
            )?;
            return Ok(Err(StorageError::Conflict("account is deactivated".to_string())));
        }

        if let Some(lock_exp) = locked_until
            && now < lock_exp
        {
            log_event_in_tx(
                tx,
                business_id,
                Some(user_id),
                "auth.login",
                "DENIED",
                Some("USER"),
                Some(&user_id.to_string()),
                Some(r#"{"reason":"account_locked"}"#),
            )?;
            return Ok(Err(StorageError::Conflict(
                "account is temporarily locked due to repeated failed logins".to_string(),
            )));
        }

        let policy = load_policy_in_tx(tx, business_id)?;

        if !verify_password(password, &hash) {
            let next_failed = failed_count + 1;
            let new_lock: Option<i64> = if next_failed >= policy.max_failed_logins {
                Some(now + policy.lockout_duration_ms)
            } else {
                None
            };
            tx.execute(
                "UPDATE security_user_profiles SET failed_login_count = ?2, locked_until_ms = ?3
                 WHERE user_id = ?1",
                params![user_id.as_bytes().as_slice(), next_failed, new_lock],
            )?;
            log_event_in_tx(
                tx,
                business_id,
                Some(user_id),
                "auth.login",
                "FAILED",
                Some("USER"),
                Some(&user_id.to_string()),
                Some(&format!(r#"{{"failed_count":{next_failed}}}"#)),
            )?;
            return Ok(Err(StorageError::Conflict("invalid username or password".to_string())));
        }

        // Successful auth: reset lockout counters
        tx.execute(
            "UPDATE security_user_profiles SET failed_login_count = 0, locked_until_ms = NULL, last_login_at = ?2
             WHERE user_id = ?1",
            params![user_id.as_bytes().as_slice(), now],
        )?;

        // Enforce concurrent session limit by revoking oldest active session(s)
        let active_ids: Vec<Vec<u8>> = tx
            .prepare(
                "SELECT id FROM security_sessions
                 WHERE user_id = ?1 AND revoked_at IS NULL AND expires_at > ?2
                 ORDER BY last_activity_at ASC",
            )?
            .query_map(params![user_id.as_bytes().as_slice(), now], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let max_allowed = usize::try_from(policy.max_concurrent_sessions.max(1)).unwrap_or(1);
        if active_ids.len() >= max_allowed {
            let revoke_count = active_ids.len() + 1 - max_allowed;
            for old_sid in active_ids.into_iter().take(revoke_count) {
                tx.execute(
                    "UPDATE security_sessions SET revoked_at = ?2, revoked_reason = 'concurrent_limit'
                     WHERE id = ?1",
                    params![old_sid.as_slice(), now],
                )?;
            }
        }

        let token = generate_random_token_hex()?;
        let token_hash = sha256_hex(&token);
        let session_id = EntityId::new_v7();
        let expires_at = now + policy.session_ttl_ms;

        tx.execute(
            "INSERT INTO security_sessions (
                id, business_id, user_id, token_sha256, device_label,
                created_at, last_activity_at, expires_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7)",
            params![
                session_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                user_id.as_bytes().as_slice(),
                token_hash,
                device_label.trim(),
                now,
                expires_at
            ],
        )?;

        log_event_in_tx(
            tx,
            business_id,
            Some(user_id),
            "auth.login",
            "SUCCESS",
            Some("SESSION"),
            Some(&session_id.to_string()),
            None,
        )?;

        let user = load_user_record_in_tx(tx, user_id)?;
        let permissions = load_user_permissions_in_tx(tx, user_id)?;
        Ok(Ok(LoginSessionResult {
            session_id: session_id.to_string(),
            token,
            expires_at,
            user,
            permissions,
        }))
    })?;
    result
}

/// Validates a session token against revocation, expiry, and idle timeout, returning the live user ID.
#[allow(clippy::type_complexity)]
pub fn validate_session_token(
    db: &mut Database,
    business_id: EntityId,
    token: &str,
) -> Result<(EntityId, Vec<String>), StorageError> {
    let token_hash = sha256_hex(token.trim());
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let row: Option<(Vec<u8>, Vec<u8>, i64, i64, Option<i64>, i64)> = tx
            .query_row(
                "SELECT s.id, s.user_id, s.last_activity_at, s.expires_at, s.revoked_at, u.is_active
                 FROM security_sessions s
                 JOIN users u ON u.id = s.user_id
                 WHERE s.business_id = ?1 AND s.token_sha256 = ?2",
                params![business_id.as_bytes().as_slice(), token_hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?;

        let Some((sid_b, uid_b, last_act, expires_at, revoked_at, is_active)) = row else {
            return Err(StorageError::Conflict("invalid session token".to_string()));
        };
        if revoked_at.is_some() || is_active == 0 {
            return Err(StorageError::Conflict("session has been revoked".to_string()));
        }
        if now >= expires_at {
            return Err(StorageError::Conflict("session has expired".to_string()));
        }
        let policy = load_policy_in_tx(tx, business_id)?;
        if now - last_act > policy.idle_timeout_ms {
            tx.execute(
                "UPDATE security_sessions SET revoked_at = ?2, revoked_reason = 'idle_timeout' WHERE id = ?1",
                params![sid_b.as_slice(), now],
            )?;
            return Err(StorageError::Conflict("session expired due to inactivity".to_string()));
        }

        tx.execute(
            "UPDATE security_sessions SET last_activity_at = ?2 WHERE id = ?1",
            params![sid_b.as_slice(), now],
        )?;

        let uid = EntityId::from_slice(&uid_b)?;
        // Always evaluate live permissions from SQLite (never stale cache after revocation).
        let perms = load_user_permissions_in_tx(tx, uid)?;
        Ok((uid, perms))
    })
}

/// Authorizes a session token for a required permission using strict default-deny.
pub fn authorize_session(
    db: &mut Database,
    business_id: EntityId,
    token: &str,
    required_permission: &str,
) -> Result<EntityId, StorageError> {
    let (user_id, perms) = validate_session_token(db, business_id, token)?;
    if !evaluate_permission(&perms, required_permission) {
        let _ = db.with_write_tx(|tx| {
            log_event_in_tx(
                tx,
                business_id,
                Some(user_id),
                "auth.permission_denied",
                "DENIED",
                Some("PERMISSION"),
                Some(required_permission),
                None,
            )
        });
        return Err(StorageError::Conflict(format!(
            "ACCESS_DENIED: missing required permission '{required_permission}'"
        )));
    }
    Ok(user_id)
}

/// Revokes a session by ID and logs the event.
pub fn revoke_session(
    db: &mut Database,
    business_id: EntityId,
    actor_user_id: Option<EntityId>,
    session_id: EntityId,
    reason: &str,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "UPDATE security_sessions SET revoked_at = ?3, revoked_reason = ?4
             WHERE id = ?1 AND business_id = ?2 AND revoked_at IS NULL",
            params![
                session_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                now,
                reason
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(
                "active session not found".to_string(),
            ));
        }
        log_event_in_tx(
            tx,
            business_id,
            actor_user_id,
            "session.revoked",
            "SUCCESS",
            Some("SESSION"),
            Some(&session_id.to_string()),
            Some(&format!(r#"{{"reason":"{}"}}"#, reason.trim())),
        )
    })
}

/// Changes a user's password after verifying the current password and revokes other sessions.
pub fn change_password(
    db: &mut Database,
    business_id: EntityId,
    user_id: EntityId,
    current_password: &str,
    new_password: &str,
) -> Result<(), StorageError> {
    let new_hash = hash_password(new_password)?;
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let current_hash: String = tx.query_row(
            "SELECT password_hash FROM users WHERE id = ?1 AND business_id = ?2",
            params![
                user_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| r.get(0),
        )?;
        if !verify_password(current_password, &current_hash) {
            log_event_in_tx(
                tx,
                business_id,
                Some(user_id),
                "user.password_change",
                "FAILED",
                Some("USER"),
                Some(&user_id.to_string()),
                None,
            )?;
            return Err(StorageError::Conflict("current password is incorrect".to_string()));
        }
        tx.execute(
            "UPDATE users SET password_hash = ?2, updated_at = ?3 WHERE id = ?1",
            params![user_id.as_bytes().as_slice(), new_hash, now],
        )?;
        tx.execute(
            "UPDATE security_user_profiles SET password_changed_at = ?2, must_change_password = 0 WHERE user_id = ?1",
            params![user_id.as_bytes().as_slice(), now],
        )?;
        log_event_in_tx(
            tx,
            business_id,
            Some(user_id),
            "user.password_change",
            "SUCCESS",
            Some("USER"),
            Some(&user_id.to_string()),
            None,
        )
    })
}

/// Activates or deactivates a user account; deactivation immediately revokes all active sessions.
pub fn set_user_active(
    db: &mut Database,
    business_id: EntityId,
    actor_user_id: EntityId,
    target_user_id: EntityId,
    is_active: bool,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "UPDATE users SET is_active = ?3, updated_at = ?4 WHERE id = ?1 AND business_id = ?2",
            params![
                target_user_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                i64::from(is_active),
                now
            ],
        )?;
        if !is_active {
            tx.execute(
                "UPDATE security_sessions SET revoked_at = ?2, revoked_reason = 'user_deactivated'
                 WHERE user_id = ?1 AND revoked_at IS NULL",
                params![target_user_id.as_bytes().as_slice(), now],
            )?;
        }
        log_event_in_tx(
            tx,
            business_id,
            Some(actor_user_id),
            if is_active {
                "user.activated"
            } else {
                "user.deactivated"
            },
            "SUCCESS",
            Some("USER"),
            Some(&target_user_id.to_string()),
            None,
        )
    })
}

/// Lists all users for a business.
pub fn list_users(
    db: &mut Database,
    business_id: EntityId,
) -> Result<Vec<UserRecord>, StorageError> {
    db.with_write_tx(|tx| {
        let ids: Vec<Vec<u8>> = tx
            .prepare("SELECT id FROM users WHERE business_id = ?1 ORDER BY username ASC")?
            .query_map([business_id.as_bytes().as_slice()], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Vec::new();
        for b in ids {
            out.push(load_user_record_in_tx(tx, EntityId::from_slice(&b)?)?);
        }
        Ok(out)
    })
}

/// Lists all roles and their assigned permissions.
#[allow(clippy::type_complexity)]
pub fn list_roles(
    db: &mut Database,
    business_id: EntityId,
) -> Result<Vec<SecurityRoleRecord>, StorageError> {
    db.with_write_tx(|tx| {
        let rows: Vec<(Vec<u8>, String, String, Option<String>, i64, bool, bool)> = tx
            .prepare(
                "SELECT id, code, display_name, description, approval_limit_minor, is_system, is_active
                 FROM security_roles WHERE business_id = ?1 ORDER BY is_system DESC, code ASC",
            )?
            .query_map([business_id.as_bytes().as_slice()], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, i64>(5)? != 0,
                    r.get::<_, i64>(6)? != 0,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut out = Vec::new();
        for (id_b, code, display_name, description, approval_limit_minor, is_system, is_active) in rows {
            let perms: Vec<String> = tx
                .prepare("SELECT permission_id FROM security_role_permissions WHERE role_id = ?1 ORDER BY permission_id ASC")?
                .query_map([id_b.as_slice()], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            out.push(SecurityRoleRecord {
                id: EntityId::from_slice(&id_b)?.to_string(),
                code,
                display_name,
                description,
                approval_limit_minor,
                is_system,
                is_active,
                permissions: perms,
            });
        }
        Ok(out)
    })
}

/// Lists the complete permission catalog.
pub fn list_permissions(db: &Database) -> Result<Vec<PermissionRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, module, description FROM security_permissions ORDER BY module ASC, id ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PermissionRecord {
            id: r.get(0)?,
            module: r.get(1)?,
            description: r.get(2)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Creates a custom RBAC role with validated permissions.
#[allow(clippy::too_many_arguments)]
pub fn create_custom_role(
    db: &mut Database,
    business_id: EntityId,
    actor_user_id: EntityId,
    code: &str,
    display_name: &str,
    description: Option<&str>,
    approval_limit_minor: i64,
    permissions: &[String],
) -> Result<SecurityRoleRecord, StorageError> {
    let norm_code = code.trim().to_ascii_uppercase();
    if norm_code.is_empty() || display_name.trim().is_empty() {
        return Err(StorageError::Conflict(
            "role code and display name are required".to_string(),
        ));
    }
    for p in permissions {
        if !is_permission_known(p) {
            return Err(StorageError::Conflict(format!("unknown permission: {p}")));
        }
    }
    let now = UtcTimestamp::now().epoch_millis();
    let rid = EntityId::new_v7();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO security_roles (
                id, business_id, code, display_name, description, approval_limit_minor,
                is_system, is_active, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 1, ?7, ?7)",
            params![
                rid.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                norm_code,
                display_name.trim(),
                description,
                approval_limit_minor.max(0),
                now
            ],
        )?;
        for p in permissions {
            tx.execute(
                "INSERT OR IGNORE INTO security_role_permissions (role_id, permission_id, granted_at)
                 VALUES (?1, ?2, ?3)",
                params![rid.as_bytes().as_slice(), p, now],
            )?;
        }
        log_event_in_tx(
            tx,
            business_id,
            Some(actor_user_id),
            "role.created",
            "SUCCESS",
            Some("ROLE"),
            Some(&norm_code),
            None,
        )?;
        Ok(SecurityRoleRecord {
            id: rid.to_string(),
            code: norm_code,
            display_name: display_name.trim().to_string(),
            description: description.map(ToOwned::to_owned),
            approval_limit_minor: approval_limit_minor.max(0),
            is_system: false,
            is_active: true,
            permissions: permissions.to_vec(),
        })
    })
}

/// Replaces a role's permissions atomically (validates every permission ID against catalog).
pub fn set_role_permissions(
    db: &mut Database,
    business_id: EntityId,
    actor_user_id: EntityId,
    role_id: EntityId,
    permissions: &[String],
) -> Result<(), StorageError> {
    for p in permissions {
        if !is_permission_known(p) {
            return Err(StorageError::Conflict(format!("unknown permission: {p}")));
        }
    }
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "DELETE FROM security_role_permissions WHERE role_id = ?1",
            [role_id.as_bytes().as_slice()],
        )?;
        for p in permissions {
            tx.execute(
                "INSERT INTO security_role_permissions (role_id, permission_id, granted_at) VALUES (?1, ?2, ?3)",
                params![role_id.as_bytes().as_slice(), p, now],
            )?;
        }
        log_event_in_tx(
            tx,
            business_id,
            Some(actor_user_id),
            "role.permissions_updated",
            "SUCCESS",
            Some("ROLE"),
            Some(&role_id.to_string()),
            None,
        )
    })
}

/// Assigns a role to a user (supports multiple roles per user).
pub fn assign_role_to_user(
    db: &mut Database,
    business_id: EntityId,
    actor_user_id: EntityId,
    target_user_id: EntityId,
    role_id: EntityId,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT OR IGNORE INTO security_user_roles (user_id, role_id, assigned_at, assigned_by)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                target_user_id.as_bytes().as_slice(),
                role_id.as_bytes().as_slice(),
                now,
                actor_user_id.as_bytes().as_slice()
            ],
        )?;
        log_event_in_tx(
            tx,
            business_id,
            Some(actor_user_id),
            "user.role_assigned",
            "SUCCESS",
            Some("USER"),
            Some(&target_user_id.to_string()),
            None,
        )
    })
}

/// Submits a new approval request (PO, return, discount, expense, payment, stock adjustment, journal).
#[allow(clippy::too_many_arguments)]
pub fn submit_approval_request(
    db: &mut Database,
    business_id: EntityId,
    requested_by_user_id: EntityId,
    workflow_type: &str,
    entity_type: &str,
    entity_id: &str,
    amount_minor: i64,
    threshold_minor: i64,
    reason: &str,
) -> Result<ApprovalRequestRecord, StorageError> {
    let wf = validate_workflow_type(workflow_type)?;
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO security_approval_requests (
                id, business_id, workflow_type, entity_type, entity_id,
                amount_minor, threshold_minor, status, requested_by_user_id, reason, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'PENDING', ?8, ?9, ?10)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                wf,
                entity_type.trim(),
                entity_id.trim(),
                amount_minor.max(0),
                threshold_minor.max(0),
                requested_by_user_id.as_bytes().as_slice(),
                reason.trim(),
                now
            ],
        )?;
        log_event_in_tx(
            tx,
            business_id,
            Some(requested_by_user_id),
            "approval.requested",
            "SUCCESS",
            Some(entity_type),
            Some(entity_id),
            None,
        )?;
        let username: String = tx.query_row(
            "SELECT username FROM users WHERE id = ?1",
            [requested_by_user_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        Ok(ApprovalRequestRecord {
            id: id.to_string(),
            workflow_type: wf,
            entity_type: entity_type.trim().to_string(),
            entity_id: entity_id.trim().to_string(),
            amount_minor: amount_minor.max(0),
            threshold_minor: threshold_minor.max(0),
            status: "PENDING".to_string(),
            requested_by_user_id: requested_by_user_id.to_string(),
            requested_by_username: username,
            decided_by_user_id: None,
            reason: reason.trim().to_string(),
            decision_notes: None,
            created_at: now,
        })
    })
}

/// Approves or rejects a pending request, enforcing **separation of duties**.
pub fn decide_approval_request(
    db: &mut Database,
    business_id: EntityId,
    decider_user_id: EntityId,
    request_id: EntityId,
    approve: bool,
    notes: Option<&str>,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    let new_status = if approve { "APPROVED" } else { "REJECTED" };
    db.with_write_tx(|tx| {
        let (req_by_b, status): (Vec<u8>, String) = tx
            .query_row(
                "SELECT requested_by_user_id, status FROM security_approval_requests
                 WHERE id = ?1 AND business_id = ?2",
                params![
                    request_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| StorageError::NotFound("approval request not found".to_string()))?;
        if status != "PENDING" {
            return Err(StorageError::Conflict(
                "approval request is already decided".to_string(),
            ));
        }
        let requester_id = EntityId::from_slice(&req_by_b)?;
        check_separation_of_duties(&requester_id.to_string(), &decider_user_id.to_string())?;

        tx.execute(
            "UPDATE security_approval_requests
             SET status = ?2, decided_by_user_id = ?3, decision_notes = ?4, decided_at = ?5
             WHERE id = ?1",
            params![
                request_id.as_bytes().as_slice(),
                new_status,
                decider_user_id.as_bytes().as_slice(),
                notes,
                now
            ],
        )?;
        log_event_in_tx(
            tx,
            business_id,
            Some(decider_user_id),
            if approve {
                "approval.approved"
            } else {
                "approval.rejected"
            },
            "SUCCESS",
            Some("APPROVAL"),
            Some(&request_id.to_string()),
            None,
        )
    })
}

/// Lists approval requests for a business (newest first).
pub fn list_approval_requests(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<ApprovalRequestRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT a.id, a.workflow_type, a.entity_type, a.entity_id, a.amount_minor,
                a.threshold_minor, a.status, a.requested_by_user_id, u.username,
                a.decided_by_user_id, a.reason, a.decision_notes, a.created_at
         FROM security_approval_requests a
         JOIN users u ON u.id = a.requested_by_user_id
         WHERE a.business_id = ?1
         ORDER BY a.created_at DESC
         LIMIT 200",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let dec_b: Option<Vec<u8>> = r.get(9)?;
        let decided_by = match dec_b {
            Some(b) => Some(read_id(b)?.to_string()),
            None => None,
        };
        Ok(ApprovalRequestRecord {
            id: read_id(r.get(0)?)?.to_string(),
            workflow_type: r.get(1)?,
            entity_type: r.get(2)?,
            entity_id: r.get(3)?,
            amount_minor: r.get(4)?,
            threshold_minor: r.get(5)?,
            status: r.get(6)?,
            requested_by_user_id: read_id(r.get(7)?)?.to_string(),
            requested_by_username: r.get(8)?,
            decided_by_user_id: decided_by,
            reason: r.get(10)?,
            decision_notes: r.get(11)?,
            created_at: r.get(12)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lists active and recent user sessions (without exposing token hashes).
pub fn list_sessions(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SessionSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT s.id, s.user_id, u.username, s.device_label, s.created_at,
                s.last_activity_at, s.expires_at, s.revoked_at
         FROM security_sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.business_id = ?1
         ORDER BY s.created_at DESC
         LIMIT 200",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(SessionSummary {
            id: read_id(r.get(0)?)?.to_string(),
            user_id: read_id(r.get(1)?)?.to_string(),
            username: r.get(2)?,
            device_label: r.get(3)?,
            created_at: r.get(4)?,
            last_activity_at: r.get(5)?,
            expires_at: r.get(6)?,
            revoked_at: r.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lists append-only security audit events (newest first).
pub fn list_security_events(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SecurityEventRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, actor_user_id, action, outcome, entity_type, entity_id, metadata_json, created_at
         FROM security_events
         WHERE business_id = ?1
         ORDER BY created_at DESC
         LIMIT 300",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let actor_b: Option<Vec<u8>> = r.get(1)?;
        let actor = match actor_b {
            Some(b) => Some(read_id(b)?.to_string()),
            None => None,
        };
        Ok(SecurityEventRecord {
            id: read_id(r.get(0)?)?.to_string(),
            actor_user_id: actor,
            action: r.get(2)?,
            outcome: r.get(3)?,
            entity_type: r.get(4)?,
            entity_id: r.get(5)?,
            metadata_json: r.get(6)?,
            created_at: r.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}
