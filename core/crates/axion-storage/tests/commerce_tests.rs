//! End-to-end integration tests for Phase 5:
//! 1. Supplier -> PO -> Partial/Full GRN -> Stock Update -> Archive Protection
//! 2. Customer -> SO (reservation != movement) -> Fulfilment -> Invoice -> Idempotent Payments

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, StorageError, archive_supplier, create_customer,
    create_product, create_purchase_order, create_sales_order, create_supplier,
    ensure_default_business, fulfil_sales_order_line, issue_sales_invoice, list_customers,
    list_purchase_orders, list_suppliers, list_units, receive_po_goods,
    record_sales_invoice_payment, run_migrations,
};

fn setup() -> (Database, EntityId, EntityId) {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "ERP Store", "INR", "Asia/Kolkata").unwrap();
    let unit_id = list_units(&db, biz.id).unwrap()[0].id;
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "ERP-001",
            barcode: Some("00998877"),
            name: "Olive Oil 1L",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 10_000,
            sale_price_minor: 15_000,
            tax_rate_bps: 1_800,
            reorder_level_scaled: 20_000,
        },
    )
    .unwrap();
    (db, biz.id, prod.id)
}

#[test]
fn procurement_po_grn_partial_and_full_updates_stock_and_blocks_supplier_archive() {
    let (mut db, bid, pid) = setup();
    let sup = create_supplier(
        &mut db,
        bid,
        Some("SUP-1"),
        "Global Foods",
        Some("Rohan"),
        Some("9876543210"),
        None,
    )
    .unwrap();
    assert_eq!(list_suppliers(&db, bid, Some("global")).unwrap().len(), 1);

    // Order 10 units @ ₹100.00, 10% discount, 18% tax, ₹50.00 shipping
    let (po_id, po_no, total) = create_purchase_order(
        &mut db,
        bid,
        sup.id,
        "INR",
        5_000,
        Some("Restock order"),
        &[PoLineInput {
            product_id: pid,
            ordered_scaled: 100_000,
            unit_cost_minor: 10_000,
            discount_bps: 1_000,
            tax_rate_bps: 1_800,
        }],
    )
    .unwrap();
    assert_eq!(po_no, "PO-00001");
    // 10*100 = 1000 gross, -100 disc = 900 net, +162 tax = 1062, +50 ship = 1112.00
    assert_eq!(total, 111_200);

    // Fetch po_item_id
    let po_item_bytes: Vec<u8> = db
        .connection()
        .query_row(
            "SELECT id FROM purchase_order_items WHERE po_id = ?1",
            [po_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    let po_item_id = EntityId::from_slice(&po_item_bytes).unwrap();

    // Partial GRN: 4 units accepted, 1 rejected -> PO stays PARTIALLY_RECEIVED
    let grn1 = receive_po_goods(
        &mut db,
        bid,
        po_id,
        po_item_id,
        pid,
        40_000,
        10_000,
        10_000,
        Some("DEL-1"),
        Some("grn-key-1"),
    )
    .unwrap();
    assert_eq!(grn1, "GRN-00001");
    assert_eq!(
        list_purchase_orders(&db, bid).unwrap()[0].status,
        "PARTIALLY_RECEIVED"
    );

    // Idempotent replay does NOT double-credit stock.
    let replay = receive_po_goods(
        &mut db,
        bid,
        po_id,
        po_item_id,
        pid,
        40_000,
        10_000,
        10_000,
        Some("DEL-1"),
        Some("grn-key-1"),
    )
    .unwrap();
    assert_eq!(replay, grn1);

    // Remaining 6 units -> PO becomes COMPLETED
    receive_po_goods(
        &mut db,
        bid,
        po_id,
        po_item_id,
        pid,
        60_000,
        0,
        10_000,
        Some("DEL-2"),
        Some("grn-key-2"),
    )
    .unwrap();
    assert_eq!(
        list_purchase_orders(&db, bid).unwrap()[0].status,
        "COMPLETED"
    );

    let on_hand: i64 = db
        .connection()
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE product_id = ?1",
            [pid.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(on_hand, 100_000); // 10.0000

    // Referenced supplier cannot be archived.
    assert!(matches!(
        archive_supplier(&mut db, bid, sup.id),
        Err(StorageError::Conflict(_))
    ));
}

#[test]
fn sales_reservation_fulfilment_invoice_and_idempotent_payments() {
    let (mut db, bid, pid) = setup();
    let cust = create_customer(
        &mut db,
        bid,
        Some("CUST-1"),
        "BUSINESS",
        "Apex Retailers",
        Some("9998887776"),
        None,
        500_000,
    )
    .unwrap();
    assert_eq!(list_customers(&db, bid, Some("apex")).unwrap().len(), 1);

    // Create SO for 5 units -> reservation must NOT create a stock movement!
    let (so_id, so_no, so_total) = create_sales_order(
        &mut db,
        bid,
        Some(cust.id),
        "INR",
        0,
        &[PoLineInput {
            product_id: pid,
            ordered_scaled: 50_000,
            unit_cost_minor: 15_000,
            discount_bps: 0,
            tax_rate_bps: 1_800,
        }],
    )
    .unwrap();
    assert_eq!(so_no, "SO-00001");
    assert_eq!(so_total, 88_500); // 750 + 135 tax = 885.00

    let mov_count_before: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM stock_movements", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mov_count_before, 0);

    // Fulfil 5 units -> deducts stock via SALE movement.
    let so_item_bytes: Vec<u8> = db
        .connection()
        .query_row(
            "SELECT id FROM sales_order_items WHERE so_id = ?1",
            [so_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    let so_item_id = EntityId::from_slice(&so_item_bytes).unwrap();
    let shp_no =
        fulfil_sales_order_line(&mut db, bid, so_id, so_item_id, pid, 50_000, Some("shp-1"))
            .unwrap();
    assert_eq!(shp_no, "SHP-00001");

    // Issue immutable sales invoice.
    let (inv_id, inv_no) = issue_sales_invoice(
        &mut db,
        bid,
        Some(cust.id),
        Some(so_id),
        "INR",
        88_500,
        13_500,
    )
    .unwrap();
    assert_eq!(inv_no, "INV-00001");

    // Deleting an issued invoice is blocked by DB trigger.
    assert!(
        db.connection()
            .execute(
                "DELETE FROM sales_invoices WHERE id = ?1",
                [inv_id.as_bytes().as_slice()],
            )
            .is_err()
    );

    // Partial payment (UPI)
    let st1 = record_sales_invoice_payment(
        &mut db,
        bid,
        inv_id,
        "WALLET_UPI",
        "INR",
        40_000,
        Some("UPI-REF-1"),
        Some("pay-1"),
    )
    .unwrap();
    assert_eq!(st1, "PARTIALLY_PAID");

    // Idempotent replay of same payment key does NOT double-charge.
    let replay = record_sales_invoice_payment(
        &mut db,
        bid,
        inv_id,
        "WALLET_UPI",
        "INR",
        40_000,
        Some("UPI-REF-1"),
        Some("pay-1"),
    )
    .unwrap();
    assert_eq!(replay, "PARTIALLY_PAID");

    // Final payment (CASH) -> PAID
    let st2 = record_sales_invoice_payment(
        &mut db,
        bid,
        inv_id,
        "CASH",
        "INR",
        48_500,
        None,
        Some("pay-2"),
    )
    .unwrap();
    assert_eq!(st2, "PAID");
}

#[test]
fn requisitions_purchase_returns_three_way_match_and_sales_returns() {
    let (mut db, bid, pid) = setup();

    // 1. Purchase Requisition workflow
    let req =
        axion_storage::create_requisition(&mut db, bid, pid, 50_000, Some("Low stock")).unwrap();
    assert_eq!(req.status, "DRAFT");
    axion_storage::update_requisition_status(&mut db, bid, req.id, "APPROVED").unwrap();
    assert_eq!(
        axion_storage::list_requisitions(&db, bid).unwrap()[0].status,
        "APPROVED"
    );

    // 2. PO + Partial GRN -> Purchase Return qty guard + SUPPLIER_RETURN ledger deduction
    let sup = create_supplier(&mut db, bid, None, "Vendor A", None, None, None).unwrap();
    let (po_id, _, po_total) = create_purchase_order(
        &mut db,
        bid,
        sup.id,
        "INR",
        0,
        None,
        &[PoLineInput {
            product_id: pid,
            ordered_scaled: 100_000,
            unit_cost_minor: 1_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po_item_bytes: Vec<u8> = db
        .connection()
        .query_row(
            "SELECT id FROM purchase_order_items WHERE po_id = ?1",
            [po_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    let po_item_id = EntityId::from_slice(&po_item_bytes).unwrap();
    receive_po_goods(
        &mut db, bid, po_id, po_item_id, pid, 100_000, 0, 1_000, None, None,
    )
    .unwrap();

    // 3. 3-Way Match: exact match -> MATCHED; duplicate invoice no rejected.
    let pinv = axion_storage::create_purchase_invoice(
        &mut db,
        bid,
        sup.id,
        Some(po_id),
        "SUP-INV-01",
        "INR",
        po_total,
        0,
    )
    .unwrap();
    assert_eq!(pinv.match_status, "MATCHED");
    assert!(
        axion_storage::create_purchase_invoice(
            &mut db,
            bid,
            sup.id,
            Some(po_id),
            "SUP-INV-01",
            "INR",
            po_total,
            0,
        )
        .is_err()
    );

    // Purchase Return of 3 units works; returning 8 more (exceeds remaining 7) fails!
    let grn_item = &axion_storage::list_grn_items(&db, bid).unwrap()[0];
    axion_storage::create_purchase_return(
        &mut db,
        bid,
        grn_item.grn_item_id,
        30_000,
        1_000,
        "Damaged box",
        Some("pret-1"),
    )
    .unwrap();
    assert!(
        axion_storage::create_purchase_return(
            &mut db,
            bid,
            grn_item.grn_item_id,
            80_000,
            1_000,
            "Over-return",
            None,
        )
        .is_err()
    );

    // 4. Sales Return: restock=false does NOT add stock; restock=true adds stock!
    let bal_before: i64 = db
        .connection()
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE product_id = ?1",
            [pid.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    axion_storage::create_sales_return(
        &mut db,
        bid,
        pid,
        10_000,
        1_500,
        "CASH",
        false,
        "Opened/damaged",
    )
    .unwrap();
    let bal_after_no_restock: i64 = db
        .connection()
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE product_id = ?1",
            [pid.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(bal_before, bal_after_no_restock);

    axion_storage::create_sales_return(
        &mut db,
        bid,
        pid,
        10_000,
        1_500,
        "CASH",
        true,
        "Sealed return",
    )
    .unwrap();
    let bal_after_restock: i64 = db
        .connection()
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE product_id = ?1",
            [pid.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(bal_after_restock, bal_before + 10_000);
}
