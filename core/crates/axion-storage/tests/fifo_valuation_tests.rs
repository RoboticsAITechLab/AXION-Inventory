//! End-to-end tests for FIFO cost-layer creation on GRN receipt,
//! FIFO consumption on sales fulfilment, WAC calculation, idempotency,
//! and rollback safety when layers cannot cover fulfilment.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, create_customer, create_product,
    create_purchase_order, create_sales_order, create_sales_return,
    create_sales_return_for_fulfilment, create_supplier, create_warehouse, ensure_default_business,
    fulfil_sales_order_line, get_inventory_valuation_layers, get_inventory_valuation_summary,
    get_warehouse_valuation_summary, list_po_items, list_returnable_fulfilments,
    list_sales_returns, list_so_items, list_units, receive_po_goods, run_migrations,
    set_warehouse_stock_allocation,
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

#[test]
fn traced_fifo_sales_returns_support_partial_full_idempotency_and_rollback() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "FIFO Return Store", "USD", "UTC").unwrap();
    let prod_id = setup_product(&mut db, biz.id, "FIFO-RET");

    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-RET"),
        "Return Supplier",
        None,
        None,
        None,
    )
    .unwrap();
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-RET"),
        "BUSINESS",
        "Return Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // GRN 1: 10 units @ $10.00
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
    let grn1_doc = receive_po_goods(
        &mut db,
        biz.id,
        po1_id,
        po1_item_id,
        prod_id,
        100_000,
        0,
        1_000,
        None,
        Some("grn-ret1"),
    )
    .unwrap();

    // GRN 2: 10 units @ $20.00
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
    let grn2_doc = receive_po_goods(
        &mut db,
        biz.id,
        po2_id,
        po2_item_id,
        prod_id,
        100_000,
        0,
        2_000,
        None,
        Some("grn-ret2"),
    )
    .unwrap();

    // Fulfil 12 units (consumes 10 @ $10 + 2 @ $20; leaves 0 @ $10, 8 @ $20 -> $160.00)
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
    fulfil_sales_order_line(
        &mut db,
        biz.id,
        so_id,
        so_item_id,
        prod_id,
        120_000,
        Some("ful-ret1"),
    )
    .unwrap();

    let ful_id_bytes: Vec<u8> = db
        .connection()
        .query_row(
            "SELECT id FROM sales_fulfilments WHERE business_id = ?1 LIMIT 1",
            [biz.id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    let ful_id = EntityId::from_slice(&ful_id_bytes).unwrap();

    // Fulfilment must appear in list_returnable_fulfilments before any return.
    let elig0 = list_returnable_fulfilments(&db, biz.id).unwrap();
    assert_eq!(elig0.len(), 1);
    assert_eq!(elig0[0].customer_name, "Return Buyer");
    assert_eq!(elig0[0].fulfilled_scaled, 120_000);
    assert_eq!(elig0[0].returned_scaled, 0);
    assert_eq!(elig0[0].remaining_returnable_scaled, 120_000);
    assert!(elig0[0].has_fifo_trace);

    // Partial return 1: 5 units (LIFO within fulfilment -> restores 2 @ $20 + 3 @ $10 = $70; total value $230)
    let ret1_doc = create_sales_return_for_fulfilment(
        &mut db,
        biz.id,
        prod_id,
        50_000,
        15_000,
        "CASH",
        true,
        "Defective packaging",
        Some(ful_id),
        Some("ret-idem-1"),
    )
    .unwrap();
    // Duplicate idempotent retry must return same doc number without double-restoring.
    let ret1_retry = create_sales_return_for_fulfilment(
        &mut db,
        biz.id,
        prod_id,
        50_000,
        15_000,
        "CASH",
        true,
        "Defective packaging",
        Some(ful_id),
        Some("ret-idem-1"),
    )
    .unwrap();
    assert_eq!(ret1_doc, ret1_retry);

    // Remaining returnable quantity must update accurately after partial return.
    let elig1 = list_returnable_fulfilments(&db, biz.id).unwrap();
    assert_eq!(elig1.len(), 1);
    assert_eq!(elig1[0].returned_scaled, 50_000);
    assert_eq!(elig1[0].remaining_returnable_scaled, 70_000);

    let val1 = get_inventory_valuation_summary(&db, biz.id).unwrap();
    assert_eq!(val1[0].qty_remaining_scaled, 130_000);
    assert_eq!(val1[0].fifo_value_minor, 23_000);

    // Partial return 2: remaining 7 units (restores 7 @ $10 -> back to full 10 @ $10 + 10 @ $20 = $300)
    create_sales_return_for_fulfilment(
        &mut db,
        biz.id,
        prod_id,
        70_000,
        21_000,
        "CASH",
        true,
        "Customer changed mind",
        Some(ful_id),
        Some("ret-idem-2"),
    )
    .unwrap();

    let val2 = get_inventory_valuation_summary(&db, biz.id).unwrap();
    assert_eq!(val2[0].qty_remaining_scaled, 200_000);
    assert_eq!(val2[0].fifo_value_minor, 30_000);

    // Fully returned fulfilment must no longer appear as eligible.
    let elig2 = list_returnable_fulfilments(&db, biz.id).unwrap();
    assert!(elig2.is_empty());

    // Return history must include fulfilment doc number and customer for traced returns.
    let history = list_sales_returns(&db, biz.id).unwrap();
    assert_eq!(history.len(), 2);
    assert!(history.iter().all(|r| r.fulfilment_doc_no.is_some()));
    assert!(
        history
            .iter()
            .all(|r| r.customer_name.as_deref() == Some("Return Buyer"))
    );

    // Over-return must fail and roll back cleanly.
    let over = create_sales_return_for_fulfilment(
        &mut db,
        biz.id,
        prod_id,
        10_000,
        3_000,
        "CASH",
        true,
        "Too many",
        Some(ful_id),
        Some("ret-idem-over"),
    );
    assert!(over.is_err());

    // Unlinked return (no historical fulfilment linkage) must restock ledger without altering FIFO layers.
    create_sales_return(
        &mut db,
        biz.id,
        prod_id,
        10_000,
        3_000,
        "CASH",
        true,
        "Legacy return",
    )
    .unwrap();
    let val3 = get_inventory_valuation_summary(&db, biz.id).unwrap();
    assert_eq!(val3[0].qty_remaining_scaled, 200_000);
    assert_eq!(val3[0].fifo_value_minor, 30_000);

    // Layer drill-down must expose original GRN references and exact remaining values.
    let layers = get_inventory_valuation_layers(&db, biz.id, Some(prod_id)).unwrap();
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].source_ref, grn1_doc);
    assert_eq!(layers[0].qty_received_scaled, 100_000);
    assert_eq!(layers[0].qty_remaining_scaled, 100_000);
    assert_eq!(layers[0].remaining_value_minor, 10_000);
    assert_eq!(layers[1].source_ref, grn2_doc);
    assert_eq!(layers[1].qty_remaining_scaled, 100_000);
    assert_eq!(layers[1].remaining_value_minor, 20_000);
}

#[test]
fn warehouse_valuation_uses_business_wac_and_never_fabricates_missing_layers() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "WH Val Store", "USD", "UTC").unwrap();
    let valued_prod = setup_product(&mut db, biz.id, "WH-VAL");
    let unvalued_prod = setup_product(&mut db, biz.id, "WH-NOVAL");

    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-W"),
        "WH Supplier",
        None,
        None,
        None,
    )
    .unwrap();
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: valued_prod,
            ordered_scaled: 100_000,
            unit_cost_minor: 2_500,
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
        valued_prod,
        100_000,
        0,
        2_500,
        None,
        Some("grn-w1"),
    )
    .unwrap();

    let wh_a = create_warehouse(&mut db, biz.id, "WH-A", "North Hub", None).unwrap();
    let wh_b = create_warehouse(&mut db, biz.id, "WH-B", "Unvalued Hub", None).unwrap();

    let wh_a_id = EntityId::parse_str(&wh_a.id).unwrap();
    let wh_b_id = EntityId::parse_str(&wh_b.id).unwrap();
    set_warehouse_stock_allocation(&mut db, biz.id, wh_a_id, valued_prod, 40_000, None).unwrap();
    set_warehouse_stock_allocation(&mut db, biz.id, wh_b_id, unvalued_prod, 30_000, None).unwrap();

    let wh_vals = get_warehouse_valuation_summary(&db, biz.id).unwrap();
    let a = wh_vals.iter().find(|w| w.warehouse_code == "WH-A").unwrap();
    assert_eq!(a.total_qty_scaled, 40_000);
    // Legacy receipt happened before WH-A existed (warehouse_id IS NULL), so we never fabricate WH-A FIFO value.
    assert_eq!(a.wac_value_minor, 0);
    assert_eq!(a.unvalued_product_count, 1);
    assert!(a.valuation_basis.contains("Unavailable"));

    let b = wh_vals.iter().find(|w| w.warehouse_code == "WH-B").unwrap();
    assert_eq!(b.total_qty_scaled, 30_000);
    assert_eq!(b.wac_value_minor, 0);
    assert_eq!(b.unvalued_product_count, 1);
    assert!(b.valuation_basis.contains("Unavailable"));
}
