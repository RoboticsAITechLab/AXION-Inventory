//! Batch 08.1 E2E Tests: Automatic Sales/Purchase Invoice & Payment → GL Posting,
//! Idempotency, GST Summary & GL Tax Reconciliation, Balance Sheet & Trial Balance Equations.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, SupplierAllocationInput, create_customer,
    create_product, create_purchase_invoice, create_sales_order, create_supplier,
    ensure_default_business, get_balance_sheet, get_gst_summary, get_profit_and_loss,
    get_trial_balance, issue_sales_invoice, list_units, post_purchase_invoice_to_gl,
    post_sales_invoice_to_gl, post_sales_payment_to_gl, post_supplier_payment_to_gl,
    record_sales_invoice_payment, record_supplier_payment, run_migrations, seed_default_accounts,
};

#[test]
fn batch08_1_auto_gl_posting_idempotency_gst_reconciliation_e2e() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "AutoGL Store", "INR", "Asia/Kolkata").unwrap();
    seed_default_accounts(&mut db, biz.id, "INR").unwrap();

    let unit_id = list_units(&db, biz.id).unwrap()[0].id;
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "GL-ITEM-1",
            barcode: None,
            name: "Taxed Item",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 5_000,
            sale_price_minor: 10_000,
            tax_rate_bps: 1_800,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap()
    .id;
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-GL"),
        "BUSINESS",
        "GST Buyer",
        None,
        None,
        0,
    )
    .unwrap();
    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-GL"),
        "GST Supplier",
        None,
        None,
        None,
    )
    .unwrap();

    // 1. Sales Invoice: ₹100.00 + 18% GST = ₹118.00 (11_800 paise, tax = 1_800 paise)
    let (so_id, _, so_total) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "INR",
        0,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 10_000, // 1 unit
            unit_cost_minor: 10_000,
            discount_bps: 0,
            tax_rate_bps: 1_800,
        }],
    )
    .unwrap();
    assert_eq!(so_total, 11_800);
    let (sinv_id, _) =
        issue_sales_invoice(&mut db, biz.id, None, Some(so_id), "INR", so_total, 0).unwrap();

    // Auto-post Sales Invoice twice -> MUST be idempotent (same journal id!)
    let sj1 = post_sales_invoice_to_gl(&mut db, biz.id, sinv_id).unwrap();
    let sj2 = post_sales_invoice_to_gl(&mut db, biz.id, sinv_id).unwrap();
    assert_eq!(sj1.id, sj2.id);
    assert_eq!(sj1.total_minor, 11_800);

    // Partial customer payment ₹50.00 -> post to GL
    record_sales_invoice_payment(
        &mut db,
        biz.id,
        sinv_id,
        "BANK_TRANSFER",
        "INR",
        5_000,
        Some("UTR-1"),
        Some("b81-cpay-1"),
    )
    .unwrap();
    let pay_bytes: [u8; 16] = db
        .connection()
        .query_row(
            "SELECT id FROM payments WHERE business_id = ?1 LIMIT 1",
            [biz.id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    let cpay_id = EntityId::from_bytes(pay_bytes);
    let pj1 = post_sales_payment_to_gl(&mut db, biz.id, cpay_id).unwrap();
    let pj2 = post_sales_payment_to_gl(&mut db, biz.id, cpay_id).unwrap();
    assert_eq!(pj1.id, pj2.id);

    // 2. Purchase Invoice: ₹59.00 incl. ₹9.00 Input GST (5_900 total, 900 tax)
    let pinv = create_purchase_invoice(
        &mut db,
        biz.id,
        sup.id,
        None,
        "SUP-BILL-1",
        "INR",
        5_900,
        900,
    )
    .unwrap();
    let bj1 = post_purchase_invoice_to_gl(&mut db, biz.id, pinv.id).unwrap();
    let bj2 = post_purchase_invoice_to_gl(&mut db, biz.id, pinv.id).unwrap();
    assert_eq!(bj1.id, bj2.id);
    assert_eq!(bj1.total_minor, 5_900);

    // Supplier payment ₹29.00 -> post to GL
    let (spay_id, _) = record_supplier_payment(
        &mut db,
        biz.id,
        sup.id,
        None,
        "CASH",
        "INR",
        2_900,
        Some("CASH-1"),
        None,
        Some("b81-spay-1"),
        &[SupplierAllocationInput {
            purchase_invoice_id: pinv.id,
            amount_minor: 2_900,
        }],
    )
    .unwrap();
    let spj1 = post_supplier_payment_to_gl(&mut db, biz.id, spay_id).unwrap();
    let spj2 = post_supplier_payment_to_gl(&mut db, biz.id, spay_id).unwrap();
    assert_eq!(spj1.id, spj2.id);

    // 3. GST reconciliation MUST match exactly: Output ₹18.00 - Input ₹9.00 = Net ₹9.00
    let gst = get_gst_summary(&db, biz.id, None, None).unwrap();
    assert_eq!(gst.outward_invoice_count, 1);
    assert_eq!(gst.outward_taxable_minor, 10_000);
    assert_eq!(gst.output_tax_minor, 1_800);
    assert_eq!(gst.inward_invoice_count, 1);
    assert_eq!(gst.inward_taxable_minor, 5_000);
    assert_eq!(gst.input_tax_minor, 900);
    assert_eq!(gst.net_tax_liability_minor, 900);
    assert_eq!(gst.gl_output_tax_minor, 1_800);
    assert_eq!(gst.gl_input_tax_minor, 900);
    assert!(gst.is_reconciled);

    // 4. Trial Balance, P&L & Balance Sheet equations
    let tb = get_trial_balance(&db, biz.id, None).unwrap();
    assert!(tb.is_balanced);
    assert_eq!(tb.total_debit_minor, tb.total_credit_minor);

    let pnl = get_profit_and_loss(&db, biz.id, None, None).unwrap();
    assert_eq!(pnl.total_revenue_minor, 10_000);

    let bs = get_balance_sheet(&db, biz.id, None).unwrap();
    assert!(bs.is_balanced);
    assert_eq!(
        bs.total_assets_minor,
        bs.total_liabilities_minor + bs.total_equity_minor
    );

    // 5. Integrity & FK checks
    let integrity: String = db
        .connection()
        .query_row("PRAGMA integrity_check;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk_count: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check;", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_count, 0);
}
