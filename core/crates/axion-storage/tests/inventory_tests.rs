//! Integration tests for Phase 4 Inventory Management:
//! movements, idempotency, duplicate opening stock protection, overview,
//! history filtering, reconciliation, immutability, and business isolation.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::{EntityId, UtcTimestamp};
use axion_storage::{
    CreateProductInput, Database, InventoryMovementInput, InventoryQuery, InventorySortField,
    MovementHistoryQuery, StockStatusFilter, StorageError, create_product, ensure_default_business,
    get_inventory_overview, get_product_stock_detail, list_inventory, list_stock_movements,
    list_units, reconcile_inventory, record_damaged_goods, record_expired_goods,
    record_opening_stock, record_stock_adjustment, record_stock_in, record_stock_out,
    run_migrations,
};
use rusqlite::params;

fn setup() -> (Database, EntityId, EntityId) {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Inv Store", "INR", "Asia/Kolkata").unwrap();
    let unit_id = list_units(&db, biz.id).unwrap()[0].id;
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "INV-001",
            barcode: Some("001234"),
            name: "Rice Bag",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 5_000,
            sale_price_minor: 6_500,
            tax_rate_bps: 500,
            reorder_level_scaled: 100_000, // 10.0000
        },
    )
    .unwrap();
    (db, biz.id, prod.id)
}

#[test]
fn full_movement_lifecycle_and_reconciliation() {
    let (mut db, bid, pid) = setup();

    // Opening stock: +15.0000
    let m1 = record_opening_stock(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: pid,
            quantity_scaled: 150_000,
            reason: Some("Initial count"),
            idempotency_key: Some("open-1"),
        },
    )
    .unwrap();
    assert_eq!(m1.previous_quantity_scaled, Some(0));
    assert_eq!(m1.resulting_quantity_scaled, Some(150_000));

    // Duplicate opening stock rejected.
    assert!(matches!(
        record_opening_stock(
            &mut db,
            &InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled: 50_000,
                reason: None,
                idempotency_key: Some("open-2"),
            }
        ),
        Err(StorageError::Conflict(_))
    ));

    // Stock-in: +5.0000 -> 20.0000
    let m2 = record_stock_in(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: pid,
            quantity_scaled: 50_000,
            reason: Some("Manual restock"),
            idempotency_key: Some("in-1"),
        },
    )
    .unwrap();
    assert_eq!(m2.resulting_quantity_scaled, Some(200_000));

    // Idempotent replay of Stock-in returns existing movement without changing balance.
    let replay = record_stock_in(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: pid,
            quantity_scaled: 50_000,
            reason: Some("Manual restock"),
            idempotency_key: Some("in-1"),
        },
    )
    .unwrap();
    assert!(replay.was_idempotent_replay);
    assert_eq!(replay.id, m2.id);

    // Stock-out: -8.0000 -> 12.0000
    record_stock_out(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: pid,
            quantity_scaled: 80_000,
            reason: Some("Counter issue"),
            idempotency_key: None,
        },
    )
    .unwrap();

    // Adjustment: -2.0000 -> 10.0000 (now LOW_STOCK since reorder = 10.0000)
    record_stock_adjustment(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: pid,
            quantity_scaled: -20_000,
            reason: Some("Shrinkage"),
            idempotency_key: None,
        },
    )
    .unwrap();

    // Damaged: -1.5000 -> 8.5000
    record_damaged_goods(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: pid,
            quantity_scaled: 15_000,
            reason: Some("Torn bag"),
            idempotency_key: None,
        },
    )
    .unwrap();

    // Expired: -0.5000 -> 8.0000
    record_expired_goods(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: pid,
            quantity_scaled: 5_000,
            reason: Some("Past best-before"),
            idempotency_key: None,
        },
    )
    .unwrap();

    let ov = get_inventory_overview(&db, bid).unwrap();
    assert_eq!(ov.total_active_products, 1);
    assert_eq!(ov.low_stock_products, 1);
    assert_eq!(ov.out_of_stock_products, 0);
    assert_eq!(ov.total_movements, 6);

    let detail = get_product_stock_detail(&db, bid, pid).unwrap().unwrap();
    assert_eq!(detail.item.on_hand_scaled, 80_000);
    assert_eq!(detail.item.stock_status, "LOW_STOCK");
    assert_eq!(detail.recent_movements.len(), 6);

    // Reconciliation must confirm zero discrepancies.
    let report = reconcile_inventory(&db, bid).unwrap();
    assert_eq!(report.products_checked, 1);
    assert!(report.discrepancies.is_empty());

    // Search/filter inventory & history.
    let page = list_inventory(
        &db,
        &InventoryQuery {
            business_id: bid,
            search: Some("001234"),
            category_id: None,
            status: StockStatusFilter::LowStock,
            sort_by: InventorySortField::Name,
            ascending: true,
            page: 1,
            page_size: 25,
        },
    )
    .unwrap();
    assert_eq!(page.total_count, 1);

    let hist = list_stock_movements(
        &db,
        &MovementHistoryQuery {
            business_id: bid,
            product_id: Some(pid),
            movement_type: Some("DAMAGED_GOODS"),
            search: None,
            from_timestamp_ms: None,
            to_timestamp_ms: None,
            page: 1,
            page_size: 10,
        },
    )
    .unwrap();
    assert_eq!(hist.total_count, 1);
}

#[test]
fn business_isolation_and_mandatory_reason_validation() {
    let (mut db, bid, pid) = setup();

    // Missing reason rejected for Stock-In.
    assert!(
        record_stock_in(
            &mut db,
            &InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled: 10_000,
                reason: Some("   "),
                idempotency_key: None,
            }
        )
        .is_err()
    );

    // Another business cannot record movements against bid's product.
    let other_bid = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO businesses (id, name, default_currency, timezone, created_at, updated_at)
             VALUES (?1, 'Other', 'INR', 'UTC', ?2, ?2)",
            params![other_bid.as_bytes().as_slice(), now],
        )?;
        Ok(())
    })
    .unwrap();

    assert!(matches!(
        record_stock_in(
            &mut db,
            &InventoryMovementInput {
                business_id: other_bid,
                product_id: pid,
                quantity_scaled: 10_000,
                reason: Some("Cross-tenant attempt"),
                idempotency_key: None,
            }
        ),
        Err(StorageError::NotFound(_))
    ));
}
