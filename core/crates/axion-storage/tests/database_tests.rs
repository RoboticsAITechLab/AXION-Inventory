//! Integration tests for `axion-storage`: schema, constraints, immutable ledger,
//! transactions, migrations, and backup/restore.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::{EntityId, MovementType, Quantity, UtcTimestamp};
use axion_storage::{
    Database, DatabaseConfig, Migration, StockMovementEntry, StorageError, apply_migrations,
    create_verified_backup, current_schema_version, list_applied_migrations, record_stock_movement,
    restore_verified_backup, run_migrations, sum_ledger_balance, verify_backup_file,
};
use rusqlite::params;
use tempfile::tempdir;

struct TestFixture {
    business_id: EntityId,
    unit_id: EntityId,
    product_id: EntityId,
    now: UtcTimestamp,
}

fn seed_minimal_fixture(db: &mut Database) -> TestFixture {
    let f = TestFixture {
        business_id: EntityId::new_v7(),
        unit_id: EntityId::new_v7(),
        product_id: EntityId::new_v7(),
        now: UtcTimestamp::now(),
    };
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO businesses (id, name, default_currency, timezone, created_at, updated_at)
             VALUES (?1, 'AXION Demo', 'INR', 'Asia/Kolkata', ?2, ?2)",
            params![f.business_id.as_bytes().as_slice(), f.now.epoch_millis()],
        )?;
        tx.execute(
            "INSERT INTO units (id, business_id, code, name, allow_fractional, created_at)
             VALUES (?1, ?2, 'KG', 'Kilogram', 1, ?3)",
            params![
                f.unit_id.as_bytes().as_slice(),
                f.business_id.as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        tx.execute(
            "INSERT INTO products (
                id, business_id, unit_id, sku, name, currency_code,
                cost_price_minor, sale_price_minor, tax_rate_bps,
                reorder_level_scaled, is_active, version, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'SKU-001', 'Sugar 1kg', 'INR', 4000, 5000, 500, 10000, 1, 1, ?4, ?4)",
            params![
                f.product_id.as_bytes().as_slice(),
                f.business_id.as_bytes().as_slice(),
                f.unit_id.as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        Ok(())
    })
    .unwrap();
    f
}

#[test]
fn fresh_migration_creates_all_core_tables_and_reports_version() {
    let mut db = Database::open_in_memory().unwrap();
    let sqlite_ver = db.sqlite_version().unwrap();
    assert!(!sqlite_ver.is_empty());

    let applied = run_migrations(&mut db).unwrap();
    assert_eq!(applied, 18);
    assert_eq!(current_schema_version(&db).unwrap(), 18);

    // Repeated startup is idempotent.
    let second_run = run_migrations(&mut db).unwrap();
    assert_eq!(second_run, 0);

    let list = list_applied_migrations(&db).unwrap();
    assert_eq!(list.len(), 18);
    assert_eq!(list[0].name, "initial_schema");
    assert_eq!(list[1].name, "product_management");
    assert_eq!(list[2].name, "inventory_management");
    assert_eq!(list[3].name, "procurement_sales_billing");
    assert_eq!(list[4].name, "accounting_bi");
    assert_eq!(list[5].name, "security_rbac");
    assert_eq!(list[6].name, "data_protection");
    assert_eq!(list[7].name, "warehouses_and_verification");
    assert_eq!(list[8].name, "international_config");
    assert_eq!(list[9].name, "fifo_traceability");
    assert_eq!(list[10].name, "hardening_returns_warehouse_fifo");
    assert_eq!(list[11].name, "part3_purchase_supplier");
    assert_eq!(list[12].name, "supplier_payments");
    assert_eq!(list[13].name, "customer_crm");
    assert_eq!(list[14].name, "customer_sku_pricing");
    assert_eq!(list[15].name, "hsn_sac_codes");

    for table in [
        "businesses",
        "business_settings",
        "devices",
        "user_roles",
        "users",
        "categories",
        "brands",
        "units",
        "products",
        "customers",
        "suppliers",
        "stock_movements",
        "stock_balances",
        "purchase_records",
        "purchase_items",
        "sales",
        "sale_items",
        "payments",
        "returns",
        "return_items",
        "refunds",
        "audit_logs",
        "sync_outbox",
        "sync_cursors",
        "schema_migrations",
    ] {
        let exists: i64 = db
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(exists, 1, "missing required table: {table}");
    }
}

#[test]
fn foreign_key_unique_and_check_constraints_are_enforced() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let f = seed_minimal_fixture(&mut db);

    // Foreign key violation (unknown business_id)
    let bad_fk = db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO units (id, business_id, code, name, allow_fractional, created_at)
             VALUES (?1, ?2, 'PCS', 'Pieces', 0, ?3)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                EntityId::new_v7().as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        Ok(())
    });
    assert!(bad_fk.is_err());

    // Unique SKU violation
    let dup_sku = db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO products (
                id, business_id, unit_id, sku, name, currency_code,
                cost_price_minor, sale_price_minor, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'SKU-001', 'Duplicate', 'INR', 100, 200, ?4, ?4)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                f.business_id.as_bytes().as_slice(),
                f.unit_id.as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        Ok(())
    });
    assert!(dup_sku.is_err());

    // CHECK constraint violation (negative price)
    let neg_price = db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO products (
                id, business_id, unit_id, sku, name, currency_code,
                cost_price_minor, sale_price_minor, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'SKU-NEG', 'Bad Price', 'INR', -100, 200, ?4, ?4)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                f.business_id.as_bytes().as_slice(),
                f.unit_id.as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        Ok(())
    });
    assert!(neg_price.is_err());
}

#[test]
fn immutable_ledger_tracks_all_movements_and_blocks_mutation() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let f = seed_minimal_fixture(&mut db);

    let sequence = [
        (MovementType::OpeningStock, "10.0000"),
        (MovementType::PurchaseReceipt, "5.5000"),
        (MovementType::Sale, "-3.2500"),
        (MovementType::CustomerReturn, "1.0000"),
        (MovementType::SupplierReturn, "-0.5000"),
        (MovementType::StockAdjustment, "0.2500"),
        (MovementType::DamagedGoods, "-1.0000"),
        (MovementType::ExpiredGoods, "-0.5000"),
    ];

    let mut last_movement_id = EntityId::new_v7();
    let final_balance = db
        .with_write_tx(|tx| {
            let mut bal = Quantity::ZERO;
            for (kind, qty_str) in sequence {
                last_movement_id = EntityId::new_v7();
                bal = record_stock_movement(
                    tx,
                    &StockMovementEntry {
                        id: last_movement_id,
                        business_id: f.business_id,
                        product_id: f.product_id,
                        movement_type: kind,
                        quantity_delta: Quantity::parse_decimal(qty_str)?,
                        unit_cost_minor: Some(4_000),
                        source_document_type: kind.as_str(),
                        source_document_id: None,
                        device_id: None,
                        actor_user_id: None,
                        reason: Some("test"),
                        created_at: f.now,
                    },
                )?;
            }
            let ledger_sum = sum_ledger_balance(tx, f.business_id, f.product_id)?;
            assert_eq!(bal, ledger_sum);
            Ok(bal)
        })
        .unwrap();

    // 10 + 5.5 - 3.25 + 1 - 0.5 + 0.25 - 1 - 0.5 = 11.5000
    assert_eq!(final_balance.to_string(), "11.5000");

    // Immutability triggers block UPDATE and DELETE.
    let update_err = db.connection().execute(
        "UPDATE stock_movements SET quantity_delta_scaled = 999 WHERE id = ?1",
        [last_movement_id.as_bytes().as_slice()],
    );
    assert!(update_err.is_err());

    let delete_err = db.connection().execute(
        "DELETE FROM stock_movements WHERE id = ?1",
        [last_movement_id.as_bytes().as_slice()],
    );
    assert!(delete_err.is_err());
}

#[test]
fn finalized_sales_and_payments_are_immutable() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let f = seed_minimal_fixture(&mut db);

    let sale_id = EntityId::new_v7();
    let payment_id = EntityId::new_v7();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO sales (
                id, business_id, document_number, status, currency_code,
                subtotal_minor, discount_minor, tax_minor, total_minor, finalized_at, created_at
             ) VALUES (?1, ?2, 'INV-0001', 'FINALIZED', 'INR', 10000, 0, 500, 10500, ?3, ?3)",
            params![
                sale_id.as_bytes().as_slice(),
                f.business_id.as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        tx.execute(
            "INSERT INTO payments (
                id, business_id, direction, reference_type, reference_id,
                method, currency_code, amount_minor, created_at
             ) VALUES (?1, ?2, 'IN', 'SALE', ?3, 'CASH', 'INR', 10500, ?4)",
            params![
                payment_id.as_bytes().as_slice(),
                f.business_id.as_bytes().as_slice(),
                sale_id.as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        Ok(())
    })
    .unwrap();

    assert!(
        db.connection()
            .execute(
                "UPDATE sales SET total_minor = 1 WHERE id = ?1",
                [sale_id.as_bytes().as_slice()],
            )
            .is_err()
    );
    assert!(
        db.connection()
            .execute(
                "DELETE FROM sales WHERE id = ?1",
                [sale_id.as_bytes().as_slice()],
            )
            .is_err()
    );
    assert!(
        db.connection()
            .execute(
                "UPDATE payments SET amount_minor = 1 WHERE id = ?1",
                [payment_id.as_bytes().as_slice()],
            )
            .is_err()
    );
    assert!(
        db.connection()
            .execute(
                "DELETE FROM payments WHERE id = ?1",
                [payment_id.as_bytes().as_slice()],
            )
            .is_err()
    );
}

#[test]
fn failed_write_transaction_rolls_back_completely() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let f = seed_minimal_fixture(&mut db);

    let result: Result<(), StorageError> = db.with_write_tx(|tx| {
        let _ = record_stock_movement(
            tx,
            &StockMovementEntry {
                id: EntityId::new_v7(),
                business_id: f.business_id,
                product_id: f.product_id,
                movement_type: MovementType::OpeningStock,
                quantity_delta: Quantity::parse_decimal("5.0000")?,
                unit_cost_minor: Some(100),
                source_document_type: "TEST",
                source_document_id: None,
                device_id: None,
                actor_user_id: None,
                reason: None,
                created_at: f.now,
            },
        )?;
        // Force a constraint error after inserting stock_movement + stock_balance.
        tx.execute(
            "INSERT INTO products (
                id, business_id, unit_id, sku, name, currency_code,
                cost_price_minor, sale_price_minor, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'SKU-001', 'Force Fail', 'INR', 100, 200, ?4, ?4)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                f.business_id.as_bytes().as_slice(),
                f.unit_id.as_bytes().as_slice(),
                f.now.epoch_millis()
            ],
        )?;
        Ok(())
    });
    assert!(result.is_err());

    let movement_count: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM stock_movements", [], |r| r.get(0))
        .unwrap();
    let balance_count: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM stock_balances", [], |r| r.get(0))
        .unwrap();
    assert_eq!(movement_count, 0);
    assert_eq!(balance_count, 0);
}

#[test]
fn migration_detects_checksum_mismatch_and_rolls_back_failed_upgrade() {
    let mut db = Database::open_in_memory().unwrap();
    let m1 = [Migration {
        version: 1,
        name: "m1",
        sql: "CREATE TABLE t1 (id INTEGER PRIMARY KEY) STRICT;",
    }];
    assert_eq!(apply_migrations(&mut db, &m1).unwrap(), 1);

    // Tampered SQL for already-applied version 1 must fail.
    let m1_tampered = [Migration {
        version: 1,
        name: "m1",
        sql: "CREATE TABLE t1 (id INTEGER PRIMARY KEY, extra TEXT) STRICT;",
    }];
    assert!(matches!(
        apply_migrations(&mut db, &m1_tampered),
        Err(StorageError::MigrationChecksumMismatch { version: 1, .. })
    ));

    // Failed v2 must roll back cleanly leaving user_version = 1.
    let m1_and_bad_v2 = [
        m1[0],
        Migration {
            version: 2,
            name: "bad_v2",
            sql: "CREATE TABLE t2 (id INTEGER PRIMARY KEY) STRICT; INVALID SQL HERE;",
        },
    ];
    assert!(apply_migrations(&mut db, &m1_and_bad_v2).is_err());
    assert_eq!(current_schema_version(&db).unwrap(), 1);
    let t2_exists: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 't2'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(t2_exists, 0);
}

#[test]
fn backup_verify_restore_and_corrupt_rejection() {
    let dir = tempdir().unwrap();
    let live_path = dir.path().join("axion_live.db");
    let backup_path = dir.path().join("axion_backup.db");
    let restored_path = dir.path().join("axion_restored.db");
    let corrupt_path = dir.path().join("corrupt.db");

    let mut db = Database::open(&live_path, DatabaseConfig::default()).unwrap();
    run_migrations(&mut db).unwrap();
    let f = seed_minimal_fixture(&mut db);

    db.with_write_tx(|tx| {
        let _ = record_stock_movement(
            tx,
            &StockMovementEntry {
                id: EntityId::new_v7(),
                business_id: f.business_id,
                product_id: f.product_id,
                movement_type: MovementType::OpeningStock,
                quantity_delta: Quantity::parse_decimal("42.0000")?,
                unit_cost_minor: Some(4_000),
                source_document_type: "OPENING_STOCK",
                source_document_id: None,
                device_id: None,
                actor_user_id: None,
                reason: None,
                created_at: f.now,
            },
        )?;
        Ok(())
    })
    .unwrap();

    // Backup succeeds and verifies integrity + SHA-256.
    let report = create_verified_backup(&db, &backup_path, false).unwrap();
    assert!(report.size_bytes > 0);
    assert_eq!(report.sha256.len(), 64);

    // Overwrite protection rejects duplicate backup when overwrite = false.
    assert!(matches!(
        create_verified_backup(&db, &backup_path, false),
        Err(StorageError::BackupAlreadyExists(_))
    ));

    // Restore works and preserves data.
    restore_verified_backup(&backup_path, &restored_path).unwrap();
    let restored = Database::open(&restored_path, DatabaseConfig::default()).unwrap();
    let on_hand: i64 = restored
        .connection()
        .query_row("SELECT on_hand_scaled FROM stock_balances", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(on_hand, 420_000);

    // Corrupted backup is rejected.
    std::fs::write(&corrupt_path, b"not a valid sqlite database").unwrap();
    assert!(verify_backup_file(&corrupt_path).is_err());
}
