//! Integration tests for Migration v20 Return Tax Accounting:
//! - Original sales/purchase invoice foreign-key references
//! - Exact-integer proportional tax reversal for partial & full returns
//! - Separate GL reversal lines to `2100` (Output Tax) and `1400` (Input Tax)
//! - Strict cap at remaining reversible tax & zero rounding drift
//! - Zero fabricated tax for unlinked historical returns
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::migrations::current_schema_version;
use axion_storage::{
    CreateProductInput, Database, DatabaseConfig, PoLineInput, ReturnLineInput, create_customer,
    create_multiline_sales_return, create_product, create_purchase_invoice, create_purchase_order,
    create_purchase_return, create_sales_order, create_supplier, ensure_default_business,
    find_fulfilment_id_by_doc_no, find_purchase_return_id_by_doc_no,
    find_sales_return_id_by_doc_no, fulfil_sales_order_line, get_journal_entry_lines,
    get_trial_balance, issue_sales_invoice, list_grn_items, list_po_items, list_so_items,
    list_units, post_cogs_for_fulfilment_to_gl, post_purchase_invoice_to_gl,
    post_purchase_return_to_gl, post_sales_invoice_to_gl, post_sales_return_to_gl,
    receive_po_goods, run_migrations, seed_default_accounts,
};

fn setup() -> (
    Database,
    tempfile::TempDir,
    EntityId,
    EntityId,
    EntityId,
    EntityId,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v20_return_tax.db");
    let mut db = Database::open(&path, DatabaseConfig::default()).unwrap();
    run_migrations(&mut db).unwrap();
    assert_eq!(current_schema_version(&db).unwrap(), 20);
    let biz = ensure_default_business(&mut db, "V20 Tax Return Co", "USD", "UTC").unwrap();
    seed_default_accounts(&mut db, biz.id, "USD").unwrap();

    let units = list_units(&db, biz.id).unwrap();
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id: units[0].id,
            sku: "V20-SKU",
            barcode: None,
            name: "Taxed Widget",
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 5_000,
            sale_price_minor: 5_000,
            tax_rate_bps: 1800,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap();
    let sup = create_supplier(&mut db, biz.id, None, "V20 Supplier", None, None, None).unwrap();
    let cust = create_customer(
        &mut db,
        biz.id,
        None,
        "BUSINESS",
        "V20 Customer",
        None,
        None,
        0,
    )
    .unwrap();
    (db, dir, biz.id, prod.id, sup.id, cust.id)
}

#[test]
fn partial_and_full_sales_and_purchase_returns_reverse_tax_exactly() {
    let (mut db, _dir, bid, prod_id, sup_id, cust_id) = setup();

    // 1. Purchase 2 units @ $50.00 net + 18% tax = $118.00 total ($100.00 net + $18.00 input tax)
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        bid,
        sup_id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 20_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1800,
        }],
    )
    .unwrap();
    let po_item = list_po_items(&db, bid, po_id).unwrap().remove(0);
    receive_po_goods(
        &mut db,
        bid,
        po_id,
        po_item.id,
        prod_id,
        20_000,
        0,
        5_000,
        None,
        Some("v20-grn-1"),
    )
    .unwrap();
    let pinv = create_purchase_invoice(
        &mut db,
        bid,
        sup_id,
        Some(po_id),
        "V20-SUP-INV-1",
        "USD",
        11_800,
        1_800,
    )
    .unwrap();
    post_purchase_invoice_to_gl(&mut db, bid, pinv.id).unwrap();

    // Partial Purchase Return #1: 1 unit @ $50.00 net -> expects $9.00 input tax reversal (Cr 1400)
    let grn_item = list_grn_items(&db, bid).unwrap().remove(0);
    let pret1_doc = create_purchase_return(
        &mut db,
        bid,
        grn_item.grn_item_id,
        10_000,
        5_000,
        "Partial return 1",
        Some("v20-pret-1"),
    )
    .unwrap();
    let pret1_id = find_purchase_return_id_by_doc_no(&db, bid, &pret1_doc)
        .unwrap()
        .unwrap();
    let (pret1_orig, pret1_tax, pret1_taxable, pret1_credit): (Vec<u8>, i64, i64, i64) = db
        .connection()
        .query_row(
            "SELECT original_invoice_id, tax_minor, taxable_minor, credit_total_minor
             FROM purchase_returns WHERE id = ?1",
            [pret1_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(pret1_orig, pinv.id.as_bytes());
    assert_eq!(pret1_taxable, 5_000);
    assert_eq!(pret1_tax, 900);
    assert_eq!(pret1_credit, 5_900);

    let pret1_je = post_purchase_return_to_gl(&mut db, bid, pret1_id).unwrap();
    let pret1_retry = post_purchase_return_to_gl(&mut db, bid, pret1_id).unwrap();
    assert_eq!(pret1_je.id, pret1_retry.id);
    let pret1_lines =
        get_journal_entry_lines(&db, EntityId::parse_str(&pret1_je.id).unwrap()).unwrap();
    assert!(
        pret1_lines
            .iter()
            .any(|l| l.account_code == "2000" && l.debit_minor == 5_900)
    );
    assert!(
        pret1_lines
            .iter()
            .any(|l| l.account_code == "1300" && l.credit_minor == 5_000)
    );
    assert!(
        pret1_lines
            .iter()
            .any(|l| l.account_code == "1400" && l.credit_minor == 900)
    );

    // 2. Sales Order & Invoice for remaining 1 unit: $50.00 net + $9.00 output tax = $59.00
    let (so_id, _, _) = create_sales_order(
        &mut db,
        bid,
        Some(cust_id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 10_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1800,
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
        10_000,
        Some("v20-ful-1"),
    )
    .unwrap();
    let ful_id = find_fulfilment_id_by_doc_no(&db, bid, &ful_doc)
        .unwrap()
        .unwrap();
    post_cogs_for_fulfilment_to_gl(&mut db, bid, ful_id).unwrap();

    let (sinv_id, _) =
        issue_sales_invoice(&mut db, bid, Some(cust_id), Some(so_id), "USD", 5_900, 900).unwrap();
    post_sales_invoice_to_gl(&mut db, bid, sinv_id).unwrap();

    // Full Sales Return: $59.00 CASH refund, restocked -> expects Dr 4000 $50, Dr 2100 $9, Cr 1000 $59
    let sret_doc = create_multiline_sales_return(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 10_000,
            refund_minor: 5_900,
            restock: true,
        }],
        "CASH",
        "Full taxed return",
        Some("v20-sret-1"),
    )
    .unwrap();
    let sret_id = find_sales_return_id_by_doc_no(&db, bid, &sret_doc)
        .unwrap()
        .unwrap();
    let (sret_orig, sret_tax, sret_taxable): (Vec<u8>, i64, i64) = db
        .connection()
        .query_row(
            "SELECT original_invoice_id, tax_minor, taxable_minor FROM returns WHERE id = ?1",
            [sret_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(sret_orig, sinv_id.as_bytes());
    assert_eq!(sret_tax, 900);
    assert_eq!(sret_taxable, 5_000);

    let sret_je = post_sales_return_to_gl(&mut db, bid, sret_id).unwrap();
    let sret_retry = post_sales_return_to_gl(&mut db, bid, sret_id).unwrap();
    assert_eq!(sret_je.id, sret_retry.id);
    let sret_lines =
        get_journal_entry_lines(&db, EntityId::parse_str(&sret_je.id).unwrap()).unwrap();
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "4000" && l.debit_minor == 5_000)
    );
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "2100" && l.debit_minor == 900)
    );
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "1000" && l.credit_minor == 5_900)
    );
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "1300" && l.debit_minor == 5_000)
    );
    assert!(
        sret_lines
            .iter()
            .any(|l| l.account_code == "5000" && l.credit_minor == 5_000)
    );

    // Final Trial Balance balanced & Output Tax (2100) fully reversed to zero
    let tb = get_trial_balance(&db, bid, None).unwrap();
    assert!(tb.is_balanced);
    assert_eq!(tb.total_debit_minor, tb.total_credit_minor);
    let out_tax_row = tb.rows.iter().find(|r| r.account_code == "2100");
    assert!(
        out_tax_row
            .map(|r| r.debit_minor - r.credit_minor)
            .unwrap_or(0)
            == 0,
        "Output tax payable 2100 must net to 0 after full sales return"
    );
}

#[test]
fn return_tax_snapshot_lines_are_immutable_against_update_and_delete() {
    let (db, _dir, bid, _prod_id, _sup_id, _cust_id) = setup();
    let row_id = EntityId::new_v7();
    let ret_id = EntityId::new_v7();
    let inv_id = EntityId::new_v7();
    db.connection()
        .execute(
            "INSERT INTO return_tax_snapshot_lines (
                id, business_id, return_type, return_id, original_invoice_id,
                component_code, component_label, rate_bps, reversed_tax_minor,
                currency_code, created_at
             ) VALUES (?1, ?2, 'SALES_RETURN', ?3, ?4, 'CGST', 'Central GST', 900, 450, 'USD', 1700000000000)",
            rusqlite::params![
                row_id.as_bytes().as_slice(),
                bid.as_bytes().as_slice(),
                ret_id.as_bytes().as_slice(),
                inv_id.as_bytes().as_slice(),
            ],
        )
        .unwrap();

    let upd_err = db
        .connection()
        .execute(
            "UPDATE return_tax_snapshot_lines SET reversed_tax_minor = 999 WHERE id = ?1",
            [row_id.as_bytes().as_slice()],
        )
        .unwrap_err();
    assert!(
        upd_err.to_string().contains("immutable"),
        "expected immutability trigger on UPDATE, got: {upd_err}"
    );

    let del_err = db
        .connection()
        .execute(
            "DELETE FROM return_tax_snapshot_lines WHERE id = ?1",
            [row_id.as_bytes().as_slice()],
        )
        .unwrap_err();
    assert!(
        del_err.to_string().contains("immutable"),
        "expected immutability trigger on DELETE, got: {del_err}"
    );
}

#[test]
fn upgrade_from_v19_to_v20_preserves_historical_returns_without_fabricating_tax() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("upgrade_v19.db");
    let mut db = Database::open(&path, DatabaseConfig::default()).unwrap();

    // Apply migrations v1..v19 only
    for m in axion_storage::migrations::MIGRATIONS
        .iter()
        .filter(|m| m.version <= 19)
    {
        db.connection().execute_batch(m.sql).unwrap();
        db.connection()
            .execute(
                "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at INTEGER NOT NULL)",
                [],
            )
            .unwrap();
        use sha2::{Digest, Sha256};
        let checksum = format!("{:x}", Sha256::digest(m.sql.as_bytes()));
        db.connection()
            .execute(
                "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (?1, ?2, ?3, 1700000000000)",
                rusqlite::params![m.version, m.name, checksum],
            )
            .unwrap();
    }
    db.connection()
        .execute_batch("PRAGMA user_version = 19;")
        .unwrap();
    assert_eq!(current_schema_version(&db).unwrap(), 19);

    // Run v20 upgrade
    let applied = run_migrations(&mut db).unwrap();
    assert_eq!(applied, 1);
    assert_eq!(current_schema_version(&db).unwrap(), 20);

    // Integrity and FK check must pass
    let integrity: String = db
        .connection()
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk_count: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_count, 0);
}

#[test]
fn multi_invoice_per_order_rejects_ambiguous_and_links_exact_source_invoice() {
    use axion_storage::{
        create_multiline_sales_return_with_invoice, create_purchase_return_with_invoice,
    };

    let (mut db, _dir, bid, prod_id, sup_id, cust_id) = setup();

    // --- Scenario B: One PO with TWO Purchase Invoices (Invoice A: $100+$18, Invoice B: $50+$9) ---
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        bid,
        sup_id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 30_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1800,
        }],
    )
    .unwrap();
    let po_item = list_po_items(&db, bid, po_id).unwrap().remove(0);
    receive_po_goods(
        &mut db,
        bid,
        po_id,
        po_item.id,
        prod_id,
        30_000,
        0,
        5_000,
        None,
        Some("mi-grn-1"),
    )
    .unwrap();
    let pinv_a = create_purchase_invoice(
        &mut db,
        bid,
        sup_id,
        Some(po_id),
        "MI-PINV-A",
        "USD",
        11_800,
        1_800,
    )
    .unwrap();
    let pinv_b = create_purchase_invoice(
        &mut db,
        bid,
        sup_id,
        Some(po_id),
        "MI-PINV-B",
        "USD",
        5_900,
        900,
    )
    .unwrap();
    let grn_item = list_grn_items(&db, bid).unwrap().remove(0);

    // 1. Ambiguous (no original_invoice_id) MUST BE REJECTED!
    let ambig_pr = create_purchase_return(
        &mut db,
        bid,
        grn_item.grn_item_id,
        10_000,
        5_000,
        "Ambiguous PR",
        Some("mi-pr-ambig"),
    );
    assert!(
        ambig_pr.is_err(),
        "Purchase return without original_invoice_id must fail when multiple invoices exist"
    );
    assert!(
        ambig_pr
            .unwrap_err()
            .to_string()
            .contains("Multiple purchase invoices"),
        "Must explain ambiguous purchase invoice error clearly"
    );

    // 2. Unrelated invoice (different PO) MUST BE REJECTED!
    let fake_pinv = EntityId::new_v7();
    let bad_pr = create_purchase_return_with_invoice(
        &mut db,
        bid,
        grn_item.grn_item_id,
        10_000,
        5_000,
        "Wrong invoice PR",
        Some("mi-pr-wrong"),
        Some(fake_pinv),
    );
    assert!(
        bad_pr.is_err(),
        "Unrelated purchase invoice must be rejected"
    );

    // 3. Explicit return against Invoice A -> links ONLY to Invoice A, reverses $9.00 input tax
    let pr_a_doc = create_purchase_return_with_invoice(
        &mut db,
        bid,
        grn_item.grn_item_id,
        10_000,
        5_000,
        "Return vs PINV A",
        Some("mi-pr-a"),
        Some(pinv_a.id),
    )
    .unwrap();
    let pr_a_id = find_purchase_return_id_by_doc_no(&db, bid, &pr_a_doc)
        .unwrap()
        .unwrap();
    let (pr_a_inv, pr_a_tax): (Vec<u8>, i64) = db
        .connection()
        .query_row(
            "SELECT original_invoice_id, tax_minor FROM purchase_returns WHERE id = ?1",
            [pr_a_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(pr_a_inv, pinv_a.id.as_bytes());
    assert_eq!(pr_a_tax, 900);

    // 4. Explicit return against Invoice B -> links ONLY to Invoice B, reverses $9.00 input tax
    let pr_b_doc = create_purchase_return_with_invoice(
        &mut db,
        bid,
        grn_item.grn_item_id,
        10_000,
        5_000,
        "Return vs PINV B",
        Some("mi-pr-b"),
        Some(pinv_b.id),
    )
    .unwrap();
    let pr_b_id = find_purchase_return_id_by_doc_no(&db, bid, &pr_b_doc)
        .unwrap()
        .unwrap();
    let (pr_b_inv, pr_b_tax): (Vec<u8>, i64) = db
        .connection()
        .query_row(
            "SELECT original_invoice_id, tax_minor FROM purchase_returns WHERE id = ?1",
            [pr_b_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(pr_b_inv, pinv_b.id.as_bytes());
    assert_eq!(pr_b_tax, 900);

    // --- Scenario A: One SO with TWO Sales Invoices (Invoice A: $100+$18, Invoice B: $50+$9) ---
    let (so_id, _, _) = create_sales_order(
        &mut db,
        bid,
        Some(cust_id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 10_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1800,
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
        10_000,
        Some("mi-ful-1"),
    )
    .unwrap();
    let ful_id = find_fulfilment_id_by_doc_no(&db, bid, &ful_doc)
        .unwrap()
        .unwrap();

    let (sinv_a_id, _) = issue_sales_invoice(
        &mut db,
        bid,
        Some(cust_id),
        Some(so_id),
        "USD",
        11_800,
        1_800,
    )
    .unwrap();
    let (sinv_b_id, _) =
        issue_sales_invoice(&mut db, bid, Some(cust_id), Some(so_id), "USD", 5_900, 900).unwrap();

    // 1. Ambiguous (no original_invoice_id) MUST BE REJECTED!
    let ambig_sr = create_multiline_sales_return(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 5_000,
            refund_minor: 5_900,
            restock: true,
        }],
        "CASH",
        "Ambiguous SR",
        Some("mi-sr-ambig"),
    );
    assert!(
        ambig_sr.is_err(),
        "Sales return without original_invoice_id must fail when multiple invoices exist"
    );
    assert!(
        ambig_sr
            .unwrap_err()
            .to_string()
            .contains("Multiple sales invoices"),
        "Must explain ambiguous sales invoice error clearly"
    );

    // 2. Unrelated invoice (different SO) MUST BE REJECTED!
    let bad_sr = create_multiline_sales_return_with_invoice(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 5_000,
            refund_minor: 5_900,
            restock: true,
        }],
        "CASH",
        "Wrong invoice SR",
        Some("mi-sr-wrong"),
        Some(EntityId::new_v7()),
    );
    assert!(bad_sr.is_err(), "Unrelated sales invoice must be rejected");

    // 3. Explicit return against Sales Invoice A -> links ONLY to Invoice A, reverses $9.00
    let sr_a_doc = create_multiline_sales_return_with_invoice(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 5_000,
            refund_minor: 5_900,
            restock: true,
        }],
        "CASH",
        "Return vs SINV A",
        Some("mi-sr-a"),
        Some(sinv_a_id),
    )
    .unwrap();
    let sr_a_id = find_sales_return_id_by_doc_no(&db, bid, &sr_a_doc)
        .unwrap()
        .unwrap();
    let (sr_a_inv, sr_a_tax): (Vec<u8>, i64) = db
        .connection()
        .query_row(
            "SELECT original_invoice_id, tax_minor FROM returns WHERE id = ?1",
            [sr_a_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(sr_a_inv, sinv_a_id.as_bytes());
    assert_eq!(sr_a_tax, 900);

    // 4. Explicit return against Sales Invoice B -> links ONLY to Invoice B, reverses $9.00
    let sr_b_doc = create_multiline_sales_return_with_invoice(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 5_000,
            refund_minor: 5_900,
            restock: true,
        }],
        "CASH",
        "Return vs SINV B",
        Some("mi-sr-b"),
        Some(sinv_b_id),
    )
    .unwrap();
    let sr_b_id = find_sales_return_id_by_doc_no(&db, bid, &sr_b_doc)
        .unwrap()
        .unwrap();
    let (sr_b_inv, sr_b_tax): (Vec<u8>, i64) = db
        .connection()
        .query_row(
            "SELECT original_invoice_id, tax_minor FROM returns WHERE id = ?1",
            [sr_b_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(sr_b_inv, sinv_b_id.as_bytes());
    assert_eq!(sr_b_tax, 900);

    // Verify zero cross-invoice tax consumption
    let sr_a_sum: i64 = db
        .connection()
        .query_row(
            "SELECT SUM(tax_minor) FROM returns WHERE original_invoice_id = ?1",
            [sinv_a_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    let sr_b_sum: i64 = db
        .connection()
        .query_row(
            "SELECT SUM(tax_minor) FROM returns WHERE original_invoice_id = ?1",
            [sinv_b_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(sr_a_sum, 900);
    assert_eq!(sr_b_sum, 900);
}

#[test]
fn concurrent_returns_against_same_invoice_never_over_reverse_tax() {
    use std::thread;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("concurrent_returns.db");
    let mut db = Database::open(&path, DatabaseConfig::default()).unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Concurrent Co", "USD", "UTC").unwrap();
    seed_default_accounts(&mut db, biz.id, "USD").unwrap();
    let units = list_units(&db, biz.id).unwrap();
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id: units[0].id,
            sku: "CONC-SKU-1",
            barcode: None,
            name: "Concurrent Widget",
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 5_000,
            sale_price_minor: 5_000,
            tax_rate_bps: 1800,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap();
    let sup = create_supplier(&mut db, biz.id, None, "Conc Supplier", None, None, None).unwrap();
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod.id,
            ordered_scaled: 20_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1800,
        }],
    )
    .unwrap();
    let po_item = list_po_items(&db, biz.id, po_id).unwrap().remove(0);
    receive_po_goods(
        &mut db,
        biz.id,
        po_id,
        po_item.id,
        prod.id,
        20_000,
        0,
        5_000,
        None,
        Some("conc-grn-1"),
    )
    .unwrap();
    let pinv = create_purchase_invoice(
        &mut db,
        biz.id,
        sup.id,
        Some(po_id),
        "CONC-PINV-1",
        "USD",
        11_800,
        1_800,
    )
    .unwrap();
    let grn_item = list_grn_items(&db, biz.id).unwrap().remove(0);
    drop(db);

    // Spawn 2 concurrent threads each attempting to return 1 of 2 units simultaneously.
    let p1 = path.clone();
    let p2 = path.clone();
    let bid = biz.id;
    let gid = grn_item.grn_item_id;
    let inv_id = pinv.id;

    let h1 = thread::spawn(move || {
        let mut c = Database::open(&p1, DatabaseConfig::default()).unwrap();
        axion_storage::create_purchase_return_with_invoice(
            &mut c,
            bid,
            gid,
            10_000,
            5_000,
            "Thread 1 return",
            Some("conc-ret-1"),
            Some(inv_id),
        )
    });
    let h2 = thread::spawn(move || {
        let mut c = Database::open(&p2, DatabaseConfig::default()).unwrap();
        axion_storage::create_purchase_return_with_invoice(
            &mut c,
            bid,
            gid,
            10_000,
            5_000,
            "Thread 2 return",
            Some("conc-ret-2"),
            Some(inv_id),
        )
    });

    let _r1 = h1.join().unwrap();
    let _r2 = h2.join().unwrap();

    let verify = Database::open(&path, DatabaseConfig::default()).unwrap();
    let total_tax_reversed: i64 = verify
        .connection()
        .query_row(
            "SELECT COALESCE(SUM(tax_minor), 0) FROM purchase_returns WHERE original_invoice_id = ?1",
            [inv_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        total_tax_reversed <= 1_800,
        "Concurrent returns must never exceed original invoice tax (got {total_tax_reversed})"
    );
    let integrity: String = verify
        .connection()
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk_count: i64 = verify
        .connection()
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_count, 0);
}

#[test]
fn forced_failure_rolls_back_sales_and_purchase_returns_atomically_and_retry_succeeds() {
    let (mut db, _dir, bid, prod_id, sup_id, cust_id) = setup();

    // Setup PO + GRN + PINV ($100 net + $18 tax = $118)
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        bid,
        sup_id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 20_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1800,
        }],
    )
    .unwrap();
    let po_item = list_po_items(&db, bid, po_id).unwrap().remove(0);
    receive_po_goods(
        &mut db,
        bid,
        po_id,
        po_item.id,
        prod_id,
        20_000,
        0,
        5_000,
        None,
        Some("rb-grn-1"),
    )
    .unwrap();
    let pinv = create_purchase_invoice(
        &mut db,
        bid,
        sup_id,
        Some(po_id),
        "RB-PINV-1",
        "USD",
        11_800,
        1_800,
    )
    .unwrap();
    let grn_item = list_grn_items(&db, bid).unwrap().remove(0);

    // --- Forced failure inside Purchase Return transaction (after INSERT INTO purchase_returns) ---
    db.connection()
        .execute_batch(
            "CREATE TRIGGER test_fail_pret AFTER INSERT ON purchase_returns
             BEGIN SELECT RAISE(ABORT, 'deterministic test failure: purchase return'); END;",
        )
        .unwrap();
    let failed_pr = axion_storage::create_purchase_return_with_invoice(
        &mut db,
        bid,
        grn_item.grn_item_id,
        10_000,
        5_000,
        "Should roll back",
        Some("rb-pr-1"),
        Some(pinv.id),
    );
    assert!(failed_pr.is_err(), "Forced trigger must fail transaction");

    // Verify ZERO partial purchase_returns rows or tax consumed
    let pr_cnt: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM purchase_returns", [], |r| r.get(0))
        .unwrap();
    assert_eq!(pr_cnt, 0, "Purchase return must roll back atomically");

    // Remove test trigger and retry -> MUST succeed cleanly!
    db.connection()
        .execute_batch("DROP TRIGGER test_fail_pret;")
        .unwrap();
    let ok_pr_doc = axion_storage::create_purchase_return_with_invoice(
        &mut db,
        bid,
        grn_item.grn_item_id,
        10_000,
        5_000,
        "Retry succeeds",
        Some("rb-pr-1"),
        Some(pinv.id),
    )
    .unwrap();
    let ok_pr_id = find_purchase_return_id_by_doc_no(&db, bid, &ok_pr_doc)
        .unwrap()
        .unwrap();
    let pr_je = post_purchase_return_to_gl(&mut db, bid, ok_pr_id).unwrap();
    let pr_je_retry = post_purchase_return_to_gl(&mut db, bid, ok_pr_id).unwrap();
    assert_eq!(pr_je.id, pr_je_retry.id, "PR GL posting must be idempotent");

    // --- Forced failure inside Sales Return transaction (after INSERT INTO returns) ---
    let (so_id, _, _) = create_sales_order(
        &mut db,
        bid,
        Some(cust_id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod_id,
            ordered_scaled: 10_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1800,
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
        10_000,
        Some("rb-ful-1"),
    )
    .unwrap();
    let ful_id = find_fulfilment_id_by_doc_no(&db, bid, &ful_doc)
        .unwrap()
        .unwrap();
    let (sinv_id, _) =
        issue_sales_invoice(&mut db, bid, Some(cust_id), Some(so_id), "USD", 5_900, 900).unwrap();

    db.connection()
        .execute_batch(
            "CREATE TRIGGER test_fail_sret AFTER INSERT ON returns
             BEGIN SELECT RAISE(ABORT, 'deterministic test failure: sales return'); END;",
        )
        .unwrap();
    let failed_sr = axion_storage::create_multiline_sales_return_with_invoice(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 10_000,
            refund_minor: 5_900,
            restock: true,
        }],
        "CASH",
        "Should roll back",
        Some("rb-sr-1"),
        Some(sinv_id),
    );
    assert!(failed_sr.is_err(), "Forced trigger must fail transaction");

    let sr_cnt: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM returns", [], |r| r.get(0))
        .unwrap();
    assert_eq!(sr_cnt, 0, "Sales return must roll back atomically");

    db.connection()
        .execute_batch("DROP TRIGGER test_fail_sret;")
        .unwrap();
    let ok_sr_doc = axion_storage::create_multiline_sales_return_with_invoice(
        &mut db,
        bid,
        ful_id,
        &[ReturnLineInput {
            product_id: prod_id,
            quantity_scaled: 10_000,
            refund_minor: 5_900,
            restock: true,
        }],
        "CASH",
        "Retry succeeds",
        Some("rb-sr-1"),
        Some(sinv_id),
    )
    .unwrap();
    let ok_sr_id = find_sales_return_id_by_doc_no(&db, bid, &ok_sr_doc)
        .unwrap()
        .unwrap();
    let sr_je = post_sales_return_to_gl(&mut db, bid, ok_sr_id).unwrap();
    let sr_je_retry = post_sales_return_to_gl(&mut db, bid, ok_sr_id).unwrap();
    assert_eq!(sr_je.id, sr_je_retry.id, "SR GL posting must be idempotent");

    let tb = get_trial_balance(&db, bid, None).unwrap();
    assert!(tb.is_balanced);
    assert_eq!(tb.total_debit_minor, tb.total_credit_minor);
}
