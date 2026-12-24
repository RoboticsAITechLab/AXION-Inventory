//! Integration tests for Part 1: Business Profile, Multi-Currency Regional Settings,
//! Extensible Tax Configuration (US, CA, EU, IN), and Cloud-Readiness Config.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_storage::{
    Database, TaxComponentInput, create_tax_profile, ensure_default_business,
    ensure_default_international_config, get_business_profile, get_cloud_configuration,
    get_regional_settings, list_tax_profiles, run_migrations, save_business_profile,
    save_cloud_configuration, save_regional_settings,
};

#[test]
fn international_profile_currency_tax_and_cloud_config_persist() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz =
        ensure_default_business(&mut db, "NorthStar Retail", "USD", "America/New_York").unwrap();
    ensure_default_international_config(&mut db, biz.id).unwrap();

    // Starter tax templates seeded for US, CA, EU, IN, and Exempt
    let templates = list_tax_profiles(&db, biz.id).unwrap();
    assert!(templates.len() >= 5);

    // Save US Business Profile
    let profile = save_business_profile(
        &mut db,
        biz.id,
        "NorthStar Supply LLC",
        Some("NorthStar Supply Limited Liability Company"),
        Some("EIN-12-3456789"),
        Some("100 Market St"),
        Some("Austin"),
        Some("TX"),
        Some("78701"),
        "US",
        Some("+1-512-555-0100"),
        Some("ops@northstar.example"),
        Some("https://northstar.example"),
        "America/Chicago",
    )
    .unwrap();
    assert_eq!(profile.country_code, "US");
    assert_eq!(profile.city.as_deref(), Some("Austin"));

    // Switch currency to CAD and verify symbol + exponent
    let cad = save_regional_settings(
        &mut db,
        biz.id,
        "CA",
        "CAD",
        "America/Toronto",
        "yyyy-MM-dd",
        "HH:mm",
        ".",
        ",",
        "METRIC",
    )
    .unwrap();
    assert_eq!(cad.currency_code, "CAD");
    assert_eq!(cad.currency_symbol, "CA$");
    assert_eq!(cad.minor_unit_exponent, 2);
    assert_eq!(
        get_business_profile(&db, biz.id).unwrap().default_currency,
        "CAD"
    );
    assert_eq!(
        get_regional_settings(&db, biz.id).unwrap().currency_code,
        "CAD"
    );

    // Create multi-component Canada HST/GST tax profile
    let custom_tax = create_tax_profile(
        &mut db,
        biz.id,
        "CA",
        "Ontario HST 13%",
        false,
        false,
        true,
        &[TaxComponentInput {
            code: "HST".to_string(),
            label: "Ontario HST".to_string(),
            rate_bps: 1300,
            jurisdiction: Some("ON".to_string()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    assert!(custom_tax.is_default);
    assert_eq!(custom_tax.components[0].rate_bps, 1300);

    // Cloud config defaults to DESKTOP_ONLY and rejects non-HTTPS URLs
    assert_eq!(
        get_cloud_configuration(&db, biz.id).unwrap().operating_mode,
        "DESKTOP_ONLY"
    );
    assert!(
        save_cloud_configuration(
            &mut db,
            biz.id,
            "CLOUD_READY",
            Some("http://bad.example"),
            None
        )
        .is_err()
    );
    let cloud = save_cloud_configuration(
        &mut db,
        biz.id,
        "CLOUD_READY",
        Some("https://sync.example.com"),
        Some("tenant-01"),
    )
    .unwrap();
    assert_eq!(cloud.operating_mode, "CLOUD_READY");
    assert_eq!(cloud.version, 2);
}
