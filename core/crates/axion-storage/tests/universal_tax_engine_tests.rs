//! Phase 3 Universal Tax Engine Integration Tests:
//! Multi-component US/CA/IN/EU tax calculation, tax-inclusive extraction,
//! tax-exempt profiles, snapshot persistence in `tax_breakdown_lines` (v18),
//! and `purchase_returns` currency inheritance (fixing hardcoded 'INR').

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::migrations::{current_schema_version, run_migrations};
use axion_storage::{
    CreateProductInput, Database, PoLineInput, TaxComponentInput, calculate_tax_preview,
    create_product, create_purchase_order, create_purchase_return, create_supplier,
    create_tax_profile, ensure_default_business, ensure_default_international_config,
    list_grn_items, list_po_items, list_tax_breakdown_for_document, list_units, receive_po_goods,
    snapshot_tax_breakdown_for_line,
};

fn setup(currency: &str, tz: &str) -> (Database, EntityId) {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Tax Engine Test Co", currency, tz).unwrap();
    ensure_default_international_config(&mut db, biz.id).unwrap();
    (db, biz.id)
}

#[test]
fn multicomponent_exclusive_inclusive_and_exempt_snapshots() {
    let (mut db, bid) = setup("USD", "America/New_York");

    // 1. US State + Local Sales Tax (exclusive)
    let us_prof = create_tax_profile(
        &mut db,
        bid,
        "US",
        "Texas Combined 8.25%",
        false,
        false,
        true,
        &[
            TaxComponentInput {
                code: "STATE_TAX".to_owned(),
                label: "TX State Tax".to_owned(),
                rate_bps: 625,
                jurisdiction: Some("TX".to_owned()),
                hsn_sac_code: None,
            },
            TaxComponentInput {
                code: "LOCAL_TAX".to_owned(),
                label: "Austin Local Tax".to_owned(),
                rate_bps: 200,
                jurisdiction: Some("Austin".to_owned()),
                hsn_sac_code: None,
            },
        ],
    )
    .unwrap();
    let us_pid = EntityId::parse_str(&us_prof.id).unwrap();
    let preview = calculate_tax_preview(&db, bid, us_pid, 10_000, "USD").unwrap();
    assert_eq!(preview.taxable_minor, 10_000);
    assert_eq!(preview.total_tax_minor, 825);
    assert_eq!(preview.total_minor, 10_825);
    assert_eq!(preview.components.len(), 2);

    let doc_id = EntityId::new_v7();
    let line_id = EntityId::new_v7();
    let snap = snapshot_tax_breakdown_for_line(
        &mut db,
        bid,
        "SALES_INVOICE",
        doc_id,
        line_id,
        us_pid,
        10_000,
        "USD",
    )
    .unwrap();
    assert_eq!(snap.total_minor, 10_825);
    let rows = list_tax_breakdown_for_document(&db, bid, "SALES_INVOICE", doc_id).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].currency_code, "USD");
    assert!(!rows[0].is_inclusive);
    assert_eq!(rows.iter().map(|r| r.tax_minor).sum::<i64>(), 825);

    // 2. EU VAT-inclusive (19%)
    let eu_prof = create_tax_profile(
        &mut db,
        bid,
        "EU",
        "Germany Standard VAT 19%",
        true,
        false,
        false,
        &[TaxComponentInput {
            code: "VAT".to_owned(),
            label: "MwSt".to_owned(),
            rate_bps: 1_900,
            jurisdiction: Some("DE".to_owned()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    let eu_pid = EntityId::parse_str(&eu_prof.id).unwrap();
    let eu_calc = calculate_tax_preview(&db, bid, eu_pid, 11_900, "EUR").unwrap();
    assert!(eu_calc.is_inclusive);
    assert_eq!(eu_calc.taxable_minor, 10_000);
    assert_eq!(eu_calc.total_tax_minor, 1_900);
    assert_eq!(eu_calc.total_minor, 11_900);

    // 3. Canada GST + PST (exclusive)
    let ca_prof = create_tax_profile(
        &mut db,
        bid,
        "CA",
        "BC GST + PST 12%",
        false,
        false,
        false,
        &[
            TaxComponentInput {
                code: "GST".to_owned(),
                label: "Federal GST".to_owned(),
                rate_bps: 500,
                jurisdiction: Some("CA".to_owned()),
                hsn_sac_code: None,
            },
            TaxComponentInput {
                code: "PST".to_owned(),
                label: "BC PST".to_owned(),
                rate_bps: 700,
                jurisdiction: Some("BC".to_owned()),
                hsn_sac_code: None,
            },
        ],
    )
    .unwrap();
    let ca_pid = EntityId::parse_str(&ca_prof.id).unwrap();
    let ca_calc = calculate_tax_preview(&db, bid, ca_pid, 20_000, "CAD").unwrap();
    assert_eq!(ca_calc.total_tax_minor, 2_400);
    assert_eq!(ca_calc.total_minor, 22_400);

    // 4. Schema version & SQLite integrity
    assert_eq!(current_schema_version(&db).unwrap(), 18);
    let integrity: String = db
        .connection()
        .query_row("PRAGMA integrity_check;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk_errors: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM pragma_foreign_key_check();",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fk_errors, 0);
}

#[test]
fn purchase_return_inherits_parent_po_currency_not_hardcoded_inr() {
    let (mut db, bid) = setup("EUR", "Europe/Berlin");
    let unit_id = list_units(&db, bid).unwrap()[0].id;
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "EUR-PART-1",
            barcode: None,
            name: "European Part",
            description: None,
            image_ref: None,
            currency_code: "EUR",
            cost_price_minor: 5_000,
            sale_price_minor: 8_000,
            tax_rate_bps: 1_900,
            reorder_level_scaled: 0,
        },
    )
    .unwrap();
    let sup = create_supplier(
        &mut db,
        bid,
        Some("SUP-DE"),
        "Berlin GmbH",
        None,
        None,
        None,
    )
    .unwrap();
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        bid,
        sup.id,
        "EUR",
        0,
        None,
        &[PoLineInput {
            product_id: prod.id,
            ordered_scaled: 50_000,
            unit_cost_minor: 5_000,
            discount_bps: 0,
            tax_rate_bps: 1_900,
        }],
    )
    .unwrap();
    let po_item_id = list_po_items(&db, bid, po_id).unwrap()[0].id;
    let _grn_no = receive_po_goods(
        &mut db,
        bid,
        po_id,
        po_item_id,
        prod.id,
        50_000,
        0,
        5_000,
        Some("DEL-EUR-1"),
        Some("grn-eur-1"),
    )
    .unwrap();
    let grn_items = list_grn_items(&db, bid).unwrap();
    let ret_doc = create_purchase_return(
        &mut db,
        bid,
        grn_items[0].grn_item_id,
        10_000,
        5_000,
        "Damaged in transit",
        Some("pret-eur-1"),
    )
    .unwrap();

    let saved_currency: String = db
        .connection()
        .query_row(
            "SELECT currency_code FROM purchase_returns WHERE doc_number = ?1",
            [&ret_doc],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(saved_currency, "EUR");
}

#[test]
fn uk_gbp_vat_standard_reduced_zero_inclusive_and_exclusive() {
    let (mut db, bid) = setup("GBP", "Europe/London");

    // Standard-rated test VAT (20% exclusive)
    let std_prof = create_tax_profile(
        &mut db,
        bid,
        "EU",
        "UK Standard VAT 20% (Test)",
        false,
        false,
        false,
        &[TaxComponentInput {
            code: "VAT".to_owned(),
            label: "Standard VAT".to_owned(),
            rate_bps: 2_000,
            jurisdiction: Some("GB".to_owned()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    let std_pid = EntityId::parse_str(&std_prof.id).unwrap();
    let std_res = calculate_tax_preview(&db, bid, std_pid, 10_000, "GBP").unwrap();
    assert_eq!(std_res.taxable_minor, 10_000);
    assert_eq!(std_res.total_tax_minor, 2_000);
    assert_eq!(std_res.total_minor, 12_000);

    // Standard-rated VAT-inclusive (20% on £120.00 gross)
    let std_inc = create_tax_profile(
        &mut db,
        bid,
        "EU",
        "UK Standard VAT 20% Inclusive (Test)",
        true,
        false,
        false,
        &[TaxComponentInput {
            code: "VAT".to_owned(),
            label: "Standard VAT".to_owned(),
            rate_bps: 2_000,
            jurisdiction: Some("GB".to_owned()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    let std_inc_pid = EntityId::parse_str(&std_inc.id).unwrap();
    let inc_res = calculate_tax_preview(&db, bid, std_inc_pid, 12_000, "GBP").unwrap();
    assert_eq!(inc_res.taxable_minor, 10_000);
    assert_eq!(inc_res.total_tax_minor, 2_000);
    assert_eq!(inc_res.total_minor, 12_000);

    // Reduced-rated test VAT (5% exclusive on £99.99 -> £5.00 rounded)
    let red_prof = create_tax_profile(
        &mut db,
        bid,
        "EU",
        "UK Reduced VAT 5% (Test)",
        false,
        false,
        false,
        &[TaxComponentInput {
            code: "VAT".to_owned(),
            label: "Reduced VAT".to_owned(),
            rate_bps: 500,
            jurisdiction: Some("GB".to_owned()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    let red_pid = EntityId::parse_str(&red_prof.id).unwrap();
    let red_res = calculate_tax_preview(&db, bid, red_pid, 9_999, "GBP").unwrap();
    assert_eq!(red_res.total_tax_minor, 500);
    assert_eq!(red_res.total_minor, 10_499);

    // Zero-rated test VAT (0% exclusive)
    let zero_prof = create_tax_profile(
        &mut db,
        bid,
        "EU",
        "UK Zero-Rated VAT 0% (Test)",
        false,
        false,
        false,
        &[TaxComponentInput {
            code: "VAT".to_owned(),
            label: "Zero-Rated VAT".to_owned(),
            rate_bps: 0,
            jurisdiction: Some("GB".to_owned()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    let zero_pid = EntityId::parse_str(&zero_prof.id).unwrap();
    let zero_res = calculate_tax_preview(&db, bid, zero_pid, 15_000, "GBP").unwrap();
    assert_eq!(zero_res.total_tax_minor, 0);
    assert_eq!(zero_res.total_minor, 15_000);
}
