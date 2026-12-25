//! Part 3 integration tests: supplier activation/deactivation, validated PO lifecycle
//! state machine, GRN price history, and real SQLite-backed purchase/supplier reports.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, create_product, create_purchase_order,
    create_supplier, ensure_default_business, ensure_default_warehouse,
    get_goods_receipt_history_report, get_purchase_order_summary_report,
    get_purchase_price_history_report, get_supplier_directory_report, list_po_items, list_units,
    list_warehouses, receive_po_goods_to_warehouse, run_migrations, set_supplier_active,
    transition_purchase_order_status,
};

fn setup_product(db: &mut Database, biz_id: EntityId, sku: &str) -> EntityId {
    let unit_id = list_units(db, biz_id).unwrap()[0].id;
    create_product(
        db,
        &CreateProductInput {
            business_id: biz_id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku,
            barcode: None,
            name: sku,
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 1_000,
            sale_price_minor: 3_000,
            tax_rate_bps: 0,
            reorder_level_scaled: 20_000,
        },
    )
    .unwrap()
    .id
}

#[test]
fn part3_supplier_lifecycle_po_transitions_and_reports_work_end_to_end() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Part 3 Store", "USD", "UTC").unwrap();
    ensure_default_warehouse(&mut db, biz.id).unwrap();
    let wh_id = EntityId::parse_str(&list_warehouses(&db, biz.id).unwrap()[0].id).unwrap();

    let prod = setup_product(&mut db, biz.id, "P3-ITEM");
    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-P3"),
        "Acme Wholesale",
        Some("Alice"),
        Some("555-0100"),
        Some("alice@acme.example"),
    )
    .unwrap();

    // 1. PO #1 can be cancelled when zero goods have been received.
    let (po1_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 50_000,
            unit_cost_minor: 1_500,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    assert_eq!(
        transition_purchase_order_status(&mut db, biz.id, po1_id, "CANCELLED").unwrap(),
        "CANCELLED"
    );

    // 2. PO #2 receives partial goods -> cannot be cancelled, can be closed.
    let (po2_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 100_000,
            unit_cost_minor: 2_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po2_item = list_po_items(&db, biz.id, po2_id).unwrap()[0].id;
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po2_id,
        po2_item,
        prod,
        40_000,
        10_000,
        2_000,
        Some("DEL-001"),
        Some("grn-p3-1"),
        Some(wh_id),
    )
    .unwrap();

    // Outstanding PO report shows PO #2 with 6 units remaining.
    let outstanding = get_purchase_order_summary_report(&db, biz.id, true).unwrap();
    assert_eq!(outstanding.len(), 1);
    assert_eq!(outstanding[0].ordered_scaled, 100_000);
    assert_eq!(outstanding[0].received_scaled, 40_000);
    assert_eq!(outstanding[0].outstanding_scaled, 60_000);

    // Partially received PO cannot be cancelled, but can be completed/closed to stop further receipts.
    assert!(transition_purchase_order_status(&mut db, biz.id, po2_id, "CANCELLED").is_err());
    assert_eq!(
        transition_purchase_order_status(&mut db, biz.id, po2_id, "COMPLETED").unwrap(),
        "COMPLETED"
    );
    // Completed PO cannot re-open to APPROVED.
    assert!(transition_purchase_order_status(&mut db, biz.id, po2_id, "APPROVED").is_err());

    // 3. Deactivate supplier preserves historical records.
    set_supplier_active(&mut db, biz.id, sup.id, false).unwrap();

    let dir = get_supplier_directory_report(&db, biz.id).unwrap();
    assert_eq!(dir.len(), 1);
    assert!(!dir[0].is_active);
    assert_eq!(dir[0].po_count, 2);

    let grn_report = get_goods_receipt_history_report(&db, biz.id).unwrap();
    assert_eq!(grn_report.len(), 1);
    assert_eq!(grn_report[0].accepted_scaled, 40_000);
    assert_eq!(grn_report[0].rejected_scaled, 10_000);

    let price_hist = get_purchase_price_history_report(&db, biz.id).unwrap();
    assert_eq!(price_hist.len(), 1);
    assert_eq!(price_hist[0].unit_cost_minor, 2_000);
    assert_eq!(price_hist[0].total_cost_minor, 8_000); // 4 units * $20.00
    assert_eq!(price_hist[0].supplier_name, "Acme Wholesale");
}
