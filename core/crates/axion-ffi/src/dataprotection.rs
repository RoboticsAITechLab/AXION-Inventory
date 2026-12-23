//! Phase 8 FFI command router for Enterprise Data Protection, Encrypted Backups,
//! Scheduler, Recovery, Database Diagnostics, Maintenance, and Storage Status.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    BackupManifestRecord, BackupScheduleRecord, Database, DatabaseDiagnosticsReport,
    MaintenanceHistoryRecord, RecoveryHistoryRecord, StorageStatusReport, VerificationReport,
    create_managed_backup, delete_managed_backup, get_backup_schedule, get_storage_status,
    list_backup_manifests, list_maintenance_history, list_recovery_history,
    restore_managed_backup_to_path, run_database_diagnostics, run_database_optimize,
    run_wal_checkpoint, save_backup_schedule, verify_managed_backup,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum DataProtectionCommand {
    CreateManagedBackup {
        #[serde(default = "default_full")]
        backup_type: String,
        destination_dir: String,
        passphrase: Option<String>,
    },
    ListBackupManifests,
    VerifyManagedBackup {
        backup_id: String,
        #[serde(default)]
        level2_restore_test: bool,
        passphrase: Option<String>,
    },
    RestoreManagedBackup {
        backup_id: String,
        target_path: String,
        safety_backup_dir: String,
        passphrase: Option<String>,
    },
    DeleteManagedBackup {
        backup_id: String,
    },
    GetBackupSchedule {
        default_dir: String,
    },
    SaveBackupSchedule {
        enabled: bool,
        frequency: String,
        destination_dir: String,
        run_hour_utc: i64,
        max_backups: i64,
        encrypt_backups: bool,
    },
    RunDatabaseDiagnostics,
    RunWalCheckpoint,
    RunDatabaseOptimize,
    GetStorageStatus,
    ListRecoveryHistory,
    ListMaintenanceHistory,
}

fn default_full() -> String {
    "FULL".to_string()
}

#[derive(Serialize)]
struct BackupManifestDto {
    id: String,
    backup_type: String,
    file_path: String,
    file_size_bytes: u64,
    sha256_checksum: Option<String>,
    schema_version: i64,
    app_version: String,
    is_encrypted: bool,
    encryption_algo: Option<String>,
    verification_status: String,
    status: String,
    duration_ms: i64,
    error_message: Option<String>,
    is_protected: bool,
    created_at: i64,
    verified_at: Option<i64>,
}

impl From<BackupManifestRecord> for BackupManifestDto {
    fn from(r: BackupManifestRecord) -> Self {
        Self {
            id: r.id,
            backup_type: r.backup_type,
            file_path: r.file_path,
            file_size_bytes: r.file_size_bytes,
            sha256_checksum: r.sha256_checksum,
            schema_version: r.schema_version,
            app_version: r.app_version,
            is_encrypted: r.is_encrypted,
            encryption_algo: r.encryption_algo,
            verification_status: r.verification_status,
            status: r.status,
            duration_ms: r.duration_ms,
            error_message: r.error_message,
            is_protected: r.is_protected,
            created_at: r.created_at,
            verified_at: r.verified_at,
        }
    }
}

#[derive(Serialize)]
struct BackupScheduleDto {
    enabled: bool,
    frequency: String,
    destination_dir: String,
    run_hour_utc: i64,
    retain_daily: i64,
    retain_weekly: i64,
    retain_monthly: i64,
    max_backups: i64,
    encrypt_backups: bool,
    last_run_at: Option<i64>,
    next_run_at: Option<i64>,
}

impl From<BackupScheduleRecord> for BackupScheduleDto {
    fn from(r: BackupScheduleRecord) -> Self {
        Self {
            enabled: r.enabled,
            frequency: r.frequency,
            destination_dir: r.destination_dir,
            run_hour_utc: r.run_hour_utc,
            retain_daily: r.retain_daily,
            retain_weekly: r.retain_weekly,
            retain_monthly: r.retain_monthly,
            max_backups: r.max_backups,
            encrypt_backups: r.encrypt_backups,
            last_run_at: r.last_run_at,
            next_run_at: r.next_run_at,
        }
    }
}

#[derive(Serialize)]
struct RecoveryHistoryDto {
    id: String,
    backup_path: String,
    target_path: String,
    safety_backup_path: Option<String>,
    status: String,
    error_message: Option<String>,
    created_at: i64,
}

impl From<RecoveryHistoryRecord> for RecoveryHistoryDto {
    fn from(r: RecoveryHistoryRecord) -> Self {
        Self {
            id: r.id,
            backup_path: r.backup_path,
            target_path: r.target_path,
            safety_backup_path: r.safety_backup_path,
            status: r.status,
            error_message: r.error_message,
            created_at: r.created_at,
        }
    }
}

#[derive(Serialize)]
struct DiagnosticsDto {
    overall_status: String,
    sqlite_version: String,
    schema_version: i64,
    migration_count: i64,
    integrity_check: String,
    foreign_key_violations: i64,
    db_size_bytes: u64,
    wal_size_bytes: u64,
    duration_ms: i64,
}

impl From<DatabaseDiagnosticsReport> for DiagnosticsDto {
    fn from(r: DatabaseDiagnosticsReport) -> Self {
        Self {
            overall_status: r.overall_status,
            sqlite_version: r.sqlite_version,
            schema_version: r.schema_version,
            migration_count: r.migration_count,
            integrity_check: r.integrity_check,
            foreign_key_violations: r.foreign_key_violations,
            db_size_bytes: r.db_size_bytes,
            wal_size_bytes: r.wal_size_bytes,
            duration_ms: r.duration_ms,
        }
    }
}

#[derive(Serialize)]
struct StorageStatusDto {
    db_size_bytes: u64,
    backup_count: i64,
    total_backup_bytes: u64,
    oldest_backup_at: Option<i64>,
    latest_backup_at: Option<i64>,
    latest_verification_status: String,
}

impl From<StorageStatusReport> for StorageStatusDto {
    fn from(r: StorageStatusReport) -> Self {
        Self {
            db_size_bytes: r.db_size_bytes,
            backup_count: r.backup_count,
            total_backup_bytes: r.total_backup_bytes,
            oldest_backup_at: r.oldest_backup_at,
            latest_backup_at: r.latest_backup_at,
            latest_verification_status: r.latest_verification_status,
        }
    }
}

#[derive(Serialize)]
struct MaintenanceHistoryDto {
    id: String,
    operation: String,
    status: String,
    duration_ms: i64,
    details: Option<String>,
    created_at: i64,
}

impl From<MaintenanceHistoryRecord> for MaintenanceHistoryDto {
    fn from(r: MaintenanceHistoryRecord) -> Self {
        Self {
            id: r.id,
            operation: r.operation,
            status: r.status,
            duration_ms: r.duration_ms,
            details: r.details,
            created_at: r.created_at,
        }
    }
}

#[derive(Serialize)]
struct VerificationDto {
    backup_id: String,
    status: String,
    checksum_ok: bool,
    details: String,
}

impl From<VerificationReport> for VerificationDto {
    fn from(r: VerificationReport) -> Self {
        Self {
            backup_id: r.backup_id,
            status: r.status,
            checksum_ok: r.checksum_ok,
            details: r.details,
        }
    }
}

fn parse_uuid(s: &str, field: &str) -> Result<EntityId, (i32, String)> {
    EntityId::parse_str(s.trim()).map_err(|_| {
        err_json(
            STATUS_BAD_REQUEST,
            "INVALID_ID",
            format!("Invalid UUID for '{field}'."),
        )
    })
}

const DP_OPS: &[&str] = &[
    "create_managed_backup",
    "list_backup_manifests",
    "verify_managed_backup",
    "restore_managed_backup",
    "delete_managed_backup",
    "get_backup_schedule",
    "save_backup_schedule",
    "run_database_diagnostics",
    "run_wal_checkpoint",
    "run_database_optimize",
    "get_storage_status",
    "list_recovery_history",
    "list_maintenance_history",
];

/// Handles Phase 8 Data Protection JSON commands.
pub(crate) fn try_dispatch_dataprotection(
    db: &mut Database,
    bid: EntityId,
    db_path: &Path,
    req_json: &str,
) -> Option<(i32, String)> {
    let val: serde_json::Value = serde_json::from_str(req_json).ok()?;
    let op = val.get("op").and_then(|v| v.as_str())?;
    if !DP_OPS.contains(&op) {
        return None;
    }

    let cmd: DataProtectionCommand = match serde_json::from_value(val) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid data protection request: {e}"),
            ));
        }
    };

    let res = match cmd {
        DataProtectionCommand::CreateManagedBackup {
            backup_type,
            destination_dir,
            passphrase,
        } => match create_managed_backup(
            db,
            bid,
            &backup_type,
            Path::new(&destination_dir),
            passphrase.as_deref(),
        ) {
            Ok(v) => ok_json(BackupManifestDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        DataProtectionCommand::ListBackupManifests => match list_backup_manifests(db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(BackupManifestDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        DataProtectionCommand::VerifyManagedBackup {
            backup_id,
            level2_restore_test,
            passphrase,
        } => {
            let id = match parse_uuid(&backup_id, "backup_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match verify_managed_backup(db, bid, id, level2_restore_test, passphrase.as_deref()) {
                Ok(v) => ok_json(VerificationDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        DataProtectionCommand::RestoreManagedBackup {
            backup_id,
            target_path,
            safety_backup_dir,
            passphrase,
        } => {
            let id = match parse_uuid(&backup_id, "backup_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match restore_managed_backup_to_path(
                db,
                bid,
                id,
                Path::new(&target_path),
                Path::new(&safety_backup_dir),
                passphrase.as_deref(),
                None,
            ) {
                Ok(v) => ok_json(RecoveryHistoryDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        DataProtectionCommand::DeleteManagedBackup { backup_id } => {
            let id = match parse_uuid(&backup_id, "backup_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match delete_managed_backup(db, bid, id) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        DataProtectionCommand::GetBackupSchedule { default_dir } => {
            match get_backup_schedule(db, bid, &default_dir) {
                Ok(v) => ok_json(BackupScheduleDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        DataProtectionCommand::SaveBackupSchedule {
            enabled,
            frequency,
            destination_dir,
            run_hour_utc,
            max_backups,
            encrypt_backups,
        } => match save_backup_schedule(
            db,
            bid,
            enabled,
            &frequency,
            &destination_dir,
            run_hour_utc,
            max_backups,
            encrypt_backups,
        ) {
            Ok(v) => ok_json(BackupScheduleDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        DataProtectionCommand::RunDatabaseDiagnostics => {
            match run_database_diagnostics(db, bid, Some(db_path)) {
                Ok(v) => ok_json(DiagnosticsDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        DataProtectionCommand::RunWalCheckpoint => match run_wal_checkpoint(db, bid) {
            Ok(v) => ok_json(MaintenanceHistoryDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        DataProtectionCommand::RunDatabaseOptimize => match run_database_optimize(db, bid) {
            Ok(v) => ok_json(MaintenanceHistoryDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        DataProtectionCommand::GetStorageStatus => {
            match get_storage_status(db, bid, Some(db_path)) {
                Ok(v) => ok_json(StorageStatusDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        DataProtectionCommand::ListRecoveryHistory => match list_recovery_history(db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(RecoveryHistoryDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        DataProtectionCommand::ListMaintenanceHistory => match list_maintenance_history(db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(MaintenanceHistoryDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
    };

    Some(res)
}
