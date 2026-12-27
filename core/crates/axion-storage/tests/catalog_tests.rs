//! Integration tests for Phase 3 product management storage operations.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::{EntityId, UtcTimestamp};
use axion_storage::{
    CreateProductInput, Database, InventoryMovementInput, ProductQuery, ProductSortField,
    ProductStatusFilter, SortDirection, StorageError, UpdateProductInput, archive_brand,
    archive_category, archive_product, create_brand, create_category, create_product, create_unit,
    delete_product, ensure_default_business, get_product, list_brands, list_categories,
    list_products, list_units, record_opening_stock, restore_category, restore_product,
    run_migrations, update_brand, update_category, update_product,
};
use rusqlite::params;

fn setup() -> (Database, EntityId, EntityId) {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Test Store", "INR", "Asia/Kolkata").unwrap();
    let units = list_units(&db, biz.id).unwrap();
    assert!(units.len() >= 8);
    (db, biz.id, units[0].id)
}

#[test]
fn product_crud_audit_and_barcode_leading_zeros() {
    let (mut db, bid, unit_id) = setup();
    let cat = create_category(&mut db, bid, "Grocery", None).unwrap();
    let brand = create_brand(&mut db, bid, "AxionBrand").unwrap();

    let created = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: Some(cat.id),
            brand_id: Some(brand.id),
            unit_id,
            sku: "  sug-001  ",
            barcode: Some("0008901234567"),
            name: "Refined Sugar 1kg",
            description: Some("Fine grain white sugar"),
            image_ref: Some("sugar_1kg.png"),
            currency_code: "INR",
            cost_price_minor: 4_000,
            sale_price_minor: 5_200,
            tax_rate_bps: 500,
            reorder_level_scaled: 100_000,
        },
    )
    .unwrap();

    assert_eq!(created.sku, "SUG-001");
    assert_eq!(created.barcode.as_deref(), Some("0008901234567"));
    assert_eq!(created.category_name.as_deref(), Some("Grocery"));
    assert_eq!(created.brand_name.as_deref(), Some("AxionBrand"));

    let fetched = get_product(&db, bid, created.id).unwrap().unwrap();
    assert_eq!(fetched.name, "Refined Sugar 1kg");

    // Update price & barcode -> triggers granular audit logs.
    let updated = update_product(
        &mut db,
        &UpdateProductInput {
            business_id: bid,
            product_id: created.id,
            category_id: Some(cat.id),
            brand_id: Some(brand.id),
            unit_id,
            sku: "SUG-001",
            barcode: Some("0008909999999"),
            name: "Refined Sugar Premium 1kg",
            description: Some("Updated description"),
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 4_200,
            sale_price_minor: 5_500,
            tax_rate_bps: 500,
            reorder_level_scaled: 120_000,
        },
    )
    .unwrap();
    assert_eq!(updated.version, 2);
    assert_eq!(updated.sale_price_minor, 5_500);

    // Archive product -> excluded from active filter, visible in archived filter.
    archive_product(&mut db, bid, created.id).unwrap();
    let active_page = list_products(
        &db,
        &ProductQuery {
            business_id: bid,
            search: None,
            category_id: None,
            brand_id: None,
            status: ProductStatusFilter::Active,
            sort_by: ProductSortField::Name,
            sort_dir: SortDirection::Asc,
            page: 1,
            page_size: 25,
        },
    )
    .unwrap();
    assert_eq!(active_page.total_count, 0);

    let archived_page = list_products(
        &db,
        &ProductQuery {
            business_id: bid,
            search: None,
            category_id: None,
            brand_id: None,
            status: ProductStatusFilter::Archived,
            sort_by: ProductSortField::Name,
            sort_dir: SortDirection::Asc,
            page: 1,
            page_size: 25,
        },
    )
    .unwrap();
    assert_eq!(archived_page.total_count, 1);

    // Verify granular audit events exist.
    let audit_actions: Vec<String> = {
        let mut stmt = db
            .connection()
            .prepare("SELECT action FROM audit_logs WHERE entity_id = ?1")
            .unwrap();
        stmt.query_map([created.id.as_bytes().as_slice()], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    assert!(audit_actions.contains(&"PRODUCT_CREATED".to_owned()));
    assert!(audit_actions.contains(&"PRODUCT_UPDATED".to_owned()));
    assert!(audit_actions.contains(&"PRICE_CHANGED".to_owned()));
    assert!(audit_actions.contains(&"BARCODE_CHANGED".to_owned()));
    assert!(audit_actions.contains(&"PRODUCT_ARCHIVED".to_owned()));
}

#[test]
fn duplicate_sku_and_barcode_rejected_and_multiple_null_barcodes_allowed() {
    let (mut db, bid, unit_id) = setup();
    fn make_input<'a>(
        bid: EntityId,
        unit_id: EntityId,
        sku: &'a str,
        barcode: Option<&'a str>,
    ) -> CreateProductInput<'a> {
        CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku,
            barcode,
            name: "Item",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 100,
            sale_price_minor: 200,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        }
    }

    create_product(&mut db, &make_input(bid, unit_id, "DUP-1", Some("001122"))).unwrap();
    assert!(matches!(
        create_product(&mut db, &make_input(bid, unit_id, "dup-1", None)),
        Err(StorageError::Conflict(_))
    ));
    assert!(matches!(
        create_product(&mut db, &make_input(bid, unit_id, "DUP-2", Some("001122"))),
        Err(StorageError::Conflict(_))
    ));

    // Multiple products without barcodes are permitted.
    create_product(&mut db, &make_input(bid, unit_id, "NO-BC-1", None)).unwrap();
    create_product(&mut db, &make_input(bid, unit_id, "NO-BC-2", None)).unwrap();
}

#[test]
fn category_and_brand_archive_blocked_when_referenced_and_business_isolation_enforced() {
    let (mut db, bid, unit_id) = setup();
    let cat = create_category(&mut db, bid, "Beverages", None).unwrap();
    let brand = create_brand(&mut db, bid, "BrewCo").unwrap();
    update_category(&mut db, bid, cat.id, "Cold Beverages").unwrap();
    update_brand(&mut db, bid, brand.id, "BrewCo India").unwrap();

    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: Some(cat.id),
            brand_id: Some(brand.id),
            unit_id,
            sku: "BEV-1",
            barcode: None,
            name: "Iced Tea",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 1500,
            sale_price_minor: 2500,
            tax_rate_bps: 1200,
            reorder_level_scaled: 50000,
        },
    )
    .unwrap();

    assert!(matches!(
        archive_category(&mut db, bid, cat.id),
        Err(StorageError::Conflict(_))
    ));
    assert!(matches!(
        archive_brand(&mut db, bid, brand.id),
        Err(StorageError::Conflict(_))
    ));

    // Archive product first, then category & brand can be archived safely.
    archive_product(&mut db, bid, prod.id).unwrap();
    archive_category(&mut db, bid, cat.id).unwrap();
    archive_brand(&mut db, bid, brand.id).unwrap();
    assert!(list_categories(&db, bid, false).unwrap().is_empty());
    assert!(list_brands(&db, bid, false).unwrap().is_empty());

    // Business isolation: another business cannot see or reference bid's records.
    let other_bid = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO businesses (id, name, default_currency, timezone, created_at, updated_at)
             VALUES (?1, 'Other Biz', 'INR', 'UTC', ?2, ?2)",
            params![other_bid.as_bytes().as_slice(), now],
        )?;
        Ok(())
    })
    .unwrap();
    assert!(get_product(&db, other_bid, prod.id).unwrap().is_none());

    // Custom unit creation works and prevents duplicates.
    create_unit(&mut db, bid, "dozen", "Dozen", false).unwrap();
    assert!(create_unit(&mut db, bid, "DOZEN", "Duplicate", false).is_err());
}

#[test]
fn search_filter_sort_and_pagination_work() {
    let (mut db, bid, unit_id) = setup();
    let cat_a = create_category(&mut db, bid, "AlphaCat", None).unwrap();
    let cat_b = create_category(&mut db, bid, "BetaCat", None).unwrap();

    for i in 1..=15 {
        let cid = if i % 2 == 0 { cat_a.id } else { cat_b.id };
        create_product(
            &mut db,
            &CreateProductInput {
                business_id: bid,
                category_id: Some(cid),
                brand_id: None,
                unit_id,
                sku: &format!("ITEM-{i:03}"),
                barcode: Some(&format!("0000{i:04}")),
                name: &format!("Product {i:02}"),
                description: None,
                image_ref: None,
                currency_code: "INR",
                cost_price_minor: i * 100,
                sale_price_minor: i * 200,
                tax_rate_bps: 0,
                reorder_level_scaled: 0,
            },
        )
        .unwrap();
    }

    let page1 = list_products(
        &db,
        &ProductQuery {
            business_id: bid,
            search: None,
            category_id: Some(cat_a.id),
            brand_id: None,
            status: ProductStatusFilter::Active,
            sort_by: ProductSortField::SalePrice,
            sort_dir: SortDirection::Desc,
            page: 1,
            page_size: 3,
        },
    )
    .unwrap();
    assert_eq!(page1.total_count, 7);
    assert_eq!(page1.items.len(), 3);
    assert!(page1.items[0].sale_price_minor > page1.items[1].sale_price_minor);

    let by_barcode = list_products(
        &db,
        &ProductQuery {
            business_id: bid,
            search: Some("00000012"),
            category_id: None,
            brand_id: None,
            status: ProductStatusFilter::Active,
            sort_by: ProductSortField::Name,
            sort_dir: SortDirection::Asc,
            page: 1,
            page_size: 10,
        },
    )
    .unwrap();
    assert_eq!(by_barcode.total_count, 1);
    assert_eq!(by_barcode.items[0].sku, "ITEM-012");
}

#[test]
fn restore_product_preserves_fields_and_blocks_conflicts() {
    let (mut db, bid, unit_id) = setup();
    let original = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "RES-001",
            barcode: Some("009876543210"),
            name: "Restorable Tea",
            description: Some("Premium Assam"),
            image_ref: Some("tea.png"),
            currency_code: "INR",
            cost_price_minor: 5000,
            sale_price_minor: 9500,
            tax_rate_bps: 500,
            reorder_level_scaled: 20_000,
        },
    )
    .unwrap();

    archive_product(&mut db, bid, original.id).unwrap();
    let archived = list_products(
        &db,
        &ProductQuery {
            business_id: bid,
            search: Some("RES-001"),
            category_id: None,
            brand_id: None,
            status: ProductStatusFilter::Archived,
            sort_by: ProductSortField::Name,
            sort_dir: SortDirection::Asc,
            page: 1,
            page_size: 10,
        },
    )
    .unwrap();
    assert_eq!(archived.total_count, 1);

    let restored = restore_product(&mut db, bid, original.id).unwrap();
    assert!(restored.is_active);
    assert!(restored.deleted_at.is_none());
    assert_eq!(restored.sku, "RES-001");
    assert_eq!(restored.barcode.as_deref(), Some("009876543210"));
    assert_eq!(restored.sale_price_minor, 9500);
    assert_eq!(restored.cost_price_minor, 5000);
    assert_eq!(restored.tax_rate_bps, 500);
    assert_eq!(restored.image_ref.as_deref(), Some("tea.png"));

    // Barcode conflict on restore must be rejected.
    archive_product(&mut db, bid, original.id).unwrap();
    let _other = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "OTHER-002",
            barcode: Some("009876543210"),
            name: "Conflicting Product",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 1000,
            sale_price_minor: 2000,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        },
    )
    .unwrap();
    let err = restore_product(&mut db, bid, original.id).unwrap_err();
    assert!(matches!(err, StorageError::Conflict(_)));
    assert!(err.to_string().contains("barcode"));
}

#[test]
fn safe_delete_product_allows_unused_and_blocks_referenced() {
    let (mut db, bid, unit_id) = setup();
    let unused_active = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "DEL-ACTIVE",
            barcode: None,
            name: "Unused Active",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 100,
            sale_price_minor: 200,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        },
    )
    .unwrap();
    delete_product(&mut db, bid, unused_active.id).unwrap();
    assert!(get_product(&db, bid, unused_active.id).unwrap().is_none());

    let unused_archived = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "DEL-ARCH",
            barcode: None,
            name: "Unused Archived",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 100,
            sale_price_minor: 200,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        },
    )
    .unwrap();
    archive_product(&mut db, bid, unused_archived.id).unwrap();
    delete_product(&mut db, bid, unused_archived.id).unwrap();
    assert!(get_product(&db, bid, unused_archived.id).unwrap().is_none());

    // Product with stock balance reference must be blocked from deletion.
    let referenced = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "DEL-REF",
            barcode: None,
            name: "Referenced Product",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 100,
            sale_price_minor: 200,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        },
    )
    .unwrap();
    record_opening_stock(
        &mut db,
        &InventoryMovementInput {
            business_id: bid,
            product_id: referenced.id,
            quantity_scaled: 100_000,
            reason: Some("Opening stock for delete guard test"),
            idempotency_key: Some("del-ref-opening-001"),
        },
    )
    .unwrap();
    let err = delete_product(&mut db, bid, referenced.id).unwrap_err();
    assert!(matches!(err, StorageError::Conflict(_)));
    assert!(err.to_string().contains("Archive this product instead"));
    assert!(get_product(&db, bid, referenced.id).unwrap().is_some());
}

#[test]
fn price_validation_rejects_negative_and_allows_explicit_zero() {
    let (mut db, bid, unit_id) = setup();
    let neg_cost = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "NEG-COST",
            barcode: None,
            name: "Neg Cost",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: -1,
            sale_price_minor: 100,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        },
    )
    .unwrap_err();
    assert!(
        neg_cost
            .to_string()
            .contains("Purchase cost cannot be negative.")
    );

    let neg_sale = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "NEG-SALE",
            barcode: None,
            name: "Neg Sale",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 100,
            sale_price_minor: -50,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        },
    )
    .unwrap_err();
    assert!(
        neg_sale
            .to_string()
            .contains("Selling price cannot be negative.")
    );

    // Explicit free/sample product policy: sale_price_minor == 0 is allowed.
    let free_item = create_product(
        &mut db,
        &CreateProductInput {
            business_id: bid,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "FREE-001",
            barcode: None,
            name: "Free Sample Pack",
            description: None,
            image_ref: None,
            currency_code: "INR",
            cost_price_minor: 500,
            sale_price_minor: 0,
            tax_rate_bps: 0,
            reorder_level_scaled: 0,
        },
    )
    .unwrap();
    assert_eq!(free_item.sale_price_minor, 0);
}

#[test]
fn category_full_lifecycle_create_edit_archive_restore_and_conflicts() {
    let (mut db, bid, _unit_id) = setup();
    let cat = create_category(&mut db, bid, "Snacks", None).unwrap();
    // Duplicate active category name (case-insensitive) must be rejected.
    assert!(matches!(
        create_category(&mut db, bid, "snacks", None),
        Err(StorageError::Conflict(_))
    ));
    update_category(&mut db, bid, cat.id, "Savory Snacks").unwrap();
    let active = list_categories(&db, bid, false).unwrap();
    assert_eq!(active[0].name, "Savory Snacks");

    archive_category(&mut db, bid, cat.id).unwrap();
    assert!(list_categories(&db, bid, false).unwrap().is_empty());
    assert_eq!(list_categories(&db, bid, true).unwrap().len(), 1);

    restore_category(&mut db, bid, cat.id).unwrap();
    assert_eq!(list_categories(&db, bid, false).unwrap().len(), 1);

    // Restoring when another active category uses the same name must fail.
    archive_category(&mut db, bid, cat.id).unwrap();
    let _dup = create_category(&mut db, bid, "Savory Snacks", None).unwrap();
    let err = restore_category(&mut db, bid, cat.id).unwrap_err();
    assert!(matches!(err, StorageError::Conflict(_)));
}
