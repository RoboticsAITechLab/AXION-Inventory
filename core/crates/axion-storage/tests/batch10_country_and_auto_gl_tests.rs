//! Integration tests for Batch 10 country identity (v19) and `auto_post_gl` settings.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_storage::migrations::current_schema_version;
use axion_storage::{
    Database, DatabaseConfig, TaxComponentInput, create_tax_profile,
    create_tax_profile_with_country, ensure_default_business, get_auto_post_gl, list_tax_profiles,
    run_migrations, set_auto_post_gl,
};

fn open_temp_db() -> (Database, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axion.db");
    let mut db = Database::open(&path, DatabaseConfig::default()).unwrap();
    run_migrations(&mut db).unwrap();
    (db, dir)
}

#[test]
fn country_identity_supports_gb_de_in_us_ca_and_preserves_legacy_eu_custom() {
    let (mut db, _dir) = open_temp_db();
    assert_eq!(current_schema_version(&db).unwrap(), 20);
    let biz = ensure_default_business(&mut db, "Batch10 Test", "USD", "UTC").unwrap();

    // Explicit ISO country codes distinct from legacy region_code
    let gb = create_tax_profile_with_country(
        &mut db,
        biz.id,
        "CUSTOM",
        Some("GB"),
        "UK Standard VAT 20%",
        false,
        false,
        false,
        &[TaxComponentInput {
            code: "VAT".into(),
            label: "Standard VAT".into(),
            rate_bps: 2000,
            jurisdiction: Some("GB".into()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    assert_eq!(gb.country_code.as_deref(), Some("GB"));
    assert_eq!(gb.region_code, "CUSTOM");

    let de = create_tax_profile_with_country(
        &mut db,
        biz.id,
        "EU",
        Some("DE"),
        "Germany MwSt 19%",
        true,
        false,
        false,
        &[TaxComponentInput {
            code: "VAT".into(),
            label: "MwSt".into(),
            rate_bps: 1900,
            jurisdiction: Some("DE".into()),
            hsn_sac_code: None,
        }],
    )
    .unwrap();
    assert_eq!(de.country_code.as_deref(), Some("DE"));
    assert_eq!(de.region_code, "EU");

    // Legacy EU & CUSTOM without country_code remain NULL (never fabricated)
    let legacy_eu = create_tax_profile(
        &mut db,
        biz.id,
        "EU",
        "Legacy EU Profile",
        false,
        false,
        false,
        &[],
    )
    .unwrap();
    assert_eq!(legacy_eu.country_code, None);

    // Single-country legacy region backfills automatically
    let legacy_in = create_tax_profile(
        &mut db,
        biz.id,
        "IN",
        "Legacy IN Profile",
        false,
        false,
        false,
        &[],
    )
    .unwrap();
    assert_eq!(legacy_in.country_code.as_deref(), Some("IN"));

    // Invalid ISO country code rejected
    assert!(
        create_tax_profile_with_country(
            &mut db,
            biz.id,
            "CUSTOM",
            Some("ZZ"),
            "Bad",
            false,
            false,
            false,
            &[]
        )
        .is_err()
    );
    assert!(
        create_tax_profile_with_country(
            &mut db,
            biz.id,
            "CUSTOM",
            Some("123"),
            "Bad2",
            false,
            false,
            false,
            &[]
        )
        .is_err()
    );

    let all = list_tax_profiles(&db, biz.id).unwrap();
    assert!(
        all.iter()
            .any(|p| p.id == gb.id && p.country_code.as_deref() == Some("GB"))
    );
    assert!(
        all.iter()
            .any(|p| p.id == de.id && p.country_code.as_deref() == Some("DE"))
    );
    assert!(
        all.iter()
            .any(|p| p.id == legacy_eu.id && p.country_code.is_none())
    );
    assert!(
        all.iter()
            .any(|p| p.id == legacy_in.id && p.country_code.as_deref() == Some("IN"))
    );
}

#[test]
fn auto_post_gl_defaults_true_and_persists_toggle() {
    let (mut db, _dir) = open_temp_db();
    let biz = ensure_default_business(&mut db, "Batch10 Test", "USD", "UTC").unwrap();

    assert!(get_auto_post_gl(&db, biz.id).unwrap());
    assert!(!set_auto_post_gl(&mut db, biz.id, false).unwrap());
    assert!(!get_auto_post_gl(&db, biz.id).unwrap());
    assert!(set_auto_post_gl(&mut db, biz.id, true).unwrap());
    assert!(get_auto_post_gl(&db, biz.id).unwrap());
}

#[test]
fn seeded_default_templates_populate_single_country_codes_including_ca() {
    let (mut db, _dir) = open_temp_db();
    let biz = ensure_default_business(&mut db, "Seed Test", "USD", "UTC").unwrap();
    axion_storage::ensure_default_international_config(&mut db, biz.id).unwrap();

    let profiles = list_tax_profiles(&db, biz.id).unwrap();
    let ca = profiles
        .iter()
        .find(|p| p.region_code == "CA")
        .expect("seeded CA template must exist");
    assert_eq!(ca.country_code.as_deref(), Some("CA"));

    let us = profiles
        .iter()
        .find(|p| p.region_code == "US")
        .expect("seeded US template must exist");
    assert_eq!(us.country_code.as_deref(), Some("US"));

    let ind = profiles
        .iter()
        .find(|p| p.region_code == "IN")
        .expect("seeded IN template must exist");
    assert_eq!(ind.country_code.as_deref(), Some("IN"));

    // EU / CUSTOM remain NULL (never fabricated)
    assert!(
        profiles
            .iter()
            .filter(|p| p.region_code == "EU" || p.region_code == "CUSTOM")
            .all(|p| p.country_code.is_none())
    );

    // Calling again must be idempotent and never duplicate or overwrite
    axion_storage::ensure_default_international_config(&mut db, biz.id).unwrap();
    let after = list_tax_profiles(&db, biz.id).unwrap();
    assert_eq!(profiles.len(), after.len());
}
