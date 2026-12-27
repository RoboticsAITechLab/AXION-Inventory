//! Batch 07 Customer & CRM E2E integration tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::UtcTimestamp;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, UpdateCustomerProfileInput, archive_customer,
    create_crm_activity, create_customer, create_customer_group, create_product,
    create_sales_order, ensure_default_business, get_customer_dashboard_summary,
    get_customer_profile, issue_sales_invoice, list_crm_activities, list_customer_groups,
    list_customer_receivables, list_customer_transactions, list_units,
    record_sales_invoice_payment, restore_customer, run_migrations, update_crm_activity_status,
    update_customer_group, update_customer_profile,
};

#[test]
fn batch07_customer_crm_groups_credit_activities_and_integrity_e2e() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "CRM E2E Store", "USD", "UTC").unwrap();
    let unit_id = list_units(&db, biz.id).unwrap()[0].id;
    let prod = create_product(
        &mut db,
        &CreateProductInput {
            business_id: biz.id,
            category_id: None,
            brand_id: None,
            unit_id,
            sku: "CRM-P1",
            barcode: None,
            name: "CRM Product",
            description: None,
            image_ref: None,
            currency_code: "USD",
            cost_price_minor: 1_000,
            sale_price_minor: 2_000,
            tax_rate_bps: 0,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap()
    .id;

    // 1. Customer group creation + duplicate block + update
    let grp =
        create_customer_group(&mut db, biz.id, "Wholesale", Some("Bulk buyers"), 500).unwrap();
    assert!(create_customer_group(&mut db, biz.id, "Wholesale", None, 0).is_err());
    update_customer_group(
        &mut db,
        biz.id,
        grp.id,
        "Wholesale Gold",
        Some("VIP bulk buyers"),
        1_000,
        true,
    )
    .unwrap();
    let groups = list_customer_groups(&db, biz.id).unwrap();
    assert_eq!(groups[0].name, "Wholesale Gold");
    assert_eq!(groups[0].default_discount_bps, 1_000);

    // 2. Customer creation + extended profile update
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-CRM"),
        "BUSINESS",
        "Northwind Retail",
        Some("555-9000"),
        Some("ap@northwind.test"),
        10_000, // $100.00 credit limit
    )
    .unwrap();

    let updated = update_customer_profile(
        &mut db,
        biz.id,
        &UpdateCustomerProfileInput {
            customer_id: cust.id,
            customer_code: Some("CUS-CRM"),
            customer_type: "BUSINESS",
            name: "Northwind Retail LLC",
            phone: Some("555-9001"),
            email: Some("billing@northwind.test"),
            tax_identifier: Some("TAX-12345"),
            credit_limit_minor: 10_000,
            group_id: Some(grp.id),
            company_name: Some("Northwind Retail LLC"),
            contact_person: Some("Jordan Lee"),
            billing_address: Some("100 Market St"),
            shipping_address: Some("200 Warehouse Rd"),
            payment_terms_days: 30,
            preferred_currency: Some("USD"),
            default_discount_bps: 500,
            notes: Some("Priority customer"),
        },
    )
    .unwrap();
    assert_eq!(updated.group_name.as_deref(), Some("Wholesale Gold"));
    assert_eq!(updated.payment_terms_days, 30);
    assert_eq!(updated.contact_person.as_deref(), Some("Jordan Lee"));

    // 3. Sales order -> invoice -> partial payment -> check credit utilization & unified history
    let (so_id, _, total_minor) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 40_000, // 4 units
            unit_cost_minor: 2_250, // $22.50 each -> $90.00 total
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    assert_eq!(total_minor, 9_000);

    let (inv_id, _) =
        issue_sales_invoice(&mut db, biz.id, None, Some(so_id), "USD", total_minor, 0).unwrap();
    record_sales_invoice_payment(
        &mut db,
        biz.id,
        inv_id,
        "BANK_TRANSFER",
        "USD",
        500, // $5.00 paid -> $85.00 due -> 85% utilization -> WARNING
        Some("TXN-CRM-1"),
        Some("crm-pay-1"),
    )
    .unwrap();

    let receivables = list_customer_receivables(&db, biz.id).unwrap();
    let rec = receivables
        .iter()
        .find(|r| r.customer_id == cust.id)
        .unwrap();
    assert_eq!(rec.total_invoiced_minor, 9_000);
    assert_eq!(rec.total_paid_minor, 500);
    assert_eq!(rec.outstanding_minor, 8_500);
    assert_eq!(rec.available_credit_minor, 1_500);
    assert_eq!(rec.utilization_bps, 8_500);
    assert_eq!(rec.credit_status, "WARNING");

    let txs = list_customer_transactions(&db, biz.id, cust.id).unwrap();
    assert_eq!(txs.len(), 3); // SO + INV + PAYMENT

    // 4. CRM activities lifecycle (overdue + complete)
    let past_ms = UtcTimestamp::now().epoch_millis() - 86_400_000;
    let act = create_crm_activity(
        &mut db,
        biz.id,
        cust.id,
        "FOLLOW_UP",
        "Call regarding balance",
        Some("Confirm payment schedule"),
        Some(past_ms),
        "HIGH",
    )
    .unwrap();
    let dash1 = get_customer_dashboard_summary(&db, biz.id).unwrap();
    assert_eq!(dash1.total_customers, 1);
    assert_eq!(dash1.active_customers, 1);
    assert_eq!(dash1.total_receivables_minor, 8_500);
    assert_eq!(dash1.open_activities, 1);
    assert_eq!(dash1.overdue_activities, 1);

    update_crm_activity_status(&mut db, biz.id, act.id, "COMPLETED").unwrap();
    let done_acts = list_crm_activities(&db, biz.id, Some(cust.id), Some("COMPLETED")).unwrap();
    assert_eq!(done_acts.len(), 1);
    assert!(done_acts[0].completed_at_ms.is_some());

    // 5. Archive & Restore preserves history
    archive_customer(&mut db, biz.id, cust.id).unwrap();
    let arch = get_customer_profile(&db, biz.id, cust.id).unwrap();
    assert!(arch.is_archived);
    assert!(!arch.is_active);
    restore_customer(&mut db, biz.id, cust.id).unwrap();
    let rest = get_customer_profile(&db, biz.id, cust.id).unwrap();
    assert!(!rest.is_archived);
    assert!(rest.is_active);

    // 6. SQLite integrity & foreign key checks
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
