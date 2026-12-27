//! Phase 2 Global Country Configuration, Currency Registry, Tax Regime Metadata,
//! Universal Tax Identifiers, Historical Immutability & Migration v17 Tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::migrations::{current_schema_version, run_migrations};
use axion_storage::{
    BusinessTaxIdentifierInput, CreateProductInput, Database, PoLineInput, create_customer,
    create_product, create_sales_order, delete_business_tax_identifier, ensure_default_business,
    ensure_default_international_config, find_country, get_business_profile, get_regional_settings,
    issue_sales_invoice, list_business_tax_identifiers, list_countries, list_currencies,
    list_sales_invoices, list_units, resolve_currency_metadata, save_business_profile,
    save_business_tax_identifier, save_regional_settings,
};

fn setup() -> (Database, EntityId) {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz =
        ensure_default_business(&mut db, "Global Test Co", "USD", "America/New_York").unwrap();
    ensure_default_international_config(&mut db, biz.id).unwrap();
    (db, biz.id)
}

#[test]
fn country_registry_lookup_and_coverage() {
    let all = list_countries();
    assert!(all.len() >= 30, "expected broad country coverage");

    let us = find_country("us").unwrap();
    assert_eq!(us.code, "US");
    assert_eq!(us.default_currency, "USD");
    assert_eq!(us.tax_regime_code, "SALES_TAX");
    assert_eq!(us.primary_tax_id_type, "EIN");
    assert_eq!(us.measurement_system, "IMPERIAL");

    let ca = find_country("CA").unwrap();
    assert_eq!(ca.default_currency, "CAD");
    assert_eq!(ca.tax_regime_code, "GST_HST_PST");
    assert!(ca.tax_id_types.iter().any(|t| t.code == "GST_HST"));
    assert!(ca.tax_id_types.iter().any(|t| t.code == "PST_QST"));

    let gb = find_country("GB").unwrap();
    assert_eq!(gb.default_currency, "GBP");
    assert_eq!(gb.tax_regime_code, "VAT");
    assert_eq!(gb.primary_tax_id_type, "VAT");

    let de = find_country("DE").unwrap();
    assert_eq!(de.default_currency, "EUR");
    assert_eq!(de.decimal_separator, ",");
    assert_eq!(de.thousands_separator, ".");

    let au = find_country("AU").unwrap();
    assert_eq!(au.default_currency, "AUD");
    assert_eq!(au.tax_regime_code, "GST");
    assert_eq!(au.primary_tax_id_type, "ABN");

    let ind = find_country("IN").unwrap();
    assert_eq!(ind.default_currency, "INR");
    assert_eq!(ind.tax_regime_code, "GST");
    assert_eq!(ind.primary_tax_id_type, "GSTIN");
    assert!(ind.tax_id_types.iter().any(|t| t.code == "PAN"));

    assert!(find_country("ZZ").is_none());
}

#[test]
fn currency_registry_supports_zero_two_and_three_decimals() {
    let list = list_currencies();
    for code in [
        "USD", "CAD", "EUR", "GBP", "INR", "AUD", "NZD", "SGD", "JPY", "CHF", "MXN", "KWD",
    ] {
        assert!(list.iter().any(|c| c.code == code), "missing {code}");
    }

    assert_eq!(resolve_currency_metadata("JPY").unwrap().2, 0);
    assert_eq!(resolve_currency_metadata("KRW").unwrap().2, 0);
    assert_eq!(resolve_currency_metadata("VND").unwrap().2, 0);

    assert_eq!(
        resolve_currency_metadata("USD").unwrap(),
        ("USD".to_owned(), "$".to_owned(), 2)
    );
    assert_eq!(
        resolve_currency_metadata("EUR").unwrap(),
        ("EUR".to_owned(), "€".to_owned(), 2)
    );
    assert_eq!(
        resolve_currency_metadata("GBP").unwrap(),
        ("GBP".to_owned(), "£".to_owned(), 2)
    );
    assert_eq!(
        resolve_currency_metadata("CAD").unwrap(),
        ("CAD".to_owned(), "CA$".to_owned(), 2)
    );
    assert_eq!(
        resolve_currency_metadata("AUD").unwrap(),
        ("AUD".to_owned(), "A$".to_owned(), 2)
    );
    assert_eq!(
        resolve_currency_metadata("INR").unwrap(),
        ("INR".to_owned(), "₹".to_owned(), 2)
    );

    assert_eq!(resolve_currency_metadata("KWD").unwrap().2, 3);
    assert_eq!(resolve_currency_metadata("BHD").unwrap().2, 3);
    assert_eq!(resolve_currency_metadata("OMR").unwrap().2, 3);

    // Unknown valid ISO 4217 code falls back to its own code, never INR
    let (code, sym, exp) = resolve_currency_metadata("XYZ").unwrap();
    assert_eq!(code, "XYZ");
    assert_eq!(sym, "XYZ");
    assert_eq!(exp, 2);
}

#[test]
fn country_selection_and_independent_currency_override() {
    let (mut db, bid) = setup();

    let saved = save_regional_settings(
        &mut db,
        bid,
        "CA",
        "USD",
        "America/Vancouver",
        "yyyy-MM-dd",
        "HH:mm",
        ".",
        ",",
        "METRIC",
    )
    .unwrap();
    assert_eq!(saved.country_code, "CA");
    assert_eq!(saved.currency_code, "USD");
    assert_eq!(saved.currency_symbol, "$");
    assert_eq!(saved.timezone, "America/Vancouver");
    assert_eq!(saved.measurement_system, "METRIC");

    let loaded = get_regional_settings(&db, bid).unwrap();
    assert_eq!(loaded.country_code, "CA");
    assert_eq!(loaded.currency_code, "USD");
    assert_eq!(loaded.minor_unit_exponent, 2);

    let de = save_regional_settings(
        &mut db,
        bid,
        "DE",
        "EUR",
        "Europe/Berlin",
        "dd.MM.yyyy",
        "HH:mm",
        ",",
        ".",
        "METRIC",
    )
    .unwrap();
    assert_eq!(de.currency_code, "EUR");
    assert_eq!(de.decimal_separator, ",");
    assert_eq!(de.thousands_separator, ".");

    let jp = save_regional_settings(
        &mut db,
        bid,
        "JP",
        "JPY",
        "Asia/Tokyo",
        "yyyy/MM/dd",
        "HH:mm",
        ".",
        ",",
        "METRIC",
    )
    .unwrap();
    assert_eq!(jp.currency_code, "JPY");
    assert_eq!(jp.minor_unit_exponent, 0);

    let kw = save_regional_settings(
        &mut db,
        bid,
        "KW",
        "KWD",
        "Asia/Kuwait",
        "dd/MM/yyyy",
        "HH:mm",
        ".",
        ",",
        "METRIC",
    )
    .unwrap();
    assert_eq!(kw.currency_code, "KWD");
    assert_eq!(kw.minor_unit_exponent, 3);
}

#[test]
fn universal_tax_identifiers_crud_and_primary_sync() {
    let (mut db, bid) = setup();

    assert!(
        save_business_tax_identifier(
            &mut db,
            bid,
            BusinessTaxIdentifierInput {
                id: None,
                identifier_type: "GSTIN".to_owned(),
                label: "GSTIN".to_owned(),
                value: "   ".to_owned(),
                jurisdiction: None,
                is_primary: true,
                is_required: false,
            }
        )
        .is_err()
    );

    let gstin = save_business_tax_identifier(
        &mut db,
        bid,
        BusinessTaxIdentifierInput {
            id: None,
            identifier_type: "gstin".to_owned(),
            label: "GSTIN".to_owned(),
            value: "27ABCDE1234F1Z5".to_owned(),
            jurisdiction: Some("MH".to_owned()),
            is_primary: true,
            is_required: true,
        },
    )
    .unwrap();
    assert_eq!(gstin.identifier_type, "GSTIN");
    assert!(gstin.is_primary);
    assert!(gstin.is_required);
    assert_eq!(
        get_business_profile(&db, bid)
            .unwrap()
            .tax_registration_id
            .as_deref(),
        Some("27ABCDE1234F1Z5")
    );

    let pan = save_business_tax_identifier(
        &mut db,
        bid,
        BusinessTaxIdentifierInput {
            id: None,
            identifier_type: "PAN".to_owned(),
            label: "PAN".to_owned(),
            value: "ABCDE1234F".to_owned(),
            jurisdiction: None,
            is_primary: false,
            is_required: false,
        },
    )
    .unwrap();

    let all = list_business_tax_identifiers(&db, bid).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].identifier_type, "GSTIN");
    assert_eq!(all[1].identifier_type, "PAN");

    let pan_id = EntityId::parse_str(&pan.id).unwrap();
    let ein = save_business_tax_identifier(
        &mut db,
        bid,
        BusinessTaxIdentifierInput {
            id: None,
            identifier_type: "EIN".to_owned(),
            label: "EIN".to_owned(),
            value: "12-3456789".to_owned(),
            jurisdiction: Some("US".to_owned()),
            is_primary: true,
            is_required: false,
        },
    )
    .unwrap();
    assert!(ein.is_primary);
    let after = list_business_tax_identifiers(&db, bid).unwrap();
    assert_eq!(after.iter().filter(|x| x.is_primary).count(), 1);
    assert_eq!(
        get_business_profile(&db, bid)
            .unwrap()
            .tax_registration_id
            .as_deref(),
        Some("12-3456789")
    );

    assert!(delete_business_tax_identifier(&mut db, bid, pan_id).unwrap());
    assert_eq!(list_business_tax_identifiers(&db, bid).unwrap().len(), 2);
}

#[test]
fn changing_country_and_currency_preserves_historical_invoices() {
    let (mut db, bid) = setup();
    let unit_id = list_units(&db, bid).unwrap()[0].id;

    let _ = save_regional_settings(
        &mut db,
        bid,
        "US",
        "USD",
        "America/New_York",
        "MM/dd/yyyy",
        "hh:mm tt",
        ".",
        ",",
        "IMPERIAL",
    )
    .unwrap();

    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "GLOB-001",
            barcode: None,
            name: "Global Widget",
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 500,
            sale_price_minor: 1_000,
            tax_rate_bps: 1_000,
            reorder_level_scaled: 0,
        },
    )
    .unwrap();

    let cust = create_customer(
        &mut db,
        bid,
        Some("CUS-US"),
        "BUSINESS",
        "Acme US",
        None,
        None,
        0,
    )
    .unwrap();

    let (so_id, _, total) = create_sales_order(
        &mut db,
        bid,
        Some(cust.id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod.id,
            ordered_scaled: 20_000,
            unit_cost_minor: 1_000,
            discount_bps: 0,
            tax_rate_bps: 1_000,
        }],
    )
    .unwrap();
    issue_sales_invoice(&mut db, bid, Some(cust.id), Some(so_id), "USD", total, 0).unwrap();

    // Switch business country & currency to IN / INR
    let _ = save_business_profile(
        &mut db,
        bid,
        "Global Co",
        None,
        Some("27ABCDE1234F1Z5"),
        None,
        None,
        None,
        None,
        "IN",
        None,
        None,
        None,
        "Asia/Kolkata",
    )
    .unwrap();
    let _ = save_regional_settings(
        &mut db,
        bid,
        "IN",
        "INR",
        "Asia/Kolkata",
        "dd/MM/yyyy",
        "HH:mm",
        ".",
        ",",
        "METRIC",
    )
    .unwrap();

    // Historical invoice remains immutable in USD with original total
    let invoices = list_sales_invoices(&db, bid).unwrap();
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].currency_code, "USD");
    assert_eq!(invoices[0].total_minor, total);

    assert_eq!(current_schema_version(&db).unwrap(), 17);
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
