//! Storage layer error types for AXION Inventory.

use axion_domain::DomainError;
use thiserror::Error;

/// Errors produced by SQLite connection, migration, ledger, or backup operations.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Underlying SQLite error.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Domain validation or arithmetic error.
    #[error("domain error: {0}")]
    Domain(#[from] DomainError),

    /// Filesystem I/O error during database or backup operations.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// A previously applied migration's checksum does not match the embedded SQL.
    #[error(
        "migration checksum mismatch for v{version} ({name}): expected {expected}, found {actual}"
    )]
    MigrationChecksumMismatch {
        /// Migration version number.
        version: i64,
        /// Migration name.
        name: String,
        /// Checksum recorded in `schema_migrations`.
        expected: String,
        /// Checksum of embedded SQL.
        actual: String,
    },

    /// Backup file failed integrity or checksum verification.
    #[error("backup verification failed: {0}")]
    BackupVerificationFailed(String),

    /// Target backup file already exists and overwrite was not enabled.
    #[error("backup destination already exists: {0}")]
    BackupAlreadyExists(String),

    /// Requested record was not found within the active business context.
    #[error("{0}")]
    NotFound(String),

    /// Uniqueness, reference, or concurrency conflict.
    #[error("{0}")]
    Conflict(String),
}
