//! WAL-aware SQLite backup, integrity verification, and safe restore primitives.
//!
//! Uses SQLite's Online Backup API (`rusqlite::backup::Backup`) rather than
//! blindly copying live `.db` files while WAL is active.

use crate::{Database, DatabaseConfig, StorageError};
use rusqlite::Connection;
use rusqlite::backup::{Backup, StepResult};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;

/// Metadata returned after creating and verifying a backup snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupReport {
    /// Destination path of the backup file.
    pub path: String,
    /// Size in bytes of the backup snapshot.
    pub size_bytes: u64,
    /// Lowercase hex SHA-256 checksum of the backup file.
    pub sha256: String,
}

/// Creates a transactionally consistent, WAL-aware snapshot of `db` at `dest`.
///
/// Refuses to overwrite an existing file unless `overwrite` is `true`.
/// Verifies `PRAGMA integrity_check` on the written snapshot before returning.
pub fn create_verified_backup(
    db: &Database,
    dest: impl AsRef<Path>,
    overwrite: bool,
) -> Result<BackupReport, StorageError> {
    let dest_path = dest.as_ref();
    if dest_path.exists() {
        if !overwrite {
            return Err(StorageError::BackupAlreadyExists(
                dest_path.display().to_string(),
            ));
        }
        std::fs::remove_file(dest_path)?;
    }
    if let Some(parent) = dest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let mut dst_conn = Connection::open(dest_path)?;
    {
        let backup = Backup::new(db.connection(), &mut dst_conn)?;
        loop {
            match backup.step(256)? {
                StepResult::Done => break,
                StepResult::More | StepResult::Busy | StepResult::Locked => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                other => {
                    return Err(StorageError::BackupVerificationFailed(format!(
                        "unexpected backup step result: {other:?}"
                    )));
                }
            }
        }
    }
    drop(dst_conn);

    verify_backup_file(dest_path)
}

/// Opens a backup file in read-only mode, runs `PRAGMA integrity_check`,
/// and computes its SHA-256 checksum and byte size.
pub fn verify_backup_file(path: impl AsRef<Path>) -> Result<BackupReport, StorageError> {
    let path_ref = path.as_ref();
    let conn = Connection::open_with_flags(path_ref, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let status: String = conn.query_row("PRAGMA integrity_check;", [], |row| row.get(0))?;
    if !status.eq_ignore_ascii_case("ok") {
        return Err(StorageError::BackupVerificationFailed(format!(
            "backup failed integrity_check: {status}"
        )));
    }
    drop(conn);

    let bytes = std::fs::read(path_ref)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{byte:02x}");
    }

    Ok(BackupReport {
        path: path_ref.display().to_string(),
        size_bytes: bytes.len() as u64,
        sha256: hex,
    })
}

/// Verifies `backup_path` before restoring it to `target_db_path` using a
/// temporary staging file so the destination is never replaced with a corrupt backup.
pub fn restore_verified_backup(
    backup_path: impl AsRef<Path>,
    target_db_path: impl AsRef<Path>,
) -> Result<BackupReport, StorageError> {
    let report = verify_backup_file(backup_path.as_ref())?;
    let target = target_db_path.as_ref();
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let tmp_target = target.with_extension("restore_tmp");
    std::fs::copy(backup_path.as_ref(), &tmp_target)?;
    verify_backup_file(&tmp_target)?;

    // Clear stale WAL/SHM sidecar files if restoring over an existing path.
    let wal = target.with_extension("db-wal");
    let shm = target.with_extension("db-shm");
    if wal.exists() {
        let _ = std::fs::remove_file(wal);
    }
    if shm.exists() {
        let _ = std::fs::remove_file(shm);
    }
    std::fs::rename(&tmp_target, target)?;

    // Re-apply WAL mode and verify the restored DB opens cleanly.
    let restored = Database::open(target, DatabaseConfig::default())?;
    restored.verify_integrity()?;
    Ok(report)
}
