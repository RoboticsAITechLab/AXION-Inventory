//! End-to-end hardening tests for:
//! - Multi-line sales returns with mixed restocked & non-restocked lines
//! - Non-restocked returns permanently reducing remaining returnable quantities
//! - Document-level idempotency & atomic rollback on invalid line
//! - Return detail query (`get_sales_return_detail`)
//! - True warehouse-level FIFO ownership, cost-preserving transfers, fulfilment consumption,
//!   and inactive-warehouse guards.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, ReturnLineInput, create_customer,
    create_multiline_sales_return, create_product, create_purchase_order, create_sales_order,
    create_supplier, create_warehouse, ensure_default_business, ensure_default_warehouse,
    fulfil_sales_order_line_from_warehouse, get_fifo_layer_consumptions, get_fifo_layer_returns,
    get_fifo_layer_transfers, get_inventory_valuation_layers, get_sales_return_detail,
    get_warehouse_valuation_summary, list_po_items, list_returnable_fulfilments,
    list_sales_returns, list_so_items, list_units, list_warehouses, receive_po_goods_to_warehouse,
    run_migrations, set_warehouse_active, transfer_warehouse_stock,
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
fn multiline_mixed_restock_and_non_restock_return_tracks_both_and_rolls_back_atomically() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Hardening Return Store", "USD", "UTC").unwrap();
    ensure_default_warehouse(&mut db, biz.id).unwrap();
    let wh_main = list_warehouses(&db, biz.id)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let wh_id = EntityId::parse_str(&wh_main.id).unwrap();

    let prod_a = setup_product(&mut db, biz.id, "ML-A");
    let prod_b = setup_product(&mut db, biz.id, "ML-B");
    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-ML"),
        "ML Supplier",
        None,
        None,
        None,
    )
    .unwrap();
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-ML"),
        "BUSINESS",
        "ML Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // Receive 10 of A @ $10 and 10 of B @ $20 into MAIN warehouse.
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[
            PoLineInput {
                product_id: prod_a,
                ordered_scaled: 100_000,
                unit_cost_minor: 1_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
            PoLineInput {
                product_id: prod_b,
                ordered_scaled: 100_000,
                unit_cost_minor: 2_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
        ],
    )
    .unwrap();
    let po_items = list_po_items(&db, biz.id, po_id).unwrap();
    for item in &po_items {
        receive_po_goods_to_warehouse(
            &mut db,
            biz.id,
            po_id,
            item.id,
            item.product_id,
            100_000,
            0,
            item.unit_cost_minor,
            None,
            None,
            Some(wh_id),
        )
        .unwrap();
    }

    // Create SO with both products and fulfil product A, then link product B to the same fulfilment
    // row so we test a true multi-line single-shipment return document.
    let (so_id, _, _) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[
            PoLineInput {
                product_id: prod_a,
                ordered_scaled: 50_000,
                unit_cost_minor: 3_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
            PoLineInput {
                product_id: prod_b,
                ordered_scaled: 40_000,
                unit_cost_minor: 4_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
        ],
    )
    .unwrap();
    let so_items = list_so_items(&db, biz.id, so_id).unwrap();
    let so_item_a = so_items.iter().find(|i| i.product_id == prod_a).unwrap();
    let so_item_b = so_items.iter().find(|i| i.product_id == prod_b).unwrap();

    fulfil_sales_order_line_from_warehouse(
        &mut db,
        biz.id,
        so_id,
        so_item_a.id,
        prod_a,
        50_000,
        Some("ful-ml-a"),
        Some(wh_id),
    )
    .unwrap();

    let ful_id_b: Vec<u8> = db
        .connection()
        .query_row(
            "SELECT id FROM sales_fulfilments WHERE business_id = ?1 LIMIT 1",
            [biz.id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    let ful_id = EntityId::from_slice(&ful_id_b).unwrap();

    // Add line B to the same fulfilment shipment (simulating multi-line dispatch).
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO sales_fulfilment_items (id, fulfilment_id, so_item_id, product_id, quantity_scaled)
             VALUES (?1, ?2, ?3, ?4, 40000)",
            rusqlite::params![
                EntityId::new_v7().as_bytes().as_slice(),
                ful_id.as_bytes().as_slice(),
                so_item_b.id.as_bytes().as_slice(),
                prod_b.as_bytes().as_slice()
            ],
        )?;
        Ok(())
    })
    .unwrap();

    // 1. Atomic rollback: if line B exceeds remaining returnable qty, the ENTIRE return rolls back.
    let bad = create_multiline_sales_return(
        &mut db,
        biz.id,
        ful_id,
        &[
            ReturnLineInput {
                product_id: prod_a,
                quantity_scaled: 20_000,
                refund_minor: 6_000,
                restock: true,
            },
            ReturnLineInput {
                product_id: prod_b,
                quantity_scaled: 90_000, // invalid (> 40_000)
                refund_minor: 16_000,
                restock: false,
            },
        ],
        "CASH",
        "Bad batch",
        Some("ml-bad"),
    );
    assert!(bad.is_err());
    assert!(list_sales_returns(&db, biz.id).unwrap().is_empty());

    // 2. Mixed return: A (2 units, restocked) + B (4 units, NON-restocked) in ONE return document.
    let ret_doc = create_multiline_sales_return(
        &mut db,
        biz.id,
        ful_id,
        &[
            ReturnLineInput {
                product_id: prod_a,
                quantity_scaled: 20_000,
                refund_minor: 6_000,
                restock: true,
            },
            ReturnLineInput {
                product_id: prod_b,
                quantity_scaled: 40_000,
                refund_minor: 16_000,
                restock: false,
            },
        ],
        "CASH",
        "Mixed disposition",
        Some("ml-idem-1"),
    )
    .unwrap();

    // Idempotent retry returns the exact same doc number without double-processing.
    let ret_doc_retry = create_multiline_sales_return(
        &mut db,
        biz.id,
        ful_id,
        &[
            ReturnLineInput {
                product_id: prod_a,
                quantity_scaled: 20_000,
                refund_minor: 6_000,
                restock: true,
            },
            ReturnLineInput {
                product_id: prod_b,
                quantity_scaled: 40_000,
                refund_minor: 16_000,
                restock: false,
            },
        ],
        "CASH",
        "Mixed disposition",
        Some("ml-idem-1"),
    )
    .unwrap();
    assert_eq!(ret_doc, ret_doc_retry);

    // Non-restocked line B must now be FULLY exhausted (not returnable again!), while A has 3 units left.
    let elig = list_returnable_fulfilments(&db, biz.id).unwrap();
    assert_eq!(elig.len(), 1);
    assert_eq!(elig[0].product_id, prod_a);
    assert_eq!(elig[0].returned_scaled, 20_000);
    assert_eq!(elig[0].remaining_returnable_scaled, 30_000);

    // Attempting to return B again (even non-restocked) must fail.
    let retry_b = create_multiline_sales_return(
        &mut db,
        biz.id,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_b,
            quantity_scaled: 10_000,
            refund_minor: 4_000,
            restock: false,
        }],
        "CASH",
        "Double return attempt",
        Some("ml-idem-b2"),
    );
    assert!(retry_b.is_err());

    // Return list must show ONE row for the multi-line return, with `2 items` and `restocked = false`.
    let summaries = list_sales_returns(&db, biz.id).unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].product_name, "2 items");
    assert_eq!(summaries[0].refund_minor, 22_000);
    assert!(!summaries[0].restocked);

    // Return detail must expose both lines with accurate restock & FIFO restoration values.
    let detail = get_sales_return_detail(&db, biz.id, summaries[0].id).unwrap();
    assert_eq!(detail.lines.len(), 2);
    let line_a = detail
        .lines
        .iter()
        .find(|l| l.product_id == prod_a)
        .unwrap();
    let line_b = detail
        .lines
        .iter()
        .find(|l| l.product_id == prod_b)
        .unwrap();
    assert!(line_a.restocked);
    assert_eq!(line_a.fifo_restored_scaled, 20_000);
    assert!(!line_b.restocked);
    assert_eq!(line_b.fifo_restored_scaled, 0);

    // FIFO returns audit report must include BOTH restocked and non-restocked lines without duplicates.
    let ret_audit = get_fifo_layer_returns(&db, biz.id).unwrap();
    assert_eq!(ret_audit.len(), 2);
    let ra = ret_audit.iter().find(|r| r.sku == "ML-A").unwrap();
    let rb = ret_audit.iter().find(|r| r.sku == "ML-B").unwrap();
    assert!(ra.restocked);
    assert_eq!(ra.restored_qty_scaled, 20_000);
    assert_eq!(ra.restored_cost_minor, 2_000);
    assert_ne!(ra.layer_id, "None");
    assert!(!rb.restocked);
    assert_eq!(rb.restored_qty_scaled, 0);
    assert_eq!(rb.restored_cost_minor, 0);
    assert_eq!(rb.layer_id, "None");
}

#[test]
fn warehouse_fifo_transfers_preserve_cost_and_inactive_warehouse_is_blocked() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "WH FIFO Store", "USD", "UTC").unwrap();
    let wh_a = create_warehouse(&mut db, biz.id, "WH-A", "Alpha Hub", None).unwrap();
    let wh_b = create_warehouse(&mut db, biz.id, "WH-B", "Beta Hub", None).unwrap();
    let wh_a_id = EntityId::parse_str(&wh_a.id).unwrap();
    let wh_b_id = EntityId::parse_str(&wh_b.id).unwrap();

    let prod = setup_product(&mut db, biz.id, "WH-FIFO-1");
    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-WF"),
        "WF Supplier",
        None,
        None,
        None,
    )
    .unwrap();
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-WF"),
        "BUSINESS",
        "WF Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // Receive 10 @ $10 and 10 @ $20 into WH-A -> total $300.00
    let (po1_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 100_000,
            unit_cost_minor: 1_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po1_item = list_po_items(&db, biz.id, po1_id).unwrap()[0].id;
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po1_id,
        po1_item,
        prod,
        100_000,
        0,
        1_000,
        None,
        Some("grn-wf1"),
        Some(wh_a_id),
    )
    .unwrap();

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
        100_000,
        0,
        2_000,
        None,
        Some("grn-wf2"),
        Some(wh_a_id),
    )
    .unwrap();

    // Transfer 12 units WH-A -> WH-B (moves 10 @ $10 + 2 @ $20 = $140.00; leaves 8 @ $20 = $160.00 in WH-A).
    transfer_warehouse_stock(
        &mut db,
        biz.id,
        wh_a_id,
        wh_b_id,
        prod,
        120_000,
        Some("Rebalance stock"),
        Some("trf-wf-1"),
    )
    .unwrap();

    let wh_vals = get_warehouse_valuation_summary(&db, biz.id).unwrap();
    let va = wh_vals.iter().find(|w| w.warehouse_code == "WH-A").unwrap();
    let vb = wh_vals.iter().find(|w| w.warehouse_code == "WH-B").unwrap();
    assert_eq!(va.total_qty_scaled, 80_000);
    assert_eq!(va.wac_value_minor, 16_000);
    assert_eq!(va.valuation_basis, "Warehouse FIFO (layer-owned)");
    assert_eq!(vb.total_qty_scaled, 120_000);
    assert_eq!(vb.wac_value_minor, 14_000);
    assert_eq!(vb.valuation_basis, "Warehouse FIFO (layer-owned)");

    // Layer drill-down shows exact TRANSFER_IN lineage and warehouse scope.
    let layers = get_inventory_valuation_layers(&db, biz.id, Some(prod)).unwrap();
    assert!(
        layers
            .iter()
            .any(|l| l.source_type == "TRANSFER_IN" && l.warehouse_scope.contains("WH-B"))
    );

    // Fulfil 5 units from WH-B -> consumes 5 @ $10 ($50.00), leaving WH-B at 7 units = $90.00.
    let (so_id, _, _) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 50_000,
            unit_cost_minor: 3_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let so_item = list_so_items(&db, biz.id, so_id).unwrap()[0].id;
    fulfil_sales_order_line_from_warehouse(
        &mut db,
        biz.id,
        so_id,
        so_item,
        prod,
        50_000,
        Some("ful-wf-b1"),
        Some(wh_b_id),
    )
    .unwrap();

    let wh_vals_after = get_warehouse_valuation_summary(&db, biz.id).unwrap();
    let vb_after = wh_vals_after
        .iter()
        .find(|w| w.warehouse_code == "WH-B")
        .unwrap();
    assert_eq!(vb_after.total_qty_scaled, 70_000);
    assert_eq!(vb_after.wac_value_minor, 9_000);

    // FIFO transfers audit report must show both moved layers with preserved costs & GRN lineage.
    let trf_audit = get_fifo_layer_transfers(&db, biz.id).unwrap();
    assert_eq!(trf_audit.len(), 2);
    assert!(
        trf_audit
            .iter()
            .all(|t| t.from_warehouse_code == "WH-A" && t.to_warehouse_code == "WH-B")
    );
    assert_eq!(
        trf_audit
            .iter()
            .map(|t| t.qty_transferred_scaled)
            .sum::<i64>(),
        120_000
    );
    assert!(
        trf_audit
            .iter()
            .all(|t| t.source_movement_ref.starts_with("GRN-"))
    );

    // FIFO consumptions audit report must show exact WH-B consumption & COGS = 5 * $10.00 = $50.00.
    let cons_audit = get_fifo_layer_consumptions(&db, biz.id).unwrap();
    assert_eq!(cons_audit.len(), 1);
    assert_eq!(cons_audit[0].warehouse_code, "WH-B");
    assert_eq!(cons_audit[0].qty_consumed_scaled, 50_000);
    assert_eq!(cons_audit[0].unit_cost_minor, 1_000);
    assert_eq!(cons_audit[0].cogs_minor, 5_000);

    // Deactivating WH-B must block new transfers into WH-B.
    set_warehouse_active(&mut db, biz.id, wh_b_id, false).unwrap();
    let blocked = transfer_warehouse_stock(
        &mut db,
        biz.id,
        wh_a_id,
        wh_b_id,
        prod,
        10_000,
        Some("Should fail"),
        Some("trf-wf-blocked"),
    );
    assert!(blocked.is_err());
}
