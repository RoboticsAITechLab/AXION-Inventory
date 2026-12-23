//! Phase 8 Enterprise Data Protection: Encrypted Backups (AES-256-GCM + Argon2id),
//! Manifests, L1/L2 Verification, Scheduler & Retention, Staged Recovery,
//! Database Diagnostics, Maintenance, and System Health Monitoring.

use crate::backup::{create_verified_backup, verify_backup_file};
use crate::{Database, StorageError, current_schema_version};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::Argon2;
use axion_domain::{EntityId, UtcTimestamp};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Instant;

const ENC_MAGIC: &[u8; 6] = b"AXENC1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const HEADER_LEN: usize = ENC_MAGIC.len() + SALT_LEN + NONCE_LEN;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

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

fn sha256_hex_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn derive_key_argon2id(passphrase: &str, salt: &[u8; SALT_LEN]) -> Result<[u8; 32], StorageError> {
    if passphrase.len() < 8 {
        return Err(StorageError::Conflict(
            "backup encryption passphrase must be at least 8 characters".to_string(),
        ));
    }
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| StorageError::Conflict(format!("key derivation failed: {e}")))?;
    Ok(key)
}

/// Encrypts raw backup bytes with AES-256-GCM using an Argon2id-derived key.
/// Format: `AXENC1` (6B) || salt (16B) || nonce (12B) || ciphertext+tag.
pub fn encrypt_backup_bytes(plaintext: &[u8], passphrase: &str) -> Result<Vec<u8>, StorageError> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::getrandom(&mut salt)
        .map_err(|e| StorageError::Conflict(format!("OS CSPRNG failure: {e}")))?;
    getrandom::getrandom(&mut nonce_bytes)
        .map_err(|e| StorageError::Conflict(format!("OS CSPRNG failure: {e}")))?;

    let key = derive_key_argon2id(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| StorageError::Conflict(format!("cipher init failed: {e}")))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| StorageError::Conflict(format!("backup encryption failed: {e}")))?;

    let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    out.extend_from_slice(ENC_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts an `AXENC1` AES-256-GCM encrypted backup buffer.
pub fn decrypt_backup_bytes(encrypted: &[u8], passphrase: &str) -> Result<Vec<u8>, StorageError> {
    if encrypted.len() < HEADER_LEN + 16 {
        return Err(StorageError::BackupVerificationFailed(
            "encrypted backup is truncated or invalid".to_string(),
        ));
    }
    if &encrypted[..ENC_MAGIC.len()] != ENC_MAGIC {
        return Err(StorageError::BackupVerificationFailed(
            "invalid encrypted backup header".to_string(),
        ));
    }
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&encrypted[ENC_MAGIC.len()..ENC_MAGIC.len() + SALT_LEN]);
    let nonce_start = ENC_MAGIC.len() + SALT_LEN;
    let nonce_bytes = &encrypted[nonce_start..HEADER_LEN];
    let ciphertext = &encrypted[HEADER_LEN..];

    let key = derive_key_argon2id(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| StorageError::Conflict(format!("cipher init failed: {e}")))?;
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher.decrypt(nonce, ciphertext).map_err(|_| {
        StorageError::BackupVerificationFailed(
            "decryption failed: wrong passphrase or tampered backup".to_string(),
        )
    })
}

/// Persisted backup manifest record.
#[derive(Debug, Clone)]
pub struct BackupManifestRecord {
    /// Backup UUID.
    pub id: String,
    /// Backup type (`FULL`, `MANUAL`, `SCHEDULED`, `PRE_MAINTENANCE`, `PRE_RESTORE`, `PRE_MIGRATION`).
    pub backup_type: String,
    /// Absolute file path on disk.
    pub file_path: String,
    /// File size in bytes.
    pub file_size_bytes: u64,
    /// SHA-256 hex digest.
    pub sha256_checksum: Option<String>,
    /// SQLite schema version (`PRAGMA user_version`).
    pub schema_version: i64,
    /// Application version string.
    pub app_version: String,
    /// Whether encrypted with AES-256-GCM.
    pub is_encrypted: bool,
    /// Encryption algorithm label.
    pub encryption_algo: Option<String>,
    /// Verification state (`PENDING`, `VERIFIED_L1`, `VERIFIED_L2`, `FAILED`).
    pub verification_status: String,
    /// Status (`COMPLETED`, `FAILED`).
    pub status: String,
    /// Elapsed creation duration in ms.
    pub duration_ms: i64,
    /// Optional error message.
    pub error_message: Option<String>,
    /// Whether protected from retention cleanup.
    pub is_protected: bool,
    /// Creation timestamp UTC epoch ms.
    pub created_at: i64,
    /// Last verification timestamp UTC epoch ms.
    pub verified_at: Option<i64>,
}

/// Persistent backup scheduler & retention configuration.
#[derive(Debug, Clone)]
pub struct BackupScheduleRecord {
    /// Whether automated scheduling is enabled.
    pub enabled: bool,
    /// `DAILY`, `WEEKLY`, or `MONTHLY`.
    pub frequency: String,
    /// Default backup destination directory.
    pub destination_dir: String,
    /// UTC hour (0–23).
    pub run_hour_utc: i64,
    /// Daily retention count.
    pub retain_daily: i64,
    /// Weekly retention count.
    pub retain_weekly: i64,
    /// Monthly retention count.
    pub retain_monthly: i64,
    /// Hard maximum number of retained backups.
    pub max_backups: i64,
    /// Whether scheduled backups should be encrypted.
    pub encrypt_backups: bool,
    /// Last run UTC epoch ms.
    pub last_run_at: Option<i64>,
    /// Next run UTC epoch ms.
    pub next_run_at: Option<i64>,
}

/// Recovery history entry.
#[derive(Debug, Clone)]
pub struct RecoveryHistoryRecord {
    /// Recovery UUID.
    pub id: String,
    /// Source backup path.
    pub backup_path: String,
    /// Target database path.
    pub target_path: String,
    /// Safety backup created before replacement.
    pub safety_backup_path: Option<String>,
    /// Status (`COMPLETED`, `FAILED`).
    pub status: String,
    /// Optional error message.
    pub error_message: Option<String>,
    /// Created UTC epoch ms.
    pub created_at: i64,
}

/// Database diagnostic report.
#[derive(Debug, Clone)]
pub struct DatabaseDiagnosticsReport {
    /// Overall status (`Healthy`, `Warning`, `Critical`).
    pub overall_status: String,
    /// SQLite engine version.
    pub sqlite_version: String,
    /// Applied schema version.
    pub schema_version: i64,
    /// Number of applied migrations.
    pub migration_count: i64,
    /// `PRAGMA integrity_check` result.
    pub integrity_check: String,
    /// Number of foreign-key violations detected.
    pub foreign_key_violations: i64,
    /// Database file size in bytes.
    pub db_size_bytes: u64,
    /// WAL file size in bytes (0 if absent).
    pub wal_size_bytes: u64,
    /// Total duration in ms.
    pub duration_ms: i64,
}

/// Storage utilization summary.
#[derive(Debug, Clone)]
pub struct StorageStatusReport {
    /// Active database size in bytes.
    pub db_size_bytes: u64,
    /// Number of completed backups in manifest.
    pub backup_count: i64,
    /// Sum of backup file sizes in bytes.
    pub total_backup_bytes: u64,
    /// Oldest backup timestamp UTC epoch ms.
    pub oldest_backup_at: Option<i64>,
    /// Latest backup timestamp UTC epoch ms.
    pub latest_backup_at: Option<i64>,
    /// Latest verification status.
    pub latest_verification_status: String,
}

/// Maintenance history row.
#[derive(Debug, Clone)]
pub struct MaintenanceHistoryRecord {
    /// Maintenance UUID.
    pub id: String,
    /// Operation name.
    pub operation: String,
    /// Status (`OK`, `WARNING`, `FAILED`).
    pub status: String,
    /// Duration in ms.
    pub duration_ms: i64,
    /// Details message.
    pub details: Option<String>,
    /// Created UTC epoch ms.
    pub created_at: i64,
}

/// Verification result report.
#[derive(Debug, Clone)]
pub struct VerificationReport {
    /// Backup ID.
    pub backup_id: String,
    /// Verification level (`VERIFIED_L1`, `VERIFIED_L2`, `FAILED`).
    pub status: String,
    /// Checksum match flag.
    pub checksum_ok: bool,
    /// Integrity check message.
    pub details: String,
}

/// Creates a WAL-consistent backup (optionally AES-256-GCM encrypted), verifies it,
/// and records a manifest entry in `backup_manifests`.
pub fn create_managed_backup(
    db: &mut Database,
    business_id: EntityId,
    backup_type: &str,
    destination_dir: &Path,
    passphrase: Option<&str>,
) -> Result<BackupManifestRecord, StorageError> {
    let btype = backup_type.trim().to_ascii_uppercase();
    if !matches!(
        btype.as_str(),
        "FULL" | "MANUAL" | "SCHEDULED" | "PRE_MAINTENANCE" | "PRE_RESTORE" | "PRE_MIGRATION"
    ) {
        return Err(StorageError::Conflict(format!(
            "unsupported backup type: {btype}"
        )));
    }

    std::fs::create_dir_all(destination_dir)?;
    let start = Instant::now();
    let now = UtcTimestamp::now().epoch_millis();
    let backup_id = EntityId::new_v7();
    let schema_version = current_schema_version(db)?;
    let encrypt = passphrase.is_some_and(|p| !p.is_empty());

    let ext = if encrypt { "axbak.enc" } else { "db" };
    let file_name = format!("axion_{}_{now}.{ext}", btype.to_ascii_lowercase());
    let final_path = destination_dir.join(file_name);
    let tmp_plain = destination_dir.join(format!(".tmp_{now}.db"));

    // Always create consistent unencrypted snapshot first via SQLite Online Backup API.
    let plain_report = create_verified_backup(db, &tmp_plain, true)?;
    let (file_size_bytes, checksum, encryption_algo) =
        if let Some(pass) = passphrase.filter(|p| !p.is_empty()) {
            let plain_bytes = std::fs::read(&tmp_plain)?;
            let _ = std::fs::remove_file(&tmp_plain);
            let enc_bytes = encrypt_backup_bytes(&plain_bytes, pass)?;
            let tmp_enc = final_path.with_extension("tmp_enc");
            std::fs::write(&tmp_enc, &enc_bytes)?;
            std::fs::rename(&tmp_enc, &final_path)?;
            (
                enc_bytes.len() as u64,
                sha256_hex_bytes(&enc_bytes),
                Some("AES-256-GCM+Argon2id".to_string()),
            )
        } else {
            std::fs::rename(&tmp_plain, &final_path)?;
            (plain_report.size_bytes, plain_report.sha256, None)
        };

    let duration_ms = i64::try_from(start.elapsed().as_millis()).unwrap_or(0);
    let file_path_str = final_path.display().to_string();

    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO backup_manifests (
                id, business_id, backup_type, file_path, file_size_bytes, sha256_checksum,
                schema_version, app_version, is_encrypted, encryption_algo,
                verification_status, status, duration_ms, is_protected, created_at, verified_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'VERIFIED_L1', 'COMPLETED', ?11, 0, ?12, ?12)",
            params![
                backup_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                btype,
                file_path_str,
                i64::try_from(file_size_bytes).unwrap_or(0),
                checksum,
                schema_version,
                APP_VERSION,
                i64::from(encrypt),
                encryption_algo,
                duration_ms,
                now
            ],
        )?;
        Ok(())
    })?;

    Ok(BackupManifestRecord {
        id: backup_id.to_string(),
        backup_type: btype,
        file_path: file_path_str,
        file_size_bytes,
        sha256_checksum: Some(checksum),
        schema_version,
        app_version: APP_VERSION.to_string(),
        is_encrypted: encrypt,
        encryption_algo,
        verification_status: "VERIFIED_L1".to_string(),
        status: "COMPLETED".to_string(),
        duration_ms,
        error_message: None,
        is_protected: false,
        created_at: now,
        verified_at: Some(now),
    })
}

/// Lists all backup manifests ordered newest first.
pub fn list_backup_manifests(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<BackupManifestRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, backup_type, file_path, file_size_bytes, sha256_checksum,
                schema_version, app_version, is_encrypted, encryption_algo,
                verification_status, status, duration_ms, error_message,
                is_protected, created_at, verified_at
         FROM backup_manifests
         WHERE business_id = ?1
         ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(BackupManifestRecord {
            id: read_id(r.get(0)?)?.to_string(),
            backup_type: r.get(1)?,
            file_path: r.get(2)?,
            file_size_bytes: u64::try_from(r.get::<_, i64>(3)?.max(0)).unwrap_or(0),
            sha256_checksum: r.get(4)?,
            schema_version: r.get(5)?,
            app_version: r.get(6)?,
            is_encrypted: r.get::<_, i64>(7)? != 0,
            encryption_algo: r.get(8)?,
            verification_status: r.get(9)?,
            status: r.get(10)?,
            duration_ms: r.get(11)?,
            error_message: r.get(12)?,
            is_protected: r.get::<_, i64>(13)? != 0,
            created_at: r.get(14)?,
            verified_at: r.get(15)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Performs Level 1 (structural/checksum) or Level 2 (isolated decrypt+restore+FK check) verification.
pub fn verify_managed_backup(
    db: &mut Database,
    business_id: EntityId,
    backup_id: EntityId,
    level2_restore_test: bool,
    passphrase: Option<&str>,
) -> Result<VerificationReport, StorageError> {
    let (file_path, expected_sha, is_encrypted): (String, Option<String>, bool) = db
        .connection()
        .query_row(
            "SELECT file_path, sha256_checksum, is_encrypted
             FROM backup_manifests WHERE id = ?1 AND business_id = ?2",
            params![
                backup_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)),
        )
        .optional()?
        .ok_or_else(|| StorageError::NotFound("backup manifest not found".to_string()))?;

    let path = PathBuf::from(&file_path);
    if !path.exists() {
        return Err(StorageError::BackupVerificationFailed(format!(
            "backup file missing on disk: {file_path}"
        )));
    }
    let bytes = std::fs::read(&path)?;
    let actual_sha = sha256_hex_bytes(&bytes);
    let checksum_ok = expected_sha.as_deref() == Some(actual_sha.as_str());
    if !checksum_ok {
        return Err(StorageError::BackupVerificationFailed(
            "SHA-256 checksum mismatch".to_string(),
        ));
    }

    let (status, details) = if level2_restore_test {
        let isolated = std::env::temp_dir().join(format!("axion_verify_{backup_id}.db"));
        let plain_bytes = if is_encrypted {
            let pass = passphrase.ok_or_else(|| {
                StorageError::BackupVerificationFailed(
                    "passphrase required to decrypt and verify encrypted backup".to_string(),
                )
            })?;
            decrypt_backup_bytes(&bytes, pass)?
        } else {
            bytes
        };
        std::fs::write(&isolated, &plain_bytes)?;
        let report = verify_backup_file(&isolated);
        let fk_err = if report.is_ok() {
            let conn =
                Connection::open_with_flags(&isolated, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let fk_count: i64 = conn
                .prepare("PRAGMA foreign_key_check;")?
                .query_map([], |_| Ok(1i64))?
                .count() as i64;
            if fk_count > 0 {
                Some(format!("{fk_count} foreign key violation(s) found"))
            } else {
                None
            }
        } else {
            None
        };
        let _ = std::fs::remove_file(&isolated);
        report?;
        if let Some(err) = fk_err {
            return Err(StorageError::BackupVerificationFailed(err));
        }
        (
            "VERIFIED_L2".to_string(),
            "Checksum, decryption, SQLite integrity_check, and foreign_key_check all passed."
                .to_string(),
        )
    } else {
        if !is_encrypted {
            verify_backup_file(&path)?;
        } else if bytes.len() < HEADER_LEN + 16 || &bytes[..ENC_MAGIC.len()] != ENC_MAGIC {
            return Err(StorageError::BackupVerificationFailed(
                "invalid encrypted backup header".to_string(),
            ));
        }
        (
            "VERIFIED_L1".to_string(),
            "Structural check and SHA-256 checksum passed.".to_string(),
        )
    };

    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "UPDATE backup_manifests SET verification_status = ?2, verified_at = ?3 WHERE id = ?1",
            params![backup_id.as_bytes().as_slice(), status, now],
        )?;
        Ok(())
    })?;

    Ok(VerificationReport {
        backup_id: backup_id.to_string(),
        status,
        checksum_ok,
        details,
    })
}

/// Restores a selected backup to `target_path` (alternate or staged recovery location),
/// ALWAYS creating a pre-restore safety backup of `db` first.
pub fn restore_managed_backup_to_path(
    db: &mut Database,
    business_id: EntityId,
    backup_id: EntityId,
    target_path: &Path,
    safety_backup_dir: &Path,
    passphrase: Option<&str>,
    actor_user_id: Option<EntityId>,
) -> Result<RecoveryHistoryRecord, StorageError> {
    let safety = create_managed_backup(db, business_id, "PRE_RESTORE", safety_backup_dir, None)?;
    let (file_path, is_encrypted): (String, bool) = db.connection().query_row(
        "SELECT file_path, is_encrypted FROM backup_manifests WHERE id = ?1 AND business_id = ?2",
        params![
            backup_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice()
        ],
        |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
    )?;

    let bytes = std::fs::read(&file_path)?;
    let plain_bytes = if is_encrypted {
        let pass = passphrase.ok_or_else(|| {
            StorageError::BackupVerificationFailed(
                "passphrase required for encrypted backup".to_string(),
            )
        })?;
        decrypt_backup_bytes(&bytes, pass)?
    } else {
        bytes
    };

    let staged = target_path.with_extension("restore_stage.db");
    if let Some(parent) = target_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&staged, &plain_bytes)?;
    verify_backup_file(&staged)?;
    std::fs::rename(&staged, target_path)?;

    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    let target_str = target_path.display().to_string();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO recovery_history (
                id, business_id, backup_id, backup_path, target_path,
                safety_backup_path, status, actor_user_id, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'COMPLETED', ?7, ?8)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                backup_id.as_bytes().as_slice(),
                file_path,
                target_str,
                safety.file_path,
                actor_user_id.map(|u| u.as_bytes().to_vec()),
                now
            ],
        )?;
        Ok(())
    })?;

    Ok(RecoveryHistoryRecord {
        id: id.to_string(),
        backup_path: file_path,
        target_path: target_str,
        safety_backup_path: Some(safety.file_path),
        status: "COMPLETED".to_string(),
        error_message: None,
        created_at: now,
    })
}

/// Safely deletes an eligible unprotected backup (never deletes the sole remaining valid backup).
pub fn delete_managed_backup(
    db: &mut Database,
    business_id: EntityId,
    backup_id: EntityId,
) -> Result<(), StorageError> {
    let (file_path, is_protected): (String, bool) = db.connection().query_row(
        "SELECT file_path, is_protected FROM backup_manifests WHERE id = ?1 AND business_id = ?2",
        params![
            backup_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice()
        ],
        |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
    )?;
    if is_protected {
        return Err(StorageError::Conflict(
            "backup is protected by retention policy and cannot be deleted".to_string(),
        ));
    }
    let completed_count: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM backup_manifests WHERE business_id = ?1 AND status = 'COMPLETED'",
        [business_id.as_bytes().as_slice()],
        |r| r.get(0),
    )?;
    if completed_count <= 1 {
        return Err(StorageError::Conflict(
            "cannot delete the only valid remaining backup".to_string(),
        ));
    }
    let p = Path::new(&file_path);
    if p.exists() {
        std::fs::remove_file(p)?;
    }
    db.with_write_tx(|tx| {
        tx.execute(
            "DELETE FROM backup_manifests WHERE id = ?1 AND business_id = ?2",
            params![
                backup_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
        )?;
        Ok(())
    })
}

/// Returns or initializes the persistent backup schedule.
pub fn get_backup_schedule(
    db: &mut Database,
    business_id: EntityId,
    default_dir: &str,
) -> Result<BackupScheduleRecord, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT OR IGNORE INTO backup_schedule (business_id, destination_dir, updated_at)
             VALUES (?1, ?2, ?3)",
            params![business_id.as_bytes().as_slice(), default_dir, now],
        )?;
        let row = tx.query_row(
            "SELECT enabled, frequency, destination_dir, run_hour_utc,
                    retain_daily, retain_weekly, retain_monthly, max_backups,
                    encrypt_backups, last_run_at, next_run_at
             FROM backup_schedule WHERE business_id = ?1",
            [business_id.as_bytes().as_slice()],
            |r| {
                Ok(BackupScheduleRecord {
                    enabled: r.get::<_, i64>(0)? != 0,
                    frequency: r.get(1)?,
                    destination_dir: r.get(2)?,
                    run_hour_utc: r.get(3)?,
                    retain_daily: r.get(4)?,
                    retain_weekly: r.get(5)?,
                    retain_monthly: r.get(6)?,
                    max_backups: r.get(7)?,
                    encrypt_backups: r.get::<_, i64>(8)? != 0,
                    last_run_at: r.get(9)?,
                    next_run_at: r.get(10)?,
                })
            },
        )?;
        Ok(row)
    })
}

/// Updates persistent backup schedule and retention settings.
#[allow(clippy::too_many_arguments)]
pub fn save_backup_schedule(
    db: &mut Database,
    business_id: EntityId,
    enabled: bool,
    frequency: &str,
    destination_dir: &str,
    run_hour_utc: i64,
    max_backups: i64,
    encrypt_backups: bool,
) -> Result<BackupScheduleRecord, StorageError> {
    let freq = frequency.trim().to_ascii_uppercase();
    if !matches!(freq.as_str(), "DAILY" | "WEEKLY" | "MONTHLY") {
        return Err(StorageError::Conflict(format!("invalid frequency: {freq}")));
    }
    let now = UtcTimestamp::now().epoch_millis();
    let interval_ms: i64 = match freq.as_str() {
        "DAILY" => 86_400_000,
        "WEEKLY" => 7 * 86_400_000,
        _ => 30 * 86_400_000,
    };
    let next_run_at = if enabled {
        Some(now + interval_ms)
    } else {
        None
    };
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO backup_schedule (
                business_id, enabled, frequency, destination_dir, run_hour_utc,
                max_backups, encrypt_backups, next_run_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(business_id) DO UPDATE SET
                enabled = excluded.enabled,
                frequency = excluded.frequency,
                destination_dir = excluded.destination_dir,
                run_hour_utc = excluded.run_hour_utc,
                max_backups = excluded.max_backups,
                encrypt_backups = excluded.encrypt_backups,
                next_run_at = excluded.next_run_at,
                updated_at = excluded.updated_at",
            params![
                business_id.as_bytes().as_slice(),
                i64::from(enabled),
                freq,
                destination_dir.trim(),
                run_hour_utc.clamp(0, 23),
                max_backups.max(1),
                i64::from(encrypt_backups),
                next_run_at,
                now
            ],
        )?;
        Ok(())
    })?;
    get_backup_schedule(db, business_id, destination_dir)
}

/// Runs read-only database diagnostics and records the result in `maintenance_history`.
pub fn run_database_diagnostics(
    db: &mut Database,
    business_id: EntityId,
    db_file_path: Option<&Path>,
) -> Result<DatabaseDiagnosticsReport, StorageError> {
    let start = Instant::now();
    let sqlite_version = db.sqlite_version()?;
    let schema_version = current_schema_version(db)?;
    let migration_count: i64 =
        db.connection()
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))?;
    let integrity_check: String =
        db.connection()
            .query_row("PRAGMA integrity_check;", [], |r| r.get(0))?;
    let fk_violations: i64 = db
        .connection()
        .prepare("PRAGMA foreign_key_check;")?
        .query_map([], |_| Ok(1i64))?
        .count() as i64;

    let (db_size_bytes, wal_size_bytes) = if let Some(p) = db_file_path {
        let db_sz = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let wal_sz = std::fs::metadata(p.with_extension("db-wal"))
            .map(|m| m.len())
            .unwrap_or(0);
        (db_sz, wal_sz)
    } else {
        (0, 0)
    };

    let overall_status = if !integrity_check.eq_ignore_ascii_case("ok") {
        "Critical"
    } else if fk_violations > 0 {
        "Warning"
    } else {
        "Healthy"
    };
    let duration_ms = i64::try_from(start.elapsed().as_millis()).unwrap_or(0);
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        tx.execute(
            "INSERT INTO maintenance_history (id, business_id, operation, status, duration_ms, details, created_at)
             VALUES (?1, ?2, 'DIAGNOSTICS', ?3, ?4, ?5, ?6)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                if overall_status == "Healthy" { "OK" } else { "WARNING" },
                duration_ms,
                format!("integrity={integrity_check}, fk_violations={fk_violations}"),
                now
            ],
        )?;
        Ok(())
    })?;

    Ok(DatabaseDiagnosticsReport {
        overall_status: overall_status.to_string(),
        sqlite_version,
        schema_version,
        migration_count,
        integrity_check,
        foreign_key_violations: fk_violations,
        db_size_bytes,
        wal_size_bytes,
        duration_ms,
    })
}

/// Runs a non-blocking passive WAL checkpoint and records the maintenance event.
pub fn run_wal_checkpoint(
    db: &mut Database,
    business_id: EntityId,
) -> Result<MaintenanceHistoryRecord, StorageError> {
    let start = Instant::now();
    let (busy, log_frames, checkpointed): (i64, i64, i64) =
        db.connection()
            .query_row("PRAGMA wal_checkpoint(PASSIVE);", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
    let duration_ms = i64::try_from(start.elapsed().as_millis()).unwrap_or(0);
    let details = format!("busy={busy}, log_frames={log_frames}, checkpointed={checkpointed}");
    let status = if busy == 0 { "OK" } else { "WARNING" };
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO maintenance_history (id, business_id, operation, status, duration_ms, details, created_at)
             VALUES (?1, ?2, 'WAL_CHECKPOINT', ?3, ?4, ?5, ?6)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                status,
                duration_ms,
                details,
                now
            ],
        )?;
        Ok(())
    })?;
    Ok(MaintenanceHistoryRecord {
        id: id.to_string(),
        operation: "WAL_CHECKPOINT".to_string(),
        status: status.to_string(),
        duration_ms,
        details: Some(details),
        created_at: now,
    })
}

/// Runs `PRAGMA optimize;` and records the maintenance event.
pub fn run_database_optimize(
    db: &mut Database,
    business_id: EntityId,
) -> Result<MaintenanceHistoryRecord, StorageError> {
    let start = Instant::now();
    db.connection().execute_batch("PRAGMA optimize;")?;
    let duration_ms = i64::try_from(start.elapsed().as_millis()).unwrap_or(0);
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    let details = "SQLite query planner statistics updated.".to_string();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO maintenance_history (id, business_id, operation, status, duration_ms, details, created_at)
             VALUES (?1, ?2, 'OPTIMIZE', 'OK', ?3, ?4, ?5)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                duration_ms,
                details,
                now
            ],
        )?;
        Ok(())
    })?;
    Ok(MaintenanceHistoryRecord {
        id: id.to_string(),
        operation: "OPTIMIZE".to_string(),
        status: "OK".to_string(),
        duration_ms,
        details: Some(details),
        created_at: now,
    })
}

/// Returns current storage metrics across database and backup manifests.
pub fn get_storage_status(
    db: &Database,
    business_id: EntityId,
    db_file_path: Option<&Path>,
) -> Result<StorageStatusReport, StorageError> {
    let db_size_bytes = db_file_path
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0);
    let (count, total_bytes, oldest, latest): (i64, i64, Option<i64>, Option<i64>) =
        db.connection().query_row(
            "SELECT COUNT(*), COALESCE(SUM(file_size_bytes), 0), MIN(created_at), MAX(created_at)
             FROM backup_manifests WHERE business_id = ?1 AND status = 'COMPLETED'",
            [business_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
    let latest_ver: String = db
        .connection()
        .query_row(
            "SELECT verification_status FROM backup_manifests
             WHERE business_id = ?1 AND status = 'COMPLETED'
             ORDER BY created_at DESC LIMIT 1",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| "NONE".to_string());

    Ok(StorageStatusReport {
        db_size_bytes,
        backup_count: count,
        total_backup_bytes: u64::try_from(total_bytes.max(0)).unwrap_or(0),
        oldest_backup_at: oldest,
        latest_backup_at: latest,
        latest_verification_status: latest_ver,
    })
}

/// Lists recovery history records (newest first).
pub fn list_recovery_history(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<RecoveryHistoryRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, backup_path, target_path, safety_backup_path, status, error_message, created_at
         FROM recovery_history WHERE business_id = ?1 ORDER BY created_at DESC LIMIT 100",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(RecoveryHistoryRecord {
            id: read_id(r.get(0)?)?.to_string(),
            backup_path: r.get(1)?,
            target_path: r.get(2)?,
            safety_backup_path: r.get(3)?,
            status: r.get(4)?,
            error_message: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lists maintenance history records (newest first).
pub fn list_maintenance_history(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<MaintenanceHistoryRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, operation, status, duration_ms, details, created_at
         FROM maintenance_history WHERE business_id = ?1 ORDER BY created_at DESC LIMIT 100",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(MaintenanceHistoryRecord {
            id: read_id(r.get(0)?)?.to_string(),
            operation: r.get(1)?,
            status: r.get(2)?,
            duration_ms: r.get(3)?,
            details: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}
