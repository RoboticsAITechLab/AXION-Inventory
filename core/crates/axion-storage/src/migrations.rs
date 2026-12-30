//! Ordered, checksummed, transactional SQLite migration runner.

use crate::{Database, StorageError};
use axion_domain::UtcTimestamp;
use rusqlite::{Connection, TransactionBehavior};
use sha2::{Digest, Sha256};

/// A single forward-only SQL schema migration embedded in the binary.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// Strictly increasing migration version number.
    pub version: i64,
    /// Human-readable migration name.
    pub name: &'static str,
    /// SQL statements executed inside a single transaction.
    pub sql: &'static str,
}

/// Built-in production migration list for AXION Inventory.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: include_str!("../migrations/0001_initial_schema.sql"),
    },
    Migration {
        version: 2,
        name: "product_management",
        sql: include_str!("../migrations/0002_product_management.sql"),
    },
    Migration {
        version: 3,
        name: "inventory_management",
        sql: include_str!("../migrations/0003_inventory_management.sql"),
    },
    Migration {
        version: 4,
        name: "procurement_sales_billing",
        sql: include_str!("../migrations/0004_procurement_sales_billing.sql"),
    },
    Migration {
        version: 5,
        name: "accounting_bi",
        sql: include_str!("../migrations/0005_accounting_bi.sql"),
    },
    Migration {
        version: 6,
        name: "security_rbac",
        sql: include_str!("../migrations/0006_security_rbac.sql"),
    },
    Migration {
        version: 7,
        name: "data_protection",
        sql: include_str!("../migrations/0007_data_protection.sql"),
    },
    Migration {
        version: 8,
        name: "warehouses_and_verification",
        sql: include_str!("../migrations/0008_warehouses_and_verification.sql"),
    },
    Migration {
        version: 9,
        name: "international_config",
        sql: include_str!("../migrations/0009_international_config.sql"),
    },
    Migration {
        version: 10,
        name: "fifo_traceability",
        sql: include_str!("../migrations/0010_fifo_traceability.sql"),
    },
    Migration {
        version: 11,
        name: "hardening_returns_warehouse_fifo",
        sql: include_str!("../migrations/0011_hardening_returns_warehouse_fifo.sql"),
    },
    Migration {
        version: 12,
        name: "part3_purchase_supplier",
        sql: include_str!("../migrations/0012_part3_purchase_supplier.sql"),
    },
    Migration {
        version: 13,
        name: "supplier_payments",
        sql: include_str!("../migrations/0013_supplier_payments.sql"),
    },
    Migration {
        version: 14,
        name: "customer_crm",
        sql: include_str!("../migrations/0014_customer_crm.sql"),
    },
    Migration {
        version: 15,
        name: "customer_sku_pricing",
        sql: include_str!("../migrations/0015_customer_sku_pricing.sql"),
    },
    Migration {
        version: 16,
        name: "hsn_sac_codes",
        sql: include_str!("../migrations/0016_hsn_sac_codes.sql"),
    },
    Migration {
        version: 17,
        name: "global_country_config",
        sql: include_str!("../migrations/0017_global_country_config.sql"),
    },
    Migration {
        version: 18,
        name: "universal_tax_engine",
        sql: include_str!("../migrations/0018_universal_tax_engine.sql"),
    },
    Migration {
        version: 19,
        name: "country_identity_and_auto_gl",
        sql: include_str!("../migrations/0019_country_identity_and_auto_gl.sql"),
    },
    Migration {
        version: 20,
        name: "return_tax_accounting",
        sql: include_str!("../migrations/0020_return_tax_accounting.sql"),
    },
];

/// Metadata describing an applied migration row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMigration {
    /// Migration version number.
    pub version: i64,
    /// Migration name.
    pub name: String,
    /// Hex-encoded SHA-256 checksum of the migration SQL.
    pub checksum: String,
    /// UTC epoch milliseconds when applied.
    pub applied_at: i64,
}

/// Computes the lowercase hex SHA-256 checksum of a migration SQL string.
pub fn compute_checksum(sql: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(sql.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn ensure_migrations_table(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version     INTEGER PRIMARY KEY CHECK (version >= 1),
            name        TEXT    NOT NULL,
            checksum    TEXT    NOT NULL CHECK (length(checksum) = 64),
            applied_at  INTEGER NOT NULL
        ) STRICT;",
    )?;
    Ok(())
}

/// Returns all applied migrations ordered by version ascending.
pub fn list_applied_migrations(db: &Database) -> Result<Vec<AppliedMigration>, StorageError> {
    let conn = db.connection();
    ensure_migrations_table(conn)?;
    let mut stmt = conn.prepare(
        "SELECT version, name, checksum, applied_at FROM schema_migrations ORDER BY version ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(AppliedMigration {
            version: row.get(0)?,
            name: row.get(1)?,
            checksum: row.get(2)?,
            applied_at: row.get(3)?,
        })
    })?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

/// Returns the current SQLite `PRAGMA user_version`.
pub fn current_schema_version(db: &Database) -> Result<i64, StorageError> {
    let version: i64 = db
        .connection()
        .query_row("PRAGMA user_version;", [], |row| row.get(0))?;
    Ok(version)
}

/// Applies all built-in `MIGRATIONS` and verifies historical checksums.
pub fn run_migrations(db: &mut Database) -> Result<usize, StorageError> {
    apply_migrations(db, MIGRATIONS)
}

/// Applies an explicit slice of migrations in order, verifying checksums of any
/// previously applied versions. Each pending migration executes atomically.
pub fn apply_migrations(
    db: &mut Database,
    migrations: &[Migration],
) -> Result<usize, StorageError> {
    let conn = db.connection_mut();
    ensure_migrations_table(conn)?;

    let mut applied_count = 0usize;

    for migration in migrations {
        let checksum = compute_checksum(migration.sql);
        let existing: Option<(String, String)> = conn
            .query_row(
                "SELECT name, checksum FROM schema_migrations WHERE version = ?1",
                [migration.version],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok();

        if let Some((stored_name, stored_checksum)) = existing {
            if stored_checksum != checksum {
                return Err(StorageError::MigrationChecksumMismatch {
                    version: migration.version,
                    name: stored_name,
                    expected: stored_checksum,
                    actual: checksum,
                });
            }
            continue;
        }

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(migration.sql)?;
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![migration.version, migration.name, checksum, now],
        )?;
        tx.pragma_update(None, "user_version", migration.version)?;
        tx.commit()?;
        applied_count += 1;
    }

    Ok(applied_count)
}
