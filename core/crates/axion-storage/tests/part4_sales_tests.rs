//! Part 4 integration tests: Sales & Billing analytics, multi-product order detail,
//! partial/full payments, overpayment rejection, and immutable payment history.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::{EntityId, UtcTimestamp};
use axion_storage::{
    CreateProductInput, Database, PoLineInput, create_customer, create_product, create_sales_order,
    ensure_default_business, get_sales_analytics_summary, get_sales_order_detail,
    issue_sales_invoice, list_sales_invoice_payments, list_sales_invoices, list_units,
    record_sales_invoice_payment, run_migrations,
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
            sale_price_minor: 2_500,
            tax_rate_bps: 0,
            reorder_level_scaled: 10_000,
        },
    )
    .unwrap()
    .id
}

#[test]
fn part4_sales_order_detail_payments_overpayment_guard_and_analytics() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Part 4 Sales Store", "USD", "UTC").unwrap();

    let prod_a = setup_product(&mut db, biz.id, "P4-A");
    let prod_b = setup_product(&mut db, biz.id, "P4-B");
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-P4"),
        "BUSINESS",
        "Retail Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // 1. Multi-product sales order (2 * $10.00 + 1 * $20.00 = $40.00 subtotal, 0 tax/disc)
    let (so_id, _, total_minor) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[
            PoLineInput {
                product_id: prod_a,
                ordered_scaled: 20_000,
                unit_cost_minor: 1_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
            PoLineInput {
                product_id: prod_b,
                ordered_scaled: 10_000,
                unit_cost_minor: 2_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
        ],
    )
    .unwrap();
    assert_eq!(total_minor, 4_000);

    let detail = get_sales_order_detail(&db, biz.id, so_id).unwrap();
    assert_eq!(detail.lines.len(), 2);
    assert_eq!(detail.customer_name, "Retail Buyer");
    assert_eq!(detail.total_minor, 4_000);

    // 2. Issue invoice
    issue_sales_invoice(&mut db, biz.id, Some(cust.id), Some(so_id), "USD", 4_000, 0).unwrap();
    let inv = list_sales_invoices(&db, biz.id).unwrap()[0].clone();
    assert_eq!(inv.status, "ISSUED");

    // 3. Partial payment ($15.00)
    let st1 = record_sales_invoice_payment(
        &mut db,
        biz.id,
        inv.id,
        "CASH",
        "USD",
        1_500,
        Some("RCPT-1"),
        Some("p4-pay-1"),
    )
    .unwrap();
    assert_eq!(st1, "PARTIALLY_PAID");

    // 4. Overpayment ($30.00 > $25.00 due) must be rejected.
    assert!(
        record_sales_invoice_payment(
            &mut db,
            biz.id,
            inv.id,
            "CARD",
            "USD",
            3_000,
            Some("RCPT-BAD"),
            Some("p4-pay-bad"),
        )
        .is_err()
    );

    // 5. Final payment ($25.00) -> PAID
    let st2 = record_sales_invoice_payment(
        &mut db,
        biz.id,
        inv.id,
        "BANK_TRANSFER",
        "USD",
        2_500,
        Some("TXN-2"),
        Some("p4-pay-2"),
    )
    .unwrap();
    assert_eq!(st2, "PAID");

    // 6. Payment history lists both immutable payments.
    let history = list_sales_invoice_payments(&db, biz.id, inv.id).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history.iter().map(|p| p.amount_minor).sum::<i64>(), 4_000);

    // 7. Live sales analytics matches real database records.
    let now = UtcTimestamp::now().epoch_millis();
    let kpis = get_sales_analytics_summary(&db, biz.id, now - 60_000, now + 60_000).unwrap();
    assert_eq!(kpis.today_sales_minor, 4_000);
    assert_eq!(kpis.today_invoice_count, 1);
    assert_eq!(kpis.total_invoiced_minor, 4_000);
    assert_eq!(kpis.total_collected_minor, 4_000);
    assert_eq!(kpis.total_outstanding_minor, 0);
    assert_eq!(kpis.paid_invoice_count, 1);
    assert_eq!(kpis.unpaid_invoice_count, 0);
    assert_eq!(kpis.total_orders_count, 1);

    // 8. Batch 03: issue_sales_invoice stores its OWN immutable snapshot rows in `sales_invoice_items`.
    let snap_count: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM sales_invoice_items WHERE invoice_id = ?1",
            [inv.id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(snap_count, 2);

    let inv_doc = axion_storage::get_sales_invoice_document(&db, biz.id, inv.id).unwrap();
    assert_eq!(inv_doc.doc_number, inv.doc_number);
    assert_eq!(inv_doc.items.len(), 2);
    assert_eq!(inv_doc.total_minor, 4_000);
    assert_eq!(inv_doc.paid_minor, 4_000);
    assert_eq!(inv_doc.customer_name.as_deref(), Some("Retail Buyer"));
    let orig_name = inv_doc.items[0].product_name.clone();
    let orig_price = inv_doc.items[0].unit_price_minor;

    // 9. Mutating the source sales_order_items / product name AFTER issuance MUST NOT alter the invoice snapshot.
    db.with_write_tx(|tx| {
        tx.execute("UPDATE products SET name = 'MUTATED PRODUCT NAME'", [])?;
        tx.execute("UPDATE sales_order_items SET unit_price_minor = 999999", [])?;
        Ok(())
    })
    .unwrap();
    let reprinted = axion_storage::get_sales_invoice_document(&db, biz.id, inv.id).unwrap();
    assert_eq!(reprinted.items[0].product_name, orig_name);
    assert_eq!(reprinted.items[0].unit_price_minor, orig_price);

    // 10. Batch 03.1 Enterprise Sales Insights, Top Products, Top Customers, Payment Breakdown.
    let insights =
        axion_storage::get_enterprise_sales_insights(&db, biz.id, 0, now + 60_000).unwrap();
    assert_eq!(insights.invoice_count, 1);
    assert_eq!(insights.total_invoiced_minor, 4_000);
    assert_eq!(insights.average_order_value_minor, 4_000);
    assert_eq!(insights.net_sales_minor, 4_000);
    assert_eq!(insights.top_products.len(), 2);
    assert_eq!(insights.top_customers.len(), 1);
    assert_eq!(insights.top_customers[0].customer_name, "Retail Buyer");
    assert_eq!(insights.payment_methods.len(), 2);
    assert_eq!(
        insights
            .payment_methods
            .iter()
            .map(|m| m.total_minor)
            .sum::<i64>(),
        4_000
    );
}

#[test]
fn batch05_issue_invoice_inherits_so_customer_and_preserves_walk_in() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Batch 05 Sales Store", "USD", "UTC").unwrap();

    let prod = setup_product(&mut db, biz.id, "B5-ITEM");
    let cust = create_customer(
        &mut db,
        biz.id,
        Some("CUS-B5"),
        "BUSINESS",
        "Inherited Buyer",
        None,
        None,
        0,
    )
    .unwrap();

    // Sales order with customer + 10% discount + 10% tax
    let (so_cust, _, total_cust) = create_sales_order(
        &mut db,
        biz.id,
        Some(cust.id),
        "USD",
        0,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 20_000, // 2 units
            unit_cost_minor: 1_000, // $10.00 each -> $20.00
            discount_bps: 1_000,    // 10% discount -> $2.00 off -> $18.00
            tax_rate_bps: 1_000,    // 10% tax -> $1.80 -> $19.80
        }],
    )
    .unwrap();
    assert_eq!(total_cust, 1_980);

    // Caller passes customer_id = None (matching WPF UI flow); invoice MUST inherit SO customer.
    let (inv_cust_id, _) =
        issue_sales_invoice(&mut db, biz.id, None, Some(so_cust), "USD", total_cust, 0).unwrap();
    let inv_cust_doc = axion_storage::get_sales_invoice_document(&db, biz.id, inv_cust_id).unwrap();
    assert_eq!(
        inv_cust_doc.customer_name.as_deref(),
        Some("Inherited Buyer")
    );
    assert_eq!(inv_cust_doc.discount_minor, 200);
    assert_eq!(inv_cust_doc.tax_minor, 180);
    assert_eq!(inv_cust_doc.total_minor, 1_980);

    // Walk-in sales order (customer_id = None) MUST remain Walk-in (None) on invoice.
    let (so_walkin, _, total_walkin) = create_sales_order(
        &mut db,
        biz.id,
        None,
        "USD",
        0,
        &[PoLineInput {
            product_id: prod,
            ordered_scaled: 10_000,
            unit_cost_minor: 1_000,
            discount_bps: 0,
            tax_rate_bps: 0,
        }],
    )
    .unwrap();
    let (inv_walkin_id, _) = issue_sales_invoice(
        &mut db,
        biz.id,
        None,
        Some(so_walkin),
        "USD",
        total_walkin,
        0,
    )
    .unwrap();
    let inv_walkin_doc =
        axion_storage::get_sales_invoice_document(&db, biz.id, inv_walkin_id).unwrap();
    assert_eq!(inv_walkin_doc.customer_name, None);
    assert_eq!(inv_walkin_doc.total_minor, 1_000);
}
