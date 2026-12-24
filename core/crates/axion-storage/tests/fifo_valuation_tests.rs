//! End-to-end tests for FIFO cost-layer creation on GRN receipt,
//! FIFO consumption on sales fulfilment, WAC calculation, idempotency,
//! and rollback safety when layers cannot cover fulfilment.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, create_customer, create_product,
    create_purchase_order, create_sales_order, create_supplier, ensure_default_business,
    fulfil_sales_order_line, get_inventory_valuation_summary, list_po_items, list_so_items,
    list_units, receive_po_goods, run_migrations,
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
fn grn_creates_fifo_layers_and_sales_fulfilment_consumes_in_fifo_order() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "FIFO Store", "USD", "UTC").unwrap();
    let prod_id = setup_product(&mut db, biz.id, "FIFO-01");

    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-F"),
        "FIFO Supplier",
        None,
        None,
        None,
    )
    .unwrap();
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-F"),
        "BUSINESS",
        "FIFO Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // GRN 1: 10 units @ $10.00 (1000 cents)
    let (po1_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 100_000,
            unit_cost_minor: 1_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po1_item_id = list_po_items(&db, biz.id, po1_id).unwrap()[0].id;
    receive_po_goods(
        &mut db,
        biz.id,
        po1_id,
        po1_item_id,
        prod_id,
        100_000,
        0,
        1_000,
        None,
        Some("grn-f1"),
    )
    .unwrap();

    // GRN 2: 10 units @ $20.00 (2000 cents)
    let (po2_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 100_000,
            unit_cost_minor: 2_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po2_item_id = list_po_items(&db, biz.id, po2_id).unwrap()[0].id;
    receive_po_goods(
        &mut db,
        biz.id,
        po2_id,
        po2_item_id,
        prod_id,
        100_000,
        0,
        2_000,
        None,
        Some("grn-f2"),
    )
    .unwrap();

    // Before sale: 20 units -> FIFO value = 10*1000 + 10*2000 = 30000 ($300.00), WAC = 1500 ($15.00)
    let val_before = get_inventory_valuation_summary(&db, biz.id).unwrap();
    assert_eq!(val_before.len(), 1);
    assert_eq!(val_before[0].qty_remaining_scaled, 200_000);
    assert_eq!(val_before[0].fifo_value_minor, 30_000);
    assert_eq!(val_before[0].wac_unit_cost_minor, 1_500);

    // Fulfil 12 units (consumes all 10 @ $10.00 + 2 @ $20.00 -> leaves 8 @ $20.00)
    let (so_id, _, _) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 120_000,
            unit_cost_minor: 3_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let so_item_id = list_so_items(&db, biz.id, so_id).unwrap()[0].id;
    let ful_doc = fulfil_sales_order_line(
        &mut db,
        biz.id,
        so_id,
        so_item_id,
        prod_id,
        120_000,
        Some("ful-f1"),
    )
    .unwrap();

    // Idempotent retry must return same document number without consuming layers twice.
    let ful_doc_retry = fulfil_sales_order_line(
        &mut db,
        biz.id,
        so_id,
        so_item_id,
        prod_id,
        120_000,
        Some("ful-f1"),
    )
    .unwrap();
    assert_eq!(ful_doc, ful_doc_retry);

    // After sale: 8 units remaining @ $20.00 -> FIFO value = 16000 ($160.00), WAC = 2000 ($20.00)
    let val_after = get_inventory_valuation_summary(&db, biz.id).unwrap();
    assert_eq!(val_after[0].qty_remaining_scaled, 80_000);
    assert_eq!(val_after[0].fifo_value_minor, 16_000);
    assert_eq!(val_after[0].wac_unit_cost_minor, 2_000);
}

#[test]
fn sales_fulfilment_rolls_back_when_fifo_layers_are_insufficient() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "FIFO Rollback Store", "USD", "UTC").unwrap();
    let prod_id = setup_product(&mut db, biz.id, "FIFO-RB");

    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-R"),
        "Rollback Supplier",
        None,
        None,
        None,
    )
    .unwrap();
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-R"),
        "BUSINESS",
        "Rollback Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // Receive only 5 units @ $10.00
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 50_000,
            unit_cost_minor: 1_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po_item_id = list_po_items(&db, biz.id, po_id).unwrap()[0].id;
    receive_po_goods(
        &mut db,
        biz.id,
        po_id,
        po_item_id,
        prod_id,
        50_000,
        0,
        1_000,
        None,
        Some("grn-rb1"),
    )
    .unwrap();

    // Attempt to fulfil 8 units (> 5 units available in FIFO layers)
    let (so_id, _, _) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 80_000,
            unit_cost_minor: 3_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let so_item_id = list_so_items(&db, biz.id, so_id).unwrap()[0].id;
    let res = fulfil_sales_order_line(
        &mut db,
        biz.id,
        so_id,
        so_item_id,
        prod_id,
        80_000,
        Some("ful-rb1"),
    );
    assert!(
        res.is_err(),
        "Fulfilment must fail when FIFO layers are insufficient"
    );

    // Verify rollback preserved both FIFO layers and stock balance untouched.
    let val = get_inventory_valuation_summary(&db, biz.id).unwrap();
    assert_eq!(val[0].qty_remaining_scaled, 50_000);
    assert_eq!(val[0].fifo_value_minor, 5_000);

    let on_hand: i64 = db
        .connection()
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE business_id = ?1 AND product_id = ?2",
            rusqlite::params![biz.id.as_bytes().as_slice(), prod_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(on_hand, 50_000);
}
