//! Part 3 integration tests: supplier activation/deactivation, validated PO lifecycle
//! state machine, GRN price history, and real SQLite-backed purchase/supplier reports.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, SupplierProductInput, SupplierProfileInput,
    create_product, create_purchase_order, create_supplier, create_supplier_product,
    create_supplier_profile, delete_supplier_product, ensure_default_business,
    ensure_default_warehouse, get_goods_receipt_history_report, get_purchase_order_summary_report,
    get_purchase_price_history_report, get_supplier_directory_report, get_supplier_profile,
    list_po_items, list_supplier_products, list_units, list_warehouses,
    receive_po_goods_to_warehouse, run_migrations, set_supplier_active,
    transition_purchase_order_status, update_supplier_product, update_supplier_profile,
};

fn setup_product(db: &mut Database, biz_id: EntityId, sku: &str) -> EntityId {
    let unit_id = list_units(db, biz_id).unwrap()[0].id;
    create_product(
        db,
        &CreateProductInput {
            business_id: biz_id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku,
            barcode: None,
            name: sku,
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 1_000,
            sale_price_minor: 3_000,
            tax_rate_bps: 0,
            reorder_level_scaled: 20_000,
        },
    )
    .unwrap()
    .id
}

#[test]
fn part3_supplier_lifecycle_po_transitions_and_reports_work_end_to_end() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Part 3 Store", "USD", "UTC").unwrap();
    ensure_default_warehouse(&mut db, biz.id).unwrap();
    let wh_id = EntityId::parse_str(&list_warehouses(&db, biz.id).unwrap()[0].id).unwrap();

    let prod = setup_product(&mut db, biz.id, "P3-ITEM");
    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-P3"),
        "Acme Wholesale",
        Some("Alice"),
        Some("555-0100"),
        Some("alice@acme.example"),
    )
    .unwrap();

    // 1. PO #1 can be cancelled when zero goods have been received.
    let (po1_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 50_000,
            unit_cost_minor: 1_500,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    assert_eq!(
        transition_purchase_order_status(&mut db, biz.id, po1_id, "CANCELLED").unwrap(),
        "CANCELLED"
    );

    // 2. PO #2 receives partial goods -> cannot be cancelled, can be closed.
    let (po2_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 100_000,
            unit_cost_minor: 2_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let po2_item = list_po_items(&db, biz.id, po2_id).unwrap()[0].id;
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po2_id,
        po2_item,
        prod,
        40_000,
        10_000,
        2_000,
        Some("DEL-001"),
        Some("grn-p3-1"),
        Some(wh_id),
    )
    .unwrap();

    // Outstanding PO report shows PO #2 with 6 units remaining.
    let outstanding = get_purchase_order_summary_report(&db, biz.id, true).unwrap();
    assert_eq!(outstanding.len(), 1);
    assert_eq!(outstanding[0].ordered_scaled, 100_000);
    assert_eq!(outstanding[0].received_scaled, 40_000);
    assert_eq!(outstanding[0].outstanding_scaled, 60_000);

    // Partially received PO cannot be cancelled, but can be completed/closed to stop further receipts.
    assert!(transition_purchase_order_status(&mut db, biz.id, po2_id, "CANCELLED").is_err());
    assert_eq!(
        transition_purchase_order_status(&mut db, biz.id, po2_id, "COMPLETED").unwrap(),
        "COMPLETED"
    );
    // Completed PO cannot re-open to APPROVED.
    assert!(transition_purchase_order_status(&mut db, biz.id, po2_id, "APPROVED").is_err());

    // 3. Deactivate supplier preserves historical records.
    set_supplier_active(&mut db, biz.id, sup.id, false).unwrap();

    let dir = get_supplier_directory_report(&db, biz.id).unwrap();
    assert_eq!(dir.len(), 1);
    assert!(!dir[0].is_active);
    assert_eq!(dir[0].po_count, 2);

    let grn_report = get_goods_receipt_history_report(&db, biz.id).unwrap();
    assert_eq!(grn_report.len(), 1);
    assert_eq!(grn_report[0].accepted_scaled, 40_000);
    assert_eq!(grn_report[0].rejected_scaled, 10_000);

    let price_hist = get_purchase_price_history_report(&db, biz.id).unwrap();
    assert_eq!(price_hist.len(), 1);
    assert_eq!(price_hist[0].unit_cost_minor, 2_000);
    assert_eq!(price_hist[0].total_cost_minor, 8_000); // 4 units * $20.00
    assert_eq!(price_hist[0].supplier_name, "Acme Wholesale");
}

#[test]
fn extended_supplier_profile_crud_and_validation() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Profile Store", "USD", "UTC").unwrap();

    let mut input = SupplierProfileInput {
        supplier_code: Some("sup-ext".to_owned()),
        name: "Northstar Supply".to_owned(),
        legal_name: Some("Northstar Supply LLC".to_owned()),
        contact_name: Some("Jordan Lee".to_owned()),
        phone: Some("+1-555-0199".to_owned()),
        email: Some("orders@northstar.example".to_owned()),
        website: Some("https://northstar.example".to_owned()),
        tax_identifier: Some("EIN-12-3456789".to_owned()),
        billing_address: Some("100 Main St".to_owned()),
        shipping_address: Some("200 Dock Rd".to_owned()),
        city: Some("Seattle".to_owned()),
        state: Some("WA".to_owned()),
        country: Some("US".to_owned()),
        postal_code: Some("98101".to_owned()),
        payment_terms_days: 30,
        currency_code: Some("USD".to_owned()),
        credit_limit_minor: 500_000,
        lead_time_days: 7,
        notes: Some("Primary Pacific NW vendor".to_owned()),
    };

    let created = create_supplier_profile(&mut db, biz.id, &input).unwrap();
    assert_eq!(created.supplier_code.as_deref(), Some("SUP-EXT"));
    assert_eq!(
        created.website.as_deref(),
        Some("https://northstar.example")
    );
    assert_eq!(created.billing_address.as_deref(), Some("100 Main St"));
    assert_eq!(created.shipping_address.as_deref(), Some("200 Dock Rd"));
    assert_eq!(created.credit_limit_minor, 500_000);
    assert_eq!(created.lead_time_days, 7);

    // Update extended fields and verify round-trip persistence.
    input.website = Some("https://portal.northstar.example".to_owned());
    input.lead_time_days = 10;
    input.credit_limit_minor = 750_000;
    let updated = update_supplier_profile(&mut db, biz.id, created.id, &input).unwrap();
    let fetched = get_supplier_profile(&db, biz.id, updated.id).unwrap();
    assert_eq!(
        fetched.website.as_deref(),
        Some("https://portal.northstar.example")
    );
    assert_eq!(fetched.lead_time_days, 10);
    assert_eq!(fetched.credit_limit_minor, 750_000);

    // Validation guards.
    let mut bad = input.clone();
    bad.email = Some("not-an-email".to_owned());
    assert!(create_supplier_profile(&mut db, biz.id, &bad).is_err());

    let mut bad_web = input.clone();
    bad_web.website = Some("ftp://bad.example".to_owned());
    assert!(create_supplier_profile(&mut db, biz.id, &bad_web).is_err());

    let mut bad_credit = input.clone();
    bad_credit.credit_limit_minor = -1;
    assert!(create_supplier_profile(&mut db, biz.id, &bad_credit).is_err());

    let mut bad_lead = input;
    bad_lead.lead_time_days = -3;
    assert!(create_supplier_profile(&mut db, biz.id, &bad_lead).is_err());
}

#[test]
fn supplier_product_catalogue_preferred_exclusivity_and_grn_price_integrity() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Catalogue Store", "USD", "UTC").unwrap();
    ensure_default_warehouse(&mut db, biz.id).unwrap();
    let wh_id = EntityId::parse_str(&list_warehouses(&db, biz.id).unwrap()[0].id).unwrap();

    let prod = setup_product(&mut db, biz.id, "CAT-01");
    let sup_a =
        create_supplier(&mut db, biz.id, Some("SUP-A"), "Alpha Co", None, None, None).unwrap();
    let sup_b =
        create_supplier(&mut db, biz.id, Some("SUP-B"), "Beta Co", None, None, None).unwrap();

    let m_a = create_supplier_product(
        &mut db,
        biz.id,
        &SupplierProductInput {
            supplier_id: sup_a.id,
            product_id: prod,
            supplier_sku: Some("AL-99".to_owned()),
            moq_scaled: 20_000,
            lead_time_days: 5,
            currency_code: "USD".to_owned(),
            is_preferred: true,
            notes: Some("Initial preferred".to_owned()),
        },
    )
    .unwrap();
    assert!(m_a.is_preferred);
    assert_eq!(m_a.last_price_minor, 0);

    // Duplicate (business, supplier, product) mapping must fail.
    assert!(
        create_supplier_product(
            &mut db,
            biz.id,
            &SupplierProductInput {
                supplier_id: sup_a.id,
                product_id: prod,
                supplier_sku: None,
                moq_scaled: 10_000,
                lead_time_days: 2,
                currency_code: "USD".to_owned(),
                is_preferred: false,
                notes: None,
            },
        )
        .is_err()
    );

    // Setting sup_b preferred must transactionally clear is_preferred on sup_a.
    let m_b = create_supplier_product(
        &mut db,
        biz.id,
        &SupplierProductInput {
            supplier_id: sup_b.id,
            product_id: prod,
            supplier_sku: Some("BT-10".to_owned()),
            moq_scaled: 10_000,
            lead_time_days: 3,
            currency_code: "USD".to_owned(),
            is_preferred: true,
            notes: None,
        },
    )
    .unwrap();
    let all = list_supplier_products(&db, biz.id, None, None).unwrap();
    assert_eq!(all.iter().filter(|r| r.is_preferred).count(), 1);
    assert!(all.iter().find(|r| r.id == m_b.id).unwrap().is_preferred);

    // Creating a PO alone MUST NOT change last_price_minor.
    let (po_id, _, _) = create_purchase_order(
        &mut db,
        biz.id,
        sup_b.id,
        "USD",
        0,
        None,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 50_000,
            unit_cost_minor: 4_200,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let before_grn = list_supplier_products(&db, biz.id, Some(sup_b.id), None).unwrap();
    assert_eq!(before_grn[0].last_price_minor, 0);

    // Completing GRN updates last_price_minor strictly from actual received unit cost.
    let po_item = list_po_items(&db, biz.id, po_id).unwrap()[0].id;
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po_id,
        po_item,
        prod,
        50_000,
        0,
        4_200,
        None,
        Some("grn-cat-1"),
        Some(wh_id),
    )
    .unwrap();
    let after_grn = list_supplier_products(&db, biz.id, Some(sup_b.id), None).unwrap();
    assert_eq!(after_grn[0].last_price_minor, 4_200);

    // Updating editable metadata preserves last_price_minor.
    let updated_b = update_supplier_product(
        &mut db,
        biz.id,
        m_b.id,
        &SupplierProductInput {
            supplier_id: sup_b.id,
            product_id: prod,
            supplier_sku: Some("BT-10-REV".to_owned()),
            moq_scaled: 30_000,
            lead_time_days: 4,
            currency_code: "USD".to_owned(),
            is_preferred: true,
            notes: Some("Updated terms".to_owned()),
        },
    )
    .unwrap();
    assert_eq!(updated_b.last_price_minor, 4_200);
    assert_eq!(updated_b.supplier_sku.as_deref(), Some("BT-10-REV"));

    delete_supplier_product(&mut db, biz.id, m_a.id).unwrap();
    assert_eq!(
        list_supplier_products(&db, biz.id, None, None)
            .unwrap()
            .len(),
        1
    );
}
