//! Integration tests for Batch 12: FIFO COGS GL on Sales Fulfilment,
//! Sales Returns GL, and Purchase Returns GL (all exact integer minor units).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, DatabaseConfig, PoLineInput, ReturnLineInput,
    compute_fulfilment_fifo_cogs_minor, compute_sales_return_restored_cost_minor, create_customer,
    create_multiline_sales_return, create_product, create_purchase_invoice, create_purchase_order,
    create_purchase_return, create_sales_order, create_supplier, ensure_default_business,
    find_fulfilment_id_by_doc_no, find_purchase_return_id_by_doc_no,
    find_sales_return_id_by_doc_no, fulfil_sales_order_line, get_journal_entry_lines,
    get_trial_balance, issue_sales_invoice, list_grn_items, list_po_items, list_so_items,
    list_units, post_cogs_for_fulfilment_to_gl, post_purchase_invoice_to_gl,
    post_purchase_return_to_gl, post_sales_invoice_to_gl, post_sales_return_to_gl,
    receive_po_goods, run_migrations, seed_default_accounts,
};

fn setup_db() -> (
    Database,
    tempfile::TempDir,
    EntityId,
    EntityId,
    EntityId,
    EntityId,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("batch12.db");
    let mut db = Database::open(&path, DatabaseConfig::default()).unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Batch12 Test Co", "USD", "UTC").unwrap();
    seed_default_accounts(&mut db, biz.id, "USD").unwrap();

    let units = list_units(&db, biz.id).unwrap();
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id: units[0].id,
            sku: "B12-WIDGET",
            barcode: None,
            name: "Batch 12 Widget",
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 1_000,
            sale_price_minor: 3_000,
            tax_rate_bps: 0,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap();
    let sup = create_supplier(&mut db, biz.id, None, "Batch12 Supplier", None, None, None).unwrap();
    let cust = create_customer(
        &mut db,
        biz.id,
        None,
        "BUSINESS",
        "Batch12 Customer",
        None,
        None,
        0,
    )
    .unwrap();
    (db, dir, biz.id, prod.id, sup.id, cust.id)
}

#[test]
fn fifo_cogs_and_returns_reconcile_trial_balance_exactly() {
    let (mut db, _dir, bid, prod_id, sup_id, cust_id) = setup_db();

    // 1. Purchase Layer 1: 5 units @ $10.00 ($50.00 total)
    let (po1_id, _, _) = create_purchase_order(
        &mut db,
        bid,
        sup_id,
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
    let po1_item = list_po_items(&db, bid, po1_id).unwrap().remove(0);
    receive_po_goods(
        &mut db,
        bid,
        po1_id,
        po1_item.id,
        prod_id,
        50_000,
        0,
        1_000,
        None,
        None,
    )
    .unwrap();
    let pinv1 = create_purchase_invoice(
        &mut db,
        bid,
        sup_id,
        Some(po1_id),
        "SUP-INV-1",
        "USD",
        5_000,
        0,
    )
    .unwrap();
    post_purchase_invoice_to_gl(&mut db, bid, pinv1.id).unwrap();

    // 2. Purchase Layer 2: 5 units @ $20.00 ($100.00 total)
    let (po2_id, _, _) = create_purchase_order(
        &mut db,
        bid,
        sup_id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 50_000,
            unit_cost_minor: 2_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po2_item = list_po_items(&db, bid, po2_id).unwrap().remove(0);
    receive_po_goods(
        &mut db,
        bid,
        po2_id,
        po2_item.id,
        prod_id,
        50_000,
        0,
        2_000,
        None,
        None,
    )
    .unwrap();
    let pinv2 = create_purchase_invoice(
        &mut db,
        bid,
        sup_id,
        Some(po2_id),
        "SUP-INV-2",
        "USD",
        10_000,
        0,
    )
    .unwrap();
    post_purchase_invoice_to_gl(&mut db, bid, pinv2.id).unwrap();

    // 3. Sell & fulfil 7 units @ $30.00 ($210.00 revenue).
    //    FIFO COGS must be: 5 * $10 + 2 * $20 = $90.00 (9_000 minor units).
    let (so_id, _, _) = create_sales_order(
        &mut db,
        bid,
        Some(cust_id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 70_000,
            unit_cost_minor: 3_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let so_item = list_so_items(&db, bid, so_id).unwrap().remove(0);
    let ful_doc = fulfil_sales_order_line(
        &mut db,
        bid,
        so_id,
        so_item.id,
        prod_id,
        70_000,
        Some("ful-b12-1"),
    )
    .unwrap();
    let ful_id = find_fulfilment_id_by_doc_no(&db, bid, &ful_doc)
        .unwrap()
        .expect("fulfilment exists");
    let cogs = compute_fulfilment_fifo_cogs_minor(&db, bid, ful_id).unwrap();
    assert_eq!(cogs, 9_000, "5*$10 + 2*$20 = $90.00 exact FIFO COGS");

    let cogs_je = post_cogs_for_fulfilment_to_gl(&mut db, bid, ful_id).unwrap();
    let cogs_je_retry = post_cogs_for_fulfilment_to_gl(&mut db, bid, ful_id).unwrap();
    assert_eq!(
        cogs_je.id, cogs_je_retry.id,
        "COGS GL posting must be idempotent"
    );
    let cogs_je_id = EntityId::parse_str(&cogs_je.id).unwrap();
    let cogs_lines = get_journal_entry_lines(&db, cogs_je_id).unwrap();
    assert_eq!(cogs_lines.len(), 2);
    assert!(
        cogs_lines
            .iter()
            .any(|l| l.account_code == "5000" && l.debit_minor == 9_000 && l.credit_minor == 0)
    );
    assert!(
        cogs_lines
            .iter()
            .any(|l| l.account_code == "1300" && l.credit_minor == 9_000 && l.debit_minor == 0)
    );

    // Issue sales invoice ($210.00 revenue)
    let (sinv_id, _) =
        issue_sales_invoice(&mut db, bid, Some(cust_id), Some(so_id), "USD", 21_000, 0).unwrap();
    post_sales_invoice_to_gl(&mut db, bid, sinv_id).unwrap();

    // 4. Sales Return: 1 unit restocked, CASH refund $30.00 (LIFO reversal restores $20.00 layer 2)
    let sret_doc = create_multiline_sales_return(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 10_000,
            refund_minor: 3_000,
            restock: true,
        }],
        "CASH",
        "Customer changed mind",
        Some("sret-b12-1"),
    )
    .unwrap();
    let sret_id = find_sales_return_id_by_doc_no(&db, bid, &sret_doc)
        .unwrap()
        .expect("sales return exists");
    let restored = compute_sales_return_restored_cost_minor(&db, bid, sret_id).unwrap();
    assert_eq!(restored, 2_000, "LIFO return restores $20.00 from layer 2");

    let sret_je = post_sales_return_to_gl(&mut db, bid, sret_id).unwrap();
    let sret_je_retry = post_sales_return_to_gl(&mut db, bid, sret_id).unwrap();
    assert_eq!(
        sret_je.id, sret_je_retry.id,
        "Sales return GL posting must be idempotent"
    );
    let sret_je_id = EntityId::parse_str(&sret_je.id).unwrap();
    let sret_lines = get_journal_entry_lines(&db, sret_je_id).unwrap();
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "4000" && l.debit_minor == 3_000)
    );
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "1000" && l.credit_minor == 3_000)
    );
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "1300" && l.debit_minor == 2_000)
    );
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "5000" && l.credit_minor == 2_000)
    );

    // 5. Purchase Return: 1 unit from GRN layer 2 @ $20.00 ($20.00 credit)
    let grn_items = list_grn_items(&db, bid).unwrap();
    let grn_po2 = grn_items
        .iter()
        .find(|g| g.product_id == prod_id && g.accepted_scaled == 50_000)
        .expect("GRN item exists");
    let pret_doc = create_purchase_return(
        &mut db,
        bid,
        grn_po2.grn_item_id,
        10_000,
        2_000,
        "Damaged in transit",
        Some("pret-b12-1"),
    )
    .unwrap();
    let pret_id = find_purchase_return_id_by_doc_no(&db, bid, &pret_doc)
        .unwrap()
        .expect("purchase return exists");
    let pret_je = post_purchase_return_to_gl(&mut db, bid, pret_id).unwrap();
    let pret_je_retry = post_purchase_return_to_gl(&mut db, bid, pret_id).unwrap();
    assert_eq!(
        pret_je.id, pret_je_retry.id,
        "Purchase return GL posting must be idempotent"
    );
    let pret_je_id = EntityId::parse_str(&pret_je.id).unwrap();
    let pret_lines = get_journal_entry_lines(&db, pret_je_id).unwrap();
    assert!(
        pret_lines
            .iter()
            .any(|l| l.account_code == "2000" && l.debit_minor == 2_000)
    );
    assert!(
        pret_lines
            .iter()
            .any(|l| l.account_code == "1300" && l.credit_minor == 2_000)
    );

    // 6. Full Trial Balance reconciliation check
    let tb = get_trial_balance(&db, bid, None).unwrap();
    assert!(
        tb.is_balanced,
        "Trial Balance must remain perfectly balanced"
    );
    assert_eq!(tb.total_debit_minor, tb.total_credit_minor);
}
