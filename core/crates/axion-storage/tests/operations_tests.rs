//! Integration tests for multi-warehouse management, inter-warehouse transfers,
//! and physical stock verification posted to the immutable stock ledger.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, InventoryMovementInput, create_product,
    create_stock_verification, create_warehouse, ensure_default_business, ensure_default_warehouse,
    get_inventory_overview, list_units, list_warehouse_stock, list_warehouses,
    post_stock_verification, record_opening_stock, record_verification_count, run_migrations,
    set_warehouse_active, set_warehouse_stock_allocation, transfer_warehouse_stock,
};

#[test]
fn warehouse_transfer_and_stock_verification_end_to_end() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "AXION Ops Test", "INR", "Asia/Kolkata").unwrap();
    ensure_default_warehouse(&mut db, biz.id).unwrap();

    let units = list_units(&db, biz.id).unwrap();
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id: units[0].id,
            sku: "WH-001",
            barcode: None,
            name: "Widget A",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 1_000,
            sale_price_minor: 1_500,
            tax_rate_bps: 0,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap();

    let main_wh = EntityId::parse_str(&list_warehouses(&db, biz.id).unwrap()[0].id).unwrap();
    let branch_wh_rec = create_warehouse(&mut db, biz.id, "BR-1", "Branch Store", None).unwrap();
    let branch_wh = EntityId::parse_str(&branch_wh_rec.id).unwrap();

    // Seed opening stock (10 units = 100_000 scaled) + allocate to MAIN warehouse
    record_opening_stock(
        &mut db,
        &InventoryMovementInput {
            business_id: biz.id,
            product_id: prod.id,
            quantity_scaled: 100_000,
            reason: Some("init"),
            idempotency_key: Some("op-init-1"),
        },
    )
    .unwrap();
    set_warehouse_stock_allocation(&mut db, biz.id, main_wh, prod.id, 100_000, Some("A-01"))
        .unwrap();

    // Transfer 4 units (40_000 scaled) MAIN -> BR-1
    let trf = transfer_warehouse_stock(
        &mut db,
        biz.id,
        main_wh,
        branch_wh,
        prod.id,
        40_000,
        Some("Restock branch"),
        Some("trf-wh-1"),
    )
    .unwrap();
    assert_eq!(trf.status, "COMPLETED");

    let stock_rows = list_warehouse_stock(&db, biz.id, None).unwrap();
    assert_eq!(stock_rows.len(), 2);
    let main_qty = stock_rows
        .iter()
        .find(|r| r.warehouse_code == "MAIN")
        .unwrap()
        .quantity_scaled;
    let br_qty = stock_rows
        .iter()
        .find(|r| r.warehouse_code == "BR-1")
        .unwrap()
        .quantity_scaled;
    assert_eq!(main_qty, 60_000);
    assert_eq!(br_qty, 40_000);

    // Physical stock verification: counted 9 units instead of expected 10 (-1 variance)
    let sv =
        create_stock_verification(&mut db, biz.id, Some(main_wh), Some("Monthly count")).unwrap();
    let sv_id = EntityId::parse_str(&sv.id).unwrap();
    let item = record_verification_count(&mut db, biz.id, sv_id, prod.id, 90_000, None).unwrap();
    assert_eq!(item.variance_scaled, -10_000);

    let adjusted_count = post_stock_verification(&mut db, biz.id, sv_id).unwrap();
    assert_eq!(adjusted_count, 1);

    // Duplicate finalization MUST be rejected
    assert!(post_stock_verification(&mut db, biz.id, sv_id).is_err());

    // Default warehouse cannot be deactivated; branch warehouse can
    assert!(set_warehouse_active(&mut db, biz.id, main_wh, false).is_err());
    set_warehouse_active(&mut db, biz.id, branch_wh, false).unwrap();

    // Overview reflects real valuation, total stock quantity, warehouse count & pending counts
    let ov = get_inventory_overview(&db, biz.id).unwrap();
    assert_eq!(ov.total_stock_quantity_scaled, 90_000);
    assert_eq!(ov.estimated_cost_value_minor, 9_000); // 9 * 1000 minor units
    assert_eq!(ov.warehouse_count, 1); // only MAIN active now
    assert_eq!(ov.pending_verifications, 0);

    // Global balance in stock_balances must now be 90_000 (9.0000)
    let on_hand: i64 = db
        .connection()
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE product_id = ?1",
            [prod.id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(on_hand, 90_000);
}
