//! Batch 07 Gap Closure E2E Tests: Customer SKU Pricing Matrix, Precedence & Historical Snapshot Integrity.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::UtcTimestamp;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, UpdateCustomerProfileInput, create_customer,
    create_customer_group, create_customer_sku_price, create_product, create_sales_order,
    ensure_default_business, get_sales_invoice_document, issue_sales_invoice,
    list_customer_sku_prices, list_units, resolve_customer_product_price, run_migrations,
    set_customer_sku_price_active, update_customer_profile,
};

#[test]
fn batch07_customer_sku_pricing_precedence_guards_and_snapshot_integrity() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Pricing E2E Store", "USD", "UTC").unwrap();
    let unit_id = list_units(&db, biz.id).unwrap()[0].id;
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "SKU-PR-1",
            barcode: None,
            name: "Standard Item",
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 1_000,
            sale_price_minor: 5_000, // $50.00 standard price
            tax_rate_bps: 0,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap()
    .id;

    let grp = create_customer_group(&mut db, biz.id, "VIP", None, 1_000).unwrap(); // 10% group disc
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-PR"),
        "BUSINESS",
        "VIP Buyer",
        None,
        None,
        0,
    )
    .unwrap();
    let plain_cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-PLAIN"),
        "INDIVIDUAL",
        "Walk Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // 1. Standard price for customer without rules
    let std_res =
        resolve_customer_product_price(&db, biz.id, Some(plain_cust.id), prod, None).unwrap();
    assert_eq!(std_res.unit_price_minor, 5_000);
    assert_eq!(std_res.discount_bps, 0);
    assert_eq!(std_res.source, "STANDARD_PRICE");

    // 2. Customer default discount fallback (5%)
    update_customer_profile(
        &mut db,
        biz.id,
        &UpdateCustomerProfileInput {
            customer_id: cust.id,
            customer_code: Some("CUS-PR"),
            customer_type: "BUSINESS",
            name: "VIP Buyer",
            phone: None,
            email: None,
            tax_identifier: None,
            credit_limit_minor: 0,
            group_id: None,
            company_name: None,
            contact_person: None,
            billing_address: None,
            shipping_address: None,
            payment_terms_days: 0,
            preferred_currency: Some("USD"),
            default_discount_bps: 500,
            notes: None,
        },
    )
    .unwrap();
    let cust_disc = resolve_customer_product_price(&db, biz.id, Some(cust.id), prod, None).unwrap();
    assert_eq!(cust_disc.source, "CUSTOMER_DEFAULT_DISCOUNT");
    assert_eq!(cust_disc.discount_bps, 500);

    // 3. Assign group -> group discount (10%) takes precedence over customer default (5%)
    update_customer_profile(
        &mut db,
        biz.id,
        &UpdateCustomerProfileInput {
            customer_id: cust.id,
            customer_code: Some("CUS-PR"),
            customer_type: "BUSINESS",
            name: "VIP Buyer",
            phone: None,
            email: None,
            tax_identifier: None,
            credit_limit_minor: 0,
            group_id: Some(grp.id),
            company_name: None,
            contact_person: None,
            billing_address: None,
            shipping_address: None,
            payment_terms_days: 0,
            preferred_currency: Some("USD"),
            default_discount_bps: 500,
            notes: None,
        },
    )
    .unwrap();
    let grp_disc = resolve_customer_product_price(&db, biz.id, Some(cust.id), prod, None).unwrap();
    assert_eq!(grp_disc.source, "GROUP_DISCOUNT");
    assert_eq!(grp_disc.discount_bps, 1_000);

    // 4. Guards: negative price & invalid date range rejected
    assert!(
        create_customer_sku_price(
            &mut db,
            biz.id,
            cust.id,
            prod,
            "FIXED_PRICE",
            Some(-100),
            0,
            "USD",
            None,
            None,
        )
        .is_err()
    );
    assert!(
        create_customer_sku_price(
            &mut db,
            biz.id,
            cust.id,
            prod,
            "FIXED_PRICE",
            Some(3_500),
            0,
            "USD",
            Some(2_000),
            Some(1_000),
        )
        .is_err()
    );

    // 5. Active SKU fixed override ($35.00) beats group & customer defaults
    let rule = create_customer_sku_price(
        &mut db,
        biz.id,
        cust.id,
        prod,
        "FIXED_PRICE",
        Some(3_500),
        0,
        "USD",
        None,
        None,
    )
    .unwrap();
    // Duplicate active rule rejected
    assert!(
        create_customer_sku_price(
            &mut db,
            biz.id,
            cust.id,
            prod,
            "DISCOUNT_PERCENT",
            None,
            2_000,
            "USD",
            None,
            None,
        )
        .is_err()
    );

    let sku_res = resolve_customer_product_price(&db, biz.id, Some(cust.id), prod, None).unwrap();
    assert_eq!(sku_res.unit_price_minor, 3_500);
    assert_eq!(sku_res.discount_bps, 0);
    assert_eq!(sku_res.source, "CUSTOMER_SKU_FIXED");

    // 6. Create SO & immutable invoice snapshot at override price $35.00
    let (so_id, _, total) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 20_000, // 2 units
            unit_cost_minor: sku_res.unit_price_minor,
            discount_bps: sku_res.discount_bps,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    assert_eq!(total, 7_000);
    let (inv_id, _) =
        issue_sales_invoice(&mut db, biz.id, None, Some(so_id), "USD", total, 0).unwrap();

    // 7. Deactivate rule & create new $42.00 rule -> falls back / updates, old invoice UNCHANGED!
    set_customer_sku_price_active(&mut db, biz.id, rule.id, false).unwrap();
    let fallback = resolve_customer_product_price(&db, biz.id, Some(cust.id), prod, None).unwrap();
    assert_eq!(fallback.source, "GROUP_DISCOUNT");

    let past = UtcTimestamp::now().epoch_millis() - 10_000;
    let _expired = create_customer_sku_price(
        &mut db,
        biz.id,
        cust.id,
        prod,
        "FIXED_PRICE",
        Some(4_200),
        0,
        "USD",
        Some(past - 50_000),
        Some(past),
    )
    .unwrap();
    // Expired rule must NOT apply today
    let after_exp = resolve_customer_product_price(&db, biz.id, Some(cust.id), prod, None).unwrap();
    assert_eq!(after_exp.source, "GROUP_DISCOUNT");

    // Historical invoice snapshot still $70.00 ($35.00 * 2)
    let doc = get_sales_invoice_document(&db, biz.id, inv_id).unwrap();
    assert_eq!(doc.total_minor, 7_000);
    assert_eq!(doc.items[0].unit_price_minor, 3_500);
    assert_eq!(
        list_customer_sku_prices(&db, biz.id, Some(cust.id), true)
            .unwrap()
            .len(),
        2
    );

    // 8. Integrity & FK checks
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
