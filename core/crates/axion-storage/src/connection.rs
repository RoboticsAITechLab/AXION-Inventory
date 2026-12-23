//! SQLite connection lifecycle, pragmas, and explicit `BEGIN IMMEDIATE` transactions.

use crate::StorageError;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::path::Path;
use std::time::Duration;

/// Durability mode for SQLite WAL commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynchronousMode {
    /// Maximum durability against OS crash or unexpected power loss (recommended for retail billing).
    Full,
    /// Faster commits; safe against application crash, small risk of losing latest commit on power loss.
    Normal,
}

impl SynchronousMode {
    fn as_pragma_value(self) -> &'static str {
        match self {
            Self::Full => "FULL",
            Self::Normal => "NORMAL",
        }
    }
}

/// Configuration for opening an AXION Inventory SQLite database.
#[derive(Debug, Clone, Copy)]
pub struct DatabaseConfig {
    /// WAL durability mode. Defaults to `SynchronousMode::Full`.
    pub synchronous: SynchronousMode,
    /// Busy timeout waiting for transient locks. Defaults to 5,000 ms.
    pub busy_timeout: Duration,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            synchronous: SynchronousMode::Full,
            busy_timeout: Duration::from_millis(5_000),
        }
    }
}

/// Owned SQLite database handle configured with WAL, foreign keys, and safe pragmas.
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Opens (or creates) a local SQLite database at `path` using the given config.
    pub fn open(path: impl AsRef<Path>, config: DatabaseConfig) -> Result<Self, StorageError> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path_ref)?;
        configure_connection(&conn, config, true)?;
        Ok(Self { conn })
    }

    /// Opens an isolated in-memory SQLite database (primarily for tests).
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        configure_connection(&conn, DatabaseConfig::default(), false)?;
        Ok(Self { conn })
    }

    /// Returns the bundled SQLite engine version string (e.g., `"3.50.x"`).
    pub fn sqlite_version(&self) -> Result<String, StorageError> {
        let version: String = self
            .conn
            .query_row("SELECT sqlite_version()", [], |row| row.get(0))?;
        Ok(version)
    }

    /// Executes an atomic write operation inside a `BEGIN IMMEDIATE` transaction.
    ///
    /// Automatically rolls back if `f` returns an error or panics.
    pub fn with_write_tx<T, F>(&mut self, f: F) -> Result<T, StorageError>
    where
        F: FnOnce(&Transaction<'_>) -> Result<T, StorageError>,
    {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    /// Provides read-only or direct reference to the underlying connection.
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Provides mutable reference to the underlying connection (for migrations/backup).
    pub(crate) fn connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Runs `PRAGMA integrity_check` and returns `Ok(())` only if result is `"ok"`.
    pub fn verify_integrity(&self) -> Result<(), StorageError> {
        let status: String = self
            .conn
            .query_row("PRAGMA integrity_check;", [], |row| row.get(0))?;
        if status.eq_ignore_ascii_case("ok") {
            Ok(())
        } else {
            Err(StorageError::BackupVerificationFailed(format!(
                "integrity_check returned: {status}"
            )))
        }
    }
}

fn configure_connection(
    conn: &Connection,
    config: DatabaseConfig,
    enable_wal: bool,
) -> Result<(), StorageError> {
    conn.busy_timeout(config.busy_timeout)?;
    // Foreign key enforcement MUST be enabled per connection outside a transaction.
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    if enable_wal {
        let mode: String = conn.query_row("PRAGMA journal_mode = WAL;", [], |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(StorageError::BackupVerificationFailed(format!(
                "failed to enable WAL mode, got: {mode}"
            )));
        }
    }
    let pragma = format!(
        "PRAGMA synchronous = {}; PRAGMA temp_store = MEMORY;",
        config.synchronous.as_pragma_value()
    );
    conn.execute_batch(&pragma)?;
    Ok(())
}
