//! Batch 06 Gap Closure E2E Tests:
//! Supplier -> Draft PO -> Draft Edit -> Partial GRN -> Second GRN -> Supplier Invoice
//! (3-Way Match & duplicate rejection) -> Partial Payment -> Final Payment ->
//! Multi-Invoice Allocation -> Payment Reversal -> Purchase Return -> Payables & Integrity.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    CreateProductInput, Database, PoLineInput, SupplierAllocationInput, allocate_supplier_payment,
    create_product, create_purchase_invoice, create_purchase_order, create_purchase_return,
    create_supplier, ensure_default_business, ensure_default_warehouse, list_grn_items,
    list_po_items, list_purchase_invoices, list_purchase_orders, list_supplier_payables,
    list_supplier_payment_allocations, list_supplier_payments, list_units, list_warehouses,
    receive_po_goods_to_warehouse, record_supplier_payment, reverse_supplier_payment,
    run_migrations, transition_purchase_order_status, update_draft_purchase_order_lines,
};

fn setup_product(db: &mut Database, biz_id: EntityId, sku: &str, name: &str) -> EntityId {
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
            name,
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
    .id
}

#[test]
fn batch06_full_purchase_to_supplier_payment_e2e_and_integrity() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Batch 06 E2E Store", "USD", "UTC").unwrap();
    ensure_default_warehouse(&mut db, biz.id).unwrap();
    let wh_id = EntityId::parse_str(&list_warehouses(&db, biz.id).unwrap()[0].id).unwrap();

    // 1. Suppliers + products
    let sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-B6"),
        "Apex Wholesale",
        Some("Sam"),
        Some("555-0100"),
        Some("ap@apex.test"),
    )
    .unwrap();
    let other_sup = create_supplier(
        &mut db,
        biz.id,
        Some("SUP-OTH"),
        "Other Vendor",
        None,
        None,
        None,
    )
    .unwrap();
    let p1 = setup_product(&mut db, biz.id, "B6-1", "Widget A");
    let p2 = setup_product(&mut db, biz.id, "B6-2", "Widget B");
    let p3 = setup_product(&mut db, biz.id, "B6-3", "Widget C");

    // 2. Create PO with 3 lines
    let (po_id, _, init_total) = create_purchase_order(
        &mut db,
        biz.id,
        sup.id,
        "USD",
        0,
        Some("Initial PO"),
        &[
            PoLineInput {
                product_id: p1,
                ordered_scaled: 100_000, // 10
                unit_cost_minor: 1_000,  // $10
                discount_bps: 0,
                tax_rate_bps: 0,
            },
            PoLineInput {
                product_id: p2,
                ordered_scaled: 50_000, // 5
                unit_cost_minor: 2_000, // $20
                discount_bps: 0,
                tax_rate_bps: 0,
            },
            PoLineInput {
                product_id: p3,
                ordered_scaled: 20_000, // 2
                unit_cost_minor: 5_000, // $50
                discount_bps: 0,
                tax_rate_bps: 0,
            },
        ],
    )
    .unwrap();
    assert_eq!(init_total, 30_000); // $100 + $100 + $100 = $300

    // 3. Draft PO editing: change p1 qty, drop p3, keep p2 -> $120 + $100 = $220
    let edited_total = update_draft_purchase_order_lines(
        &mut db,
        biz.id,
        po_id,
        0,
        Some("Edited PO"),
        &[
            PoLineInput {
                product_id: p1,
                ordered_scaled: 120_000, // 12 * $10 = $120
                unit_cost_minor: 1_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
            PoLineInput {
                product_id: p2,
                ordered_scaled: 50_000, // 5 * $20 = $100
                unit_cost_minor: 2_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            },
        ],
    )
    .unwrap();
    assert_eq!(edited_total, 22_000);
    let po_items = list_po_items(&db, biz.id, po_id).unwrap();
    assert_eq!(po_items.len(), 2);

    // 4. Send PO -> editing sent PO MUST be rejected
    transition_purchase_order_status(&mut db, biz.id, po_id, "SENT").unwrap();
    assert!(
        update_draft_purchase_order_lines(
            &mut db,
            biz.id,
            po_id,
            0,
            None,
            &[PoLineInput {
                product_id: p1,
                ordered_scaled: 10_000,
                unit_cost_minor: 1_000,
                discount_bps: 0,
                tax_rate_bps: 0,
            }],
        )
        .is_err()
    );

    // 5. Partial GRN #1 (receive 4 of p1, 2 of p2)
    let item1 = po_items.iter().find(|i| i.product_id == p1).unwrap();
    let item2 = po_items.iter().find(|i| i.product_id == p2).unwrap();
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po_id,
        item1.id,
        p1,
        40_000,
        0,
        1_000,
        Some("GRN-PART-1"),
        Some("b6-grn-1a"),
        Some(wh_id),
    )
    .unwrap();
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po_id,
        item2.id,
        p2,
        20_000,
        0,
        2_000,
        Some("GRN-PART-1"),
        Some("b6-grn-1b"),
        Some(wh_id),
    )
    .unwrap();

    // Duplicate over-receipt rejected
    assert!(
        receive_po_goods_to_warehouse(
            &mut db,
            biz.id,
            po_id,
            item1.id,
            p1,
            90_000, // remaining is 80_000
            0,
            1_000,
            Some("GRN-BAD"),
            Some("b6-grn-over"),
            Some(wh_id),
        )
        .is_err()
    );

    // 6. Second GRN #2 (receive remaining 8 of p1, 3 of p2)
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po_id,
        item1.id,
        p1,
        80_000,
        0,
        1_000,
        Some("GRN-PART-2"),
        Some("b6-grn-2a"),
        Some(wh_id),
    )
    .unwrap();
    receive_po_goods_to_warehouse(
        &mut db,
        biz.id,
        po_id,
        item2.id,
        p2,
        30_000,
        0,
        2_000,
        Some("GRN-PART-2"),
        Some("b6-grn-2b"),
        Some(wh_id),
    )
    .unwrap();

    let pos = list_purchase_orders(&db, biz.id).unwrap();
    assert_eq!(pos[0].status, "COMPLETED");

    // 7. Supplier Invoice (exact match) + duplicate rejection
    let inv1 = create_purchase_invoice(
        &mut db,
        biz.id,
        sup.id,
        Some(po_id),
        "APEX-INV-001",
        "USD",
        22_000,
        0,
    )
    .unwrap();
    assert_eq!(inv1.match_status, "MATCHED");
    assert!(
        create_purchase_invoice(
            &mut db,
            biz.id,
            sup.id,
            Some(po_id),
            "APEX-INV-001",
            "USD",
            22_000,
            0,
        )
        .is_err()
    );

    // Extra invoices for multi-invoice allocation & wrong-supplier guard
    let inv2 = create_purchase_invoice(
        &mut db,
        biz.id,
        sup.id,
        None,
        "APEX-INV-002",
        "USD",
        10_000,
        0,
    )
    .unwrap();
    let other_inv = create_purchase_invoice(
        &mut db,
        biz.id,
        other_sup.id,
        None,
        "OTH-INV-001",
        "USD",
        5_000,
        0,
    )
    .unwrap();

    // 8. Negative / zero / wrong-supplier / overpayment guards
    assert!(
        record_supplier_payment(
            &mut db,
            biz.id,
            sup.id,
            None,
            "CASH",
            "USD",
            0,
            None,
            None,
            None,
            &[]
        )
        .is_err()
    );
    assert!(
        record_supplier_payment(
            &mut db,
            biz.id,
            sup.id,
            None,
            "CASH",
            "USD",
            5_000,
            None,
            None,
            None,
            &[SupplierAllocationInput {
                purchase_invoice_id: other_inv.id,
                amount_minor: 5_000
            }]
        )
        .is_err()
    );
    assert!(
        record_supplier_payment(
            &mut db,
            biz.id,
            sup.id,
            None,
            "BANK_TRANSFER",
            "USD",
            25_000,
            None,
            None,
            None,
            &[SupplierAllocationInput {
                purchase_invoice_id: inv1.id,
                amount_minor: 25_000
            }]
        )
        .is_err()
    );

    // 9. Partial payment on inv1 ($100 of $220) + idempotent retry
    let (pay1_id, _) = record_supplier_payment(
        &mut db,
        biz.id,
        sup.id,
        None,
        "BANK_TRANSFER",
        "USD",
        10_000,
        Some("WIRE-1"),
        Some("First instalment"),
        Some("b6-pay-1"),
        &[SupplierAllocationInput {
            purchase_invoice_id: inv1.id,
            amount_minor: 10_000,
        }],
    )
    .unwrap();
    let (pay1_retry, _) = record_supplier_payment(
        &mut db,
        biz.id,
        sup.id,
        None,
        "BANK_TRANSFER",
        "USD",
        10_000,
        Some("WIRE-1"),
        Some("First instalment"),
        Some("b6-pay-1"),
        &[],
    )
    .unwrap();
    assert_eq!(pay1_id, pay1_retry);

    let inv1_after = list_purchase_invoices(&db, biz.id)
        .unwrap()
        .into_iter()
        .find(|i| i.id == inv1.id)
        .unwrap();
    assert_eq!(inv1_after.status, "PARTIALLY_PAID");
    assert_eq!(inv1_after.paid_minor, 10_000);

    // 10. Multi-invoice payment ($200: $120 completes inv1, $50 partial on inv2, $30 unallocated)
    let (pay2_id, _) = record_supplier_payment(
        &mut db,
        biz.id,
        sup.id,
        None,
        "UPI",
        "USD",
        20_000,
        Some("UPI-2"),
        None,
        Some("b6-pay-2"),
        &[
            SupplierAllocationInput {
                purchase_invoice_id: inv1.id,
                amount_minor: 12_000,
            },
            SupplierAllocationInput {
                purchase_invoice_id: inv2.id,
                amount_minor: 5_000,
            },
        ],
    )
    .unwrap();

    // Allocate the remaining $30 unallocated balance to inv2
    let new_alloc = allocate_supplier_payment(
        &mut db,
        biz.id,
        pay2_id,
        &[SupplierAllocationInput {
            purchase_invoice_id: inv2.id,
            amount_minor: 3_000,
        }],
    )
    .unwrap();
    assert_eq!(new_alloc, 20_000);

    // Payables check: total invoiced $320, paid $300, outstanding $20, unallocated $0
    let payables = list_supplier_payables(&db, biz.id).unwrap();
    let sup_ap = payables.iter().find(|p| p.supplier_id == sup.id).unwrap();
    assert_eq!(sup_ap.total_invoiced_minor, 32_000);
    assert_eq!(sup_ap.total_paid_minor, 30_000);
    assert_eq!(sup_ap.outstanding_minor, 2_000);
    assert_eq!(sup_ap.unallocated_payments_minor, 0);

    // 11. Reverse pay2 -> inv1 back to PARTIALLY_PAID ($100), inv2 back to APPROVED ($0)
    reverse_supplier_payment(&mut db, biz.id, pay2_id, "Bank cheque bounced").unwrap();
    // Double reversal rejected
    assert!(reverse_supplier_payment(&mut db, biz.id, pay2_id, "Again").is_err());

    let inv1_rev = list_purchase_invoices(&db, biz.id)
        .unwrap()
        .into_iter()
        .find(|i| i.id == inv1.id)
        .unwrap();
    assert_eq!(inv1_rev.status, "PARTIALLY_PAID");
    assert_eq!(inv1_rev.paid_minor, 10_000);

    let inv2_rev = list_purchase_invoices(&db, biz.id)
        .unwrap()
        .into_iter()
        .find(|i| i.id == inv2.id)
        .unwrap();
    assert_eq!(inv2_rev.status, "APPROVED");
    assert_eq!(inv2_rev.paid_minor, 0);

    let payments = list_supplier_payments(&db, biz.id, Some(sup.id)).unwrap();
    assert_eq!(payments.len(), 2);
    let allocs = list_supplier_payment_allocations(&db, biz.id, Some(pay2_id), None).unwrap();
    assert_eq!(allocs.len(), 3);
    assert!(allocs.iter().all(|a| a.status == "REVERSED"));

    // 12. Partial purchase return on first GRN item
    let grn_item = list_grn_items(&db, biz.id)
        .unwrap()
        .into_iter()
        .find(|g| g.product_id == p1)
        .unwrap();
    create_purchase_return(
        &mut db,
        biz.id,
        grn_item.grn_item_id,
        10_000, // 1 unit
        1_000,
        "Damaged in transit",
        Some("b6-pret-1"),
    )
    .unwrap();

    // 13. SQLite integrity & foreign keys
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
