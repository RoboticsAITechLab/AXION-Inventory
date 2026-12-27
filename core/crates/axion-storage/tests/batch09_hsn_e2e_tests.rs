//! Batch 09 Post-Merge Gap Closure E2E Tests:
//! HSN/SAC classification CRUD, validation, clear, grouped outward summary reconciliation
//! (including explicit UNCLASSIFIED grouping), and SQLite integrity.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_storage::{
    CreateProductInput, Database, PoLineInput, create_customer, create_product, create_sales_order,
    ensure_default_business, get_hsn_sac_outward_summary, issue_sales_invoice,
    list_product_hsn_sac, list_units, run_migrations, set_product_hsn_sac,
};

#[test]
fn batch09_hsn_sac_crud_validation_and_grouped_outward_reconciliation() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "HSN Test Store", "INR", "Asia/Kolkata").unwrap();
    let unit_id = list_units(&db, biz.id).unwrap()[0].id;

    let p_cls = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "HSN-1",
            barcode: None,
            name: "Classified Widget",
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

    let p_uncls = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "HSN-2",
            barcode: None,
            name: "Unclassified Widget",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 2_000,
            sale_price_minor: 5_000,
            tax_rate_bps: 1_200,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap()
    .id;

    // 1. Validation guards
    assert!(set_product_hsn_sac(&mut db, biz.id, p_cls, Some("1"), None).is_err());
    assert!(set_product_hsn_sac(&mut db, biz.id, p_cls, Some("84-71"), None).is_err());

    // 2. Assign, update, then verify list
    assert_eq!(
        set_product_hsn_sac(&mut db, biz.id, p_cls, Some("8471"), Some("Laptops")).unwrap(),
        Some("8471".to_owned())
    );
    assert_eq!(
        set_product_hsn_sac(&mut db, biz.id, p_cls, Some("847130"), Some("Portable PCs")).unwrap(),
        Some("847130".to_owned())
    );
    let list = list_product_hsn_sac(&db, biz.id).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(
        list.iter()
            .find(|r| r.product_id == p_cls)
            .unwrap()
            .hsn_sac_code
            .as_deref(),
        Some("847130")
    );

    // 3. Issue sales order + invoice with both classified and unclassified lines
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-HSN"),
        "BUSINESS",
        "Buyer",
        None,
        None,
        0,
    )
    .unwrap();
    let (so_id, _, total) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "INR",
        0,
        &[
            PoLineInput {
                product_id: p_cls,
                ordered_scaled: 10_000, // 1 * ₹100 + 18% = ₹118
                unit_cost_minor: 10_000,
                discount_bps: 0,
                tax_rate_bps: 1_800,
            },
            PoLineInput {
                product_id: p_uncls,
                ordered_scaled: 20_000, // 2 * ₹50 + 12% = ₹112
                unit_cost_minor: 5_000,
                discount_bps: 0,
                tax_rate_bps: 1_200,
            },
        ],
    )
    .unwrap();
    assert_eq!(total, 23_000);
    issue_sales_invoice(&mut db, biz.id, None, Some(so_id), "INR", total, 0).unwrap();

    // 4. Grouped outward summary reconciles exactly to ₹230.00 (₹118 classified + ₹112 UNCLASSIFIED)
    let summary = get_hsn_sac_outward_summary(&db, biz.id, None, None).unwrap();
    assert_eq!(summary.len(), 2);
    assert_eq!(summary[0].hsn_sac_code, "847130");
    assert_eq!(summary[0].taxable_minor, 10_000);
    assert_eq!(summary[0].tax_minor, 1_800);
    assert_eq!(summary[0].total_minor, 11_800);
    assert_eq!(summary[1].hsn_sac_code, "UNCLASSIFIED");
    assert_eq!(summary[1].taxable_minor, 10_000);
    assert_eq!(summary[1].tax_minor, 1_200);
    assert_eq!(summary[1].total_minor, 11_200);
    assert_eq!(summary.iter().map(|r| r.total_minor).sum::<i64>(), total);

    // 5. Clearing classification succeeds cleanly
    assert_eq!(
        set_product_hsn_sac(&mut db, biz.id, p_cls, None, None).unwrap(),
        None
    );

    // 6. Integrity & FK check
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
