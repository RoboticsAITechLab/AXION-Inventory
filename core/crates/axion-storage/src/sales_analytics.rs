//! Part 4 Sales & Billing analytics, payment history, and order detail queries.
//!
//! Strictly read-only, scoped by `business_id`, exact integer minor-unit math,
//! zero floating-point financial calculations.

use crate::commerce::read_id;
use crate::connection::Database;
use crate::error::StorageError;
use axion_domain::EntityId;
use rusqlite::{OptionalExtension, params};

/// Live SQLite-backed Sales & Billing KPI summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesAnalyticsSummary {
    /// Today's invoiced sales total in minor units.
    pub today_sales_minor: i64,
    /// Number of non-cancelled invoices dated today.
    pub today_invoice_count: i64,
    /// Total non-cancelled invoiced sales in minor units.
    pub total_invoiced_minor: i64,
    /// Total collected payments against non-cancelled invoices in minor units.
    pub total_collected_minor: i64,
    /// Total outstanding balance (`total - paid`) in minor units.
    pub total_outstanding_minor: i64,
    /// Count of unpaid (`ISSUED`, `OVERDUE`) invoices.
    pub unpaid_invoice_count: i64,
    /// Count of partially paid invoices.
    pub partially_paid_invoice_count: i64,
    /// Count of fully paid invoices.
    pub paid_invoice_count: i64,
    /// Total sales orders count.
    pub total_orders_count: i64,
    /// Total sales returns count.
    pub total_returns_count: i64,
    /// Total refunded amount in minor units.
    pub total_refunded_minor: i64,
}

/// Immutable customer payment row recorded against a sales invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesInvoicePaymentRow {
    /// Payment UUIDv7.
    pub id: String,
    /// Payment method (`CASH`, `CARD`, `BANK_TRANSFER`, `WALLET_UPI`, `STORE_CREDIT`).
    pub method: String,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Payment amount in minor units.
    pub amount_minor: i64,
    /// Optional external reference (receipt / transaction ID).
    pub external_ref: Option<String>,
    /// Recorded timestamp (UTC epoch milliseconds).
    pub created_at_ms: i64,
}

/// Individual line item of a sales order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesOrderDetailLine {
    /// Product UUIDv7.
    pub product_id: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Ordered quantity scaled by 10,000.
    pub ordered_scaled: i64,
    /// Already fulfilled quantity scaled by 10,000.
    pub fulfilled_scaled: i64,
    /// Unit selling price in minor units.
    pub unit_price_minor: i64,
    /// Discount in basis points (100 bps = 1%).
    pub discount_bps: i64,
    /// Tax rate in basis points (100 bps = 1%).
    pub tax_rate_bps: i64,
    /// Line tax amount in minor units.
    pub line_tax_minor: i64,
    /// Line total amount in minor units.
    pub line_total_minor: i64,
}

/// Complete sales order header and lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesOrderDetail {
    /// Sales order UUIDv7.
    pub id: String,
    /// Document number (e.g. `SO-00001`).
    pub doc_number: String,
    /// Customer name (or `Walk-in Customer`).
    pub customer_name: String,
    /// Order status.
    pub status: String,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Subtotal in minor units.
    pub subtotal_minor: i64,
    /// Total discount in minor units.
    pub discount_minor: i64,
    /// Total tax in minor units.
    pub tax_minor: i64,
    /// Shipping amount in minor units.
    pub shipping_minor: i64,
    /// Grand total in minor units.
    pub total_minor: i64,
    /// Created timestamp (UTC ms).
    pub created_at_ms: i64,
    /// Line items.
    pub lines: Vec<SalesOrderDetailLine>,
}

/// Computes live Sales & Billing KPIs from SQLite using exact integer minor units.
pub fn get_sales_analytics_summary(
    db: &Database,
    business_id: EntityId,
    today_start_ms: i64,
    today_end_ms: i64,
) -> Result<SalesAnalyticsSummary, StorageError> {
    let conn = db.connection();
    let bid = business_id.as_bytes().as_slice();

    let (today_sales_minor, today_invoice_count): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(total_minor), 0), COUNT(*)
         FROM sales_invoices
         WHERE business_id = ?1 AND status != 'CANCELLED'
           AND created_at >= ?2 AND created_at < ?3",
        params![bid, today_start_ms, today_end_ms],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let (total_invoiced_minor, total_collected_minor): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(total_minor), 0), COALESCE(SUM(paid_minor), 0)
         FROM sales_invoices
         WHERE business_id = ?1 AND status != 'CANCELLED'",
        [bid],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let unpaid_invoice_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales_invoices
         WHERE business_id = ?1 AND status IN ('ISSUED', 'OVERDUE')",
        [bid],
        |r| r.get(0),
    )?;
    let partially_paid_invoice_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales_invoices
         WHERE business_id = ?1 AND status = 'PARTIALLY_PAID'",
        [bid],
        |r| r.get(0),
    )?;
    let paid_invoice_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales_invoices
         WHERE business_id = ?1 AND status = 'PAID'",
        [bid],
        |r| r.get(0),
    )?;

    let total_orders_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales_orders WHERE business_id = ?1",
        [bid],
        |r| r.get(0),
    )?;

    let (total_returns_count, total_refunded_minor): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_return_minor), 0)
         FROM returns WHERE business_id = ?1",
        [bid],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    Ok(SalesAnalyticsSummary {
        today_sales_minor,
        today_invoice_count,
        total_invoiced_minor,
        total_collected_minor,
        total_outstanding_minor: total_invoiced_minor
            .saturating_sub(total_collected_minor)
            .max(0),
        unpaid_invoice_count,
        partially_paid_invoice_count,
        paid_invoice_count,
        total_orders_count,
        total_returns_count,
        total_refunded_minor,
    })
}

/// Lists immutable payment records for a specific sales invoice, newest first.
pub fn list_sales_invoice_payments(
    db: &Database,
    business_id: EntityId,
    invoice_id: EntityId,
) -> Result<Vec<SalesInvoicePaymentRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, method, currency_code, amount_minor, external_ref, created_at
         FROM payments
         WHERE business_id = ?1
           AND direction = 'IN'
           AND reference_type = 'SALE'
           AND reference_id = ?2
         ORDER BY created_at DESC, id DESC",
    )?;
    let rows = stmt
        .query_map(
            params![
                business_id.as_bytes().as_slice(),
                invoice_id.as_bytes().as_slice()
            ],
            |r| {
                Ok(SalesInvoicePaymentRow {
                    id: read_id(r.get(0)?)?.to_string(),
                    method: r.get(1)?,
                    currency_code: r.get(2)?,
                    amount_minor: r.get(3)?,
                    external_ref: r.get(4)?,
                    created_at_ms: r.get(5)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Fetches the complete header and per-line breakdown of a sales order.
pub fn get_sales_order_detail(
    db: &Database,
    business_id: EntityId,
    so_id: EntityId,
) -> Result<SalesOrderDetail, StorageError> {
    let header = db
        .connection()
        .query_row(
            "SELECT
                so.doc_number,
                COALESCE(c.name, 'Walk-in Customer'),
                so.status,
                so.currency_code,
                so.subtotal_minor,
                so.discount_minor,
                so.tax_minor,
                so.shipping_minor,
                so.total_minor,
                so.created_at
             FROM sales_orders so
             LEFT JOIN customers c ON c.id = so.customer_id
             WHERE so.id = ?1 AND so.business_id = ?2",
            params![
                so_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| {
            StorageError::Conflict("Sales order not found for this business.".to_owned())
        })?;

    let mut stmt = db.connection().prepare(
        "SELECT
            i.product_id, p.sku, p.name, i.ordered_scaled, i.fulfilled_scaled,
            i.unit_price_minor, i.discount_bps, i.tax_rate_bps,
            i.line_tax_minor, i.line_total_minor
         FROM sales_order_items i
         INNER JOIN products p ON p.id = i.product_id
         WHERE i.so_id = ?1
         ORDER BY p.name ASC",
    )?;
    let lines = stmt
        .query_map([so_id.as_bytes().as_slice()], |r| {
            Ok(SalesOrderDetailLine {
                product_id: read_id(r.get(0)?)?.to_string(),
                sku: r.get(1)?,
                product_name: r.get(2)?,
                ordered_scaled: r.get(3)?,
                fulfilled_scaled: r.get(4)?,
                unit_price_minor: r.get(5)?,
                discount_bps: r.get(6)?,
                tax_rate_bps: r.get(7)?,
                line_tax_minor: r.get(8)?,
                line_total_minor: r.get(9)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SalesOrderDetail {
        id: so_id.to_string(),
        doc_number: header.0,
        customer_name: header.1,
        status: header.2,
        currency_code: header.3,
        subtotal_minor: header.4,
        discount_minor: header.5,
        tax_minor: header.6,
        shipping_minor: header.7,
        total_minor: header.8,
        created_at_ms: header.9,
        lines,
    })
}

/// Single persisted line item rendered on a Sales Invoice or Purchase Order document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentLineItemRecord {
    /// Product name (snapshot on invoice or product master name on PO).
    pub product_name: String,
    /// Product SKU.
    pub sku: String,
    /// Unit code (e.g. `PCS`, `KG`).
    pub unit_code: String,
    /// Quantity scaled by 10,000.
    pub quantity_scaled: i64,
    /// Unit price / cost in minor units.
    pub unit_price_minor: i64,
    /// Discount in basis points (100 bps = 1%).
    pub discount_bps: i64,
    /// Tax rate in basis points (100 bps = 1%).
    pub tax_rate_bps: i64,
    /// Line tax amount in minor units.
    pub line_tax_minor: i64,
    /// Line total amount in minor units.
    pub line_total_minor: i64,
}

/// Complete read-only snapshot of a Sales Invoice for PDF generation, preview, and printing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesInvoiceDocumentRecord {
    /// Invoice UUIDv7.
    pub id: String,
    /// Invoice number (e.g. `INV-00001`).
    pub doc_number: String,
    /// Status (`DRAFT`, `ISSUED`, `PARTIALLY_PAID`, `PAID`, `OVERDUE`, `CANCELLED`).
    pub status: String,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Subtotal in minor units.
    pub subtotal_minor: i64,
    /// Discount total in minor units.
    pub discount_minor: i64,
    /// Tax total in minor units.
    pub tax_minor: i64,
    /// Shipping in minor units.
    pub shipping_minor: i64,
    /// Grand total in minor units.
    pub total_minor: i64,
    /// Paid total in minor units.
    pub paid_minor: i64,
    /// Invoice date (UTC ms).
    pub invoice_date_ms: i64,
    /// Optional due date (UTC ms).
    pub due_date_ms: Option<i64>,
    /// Customer name.
    pub customer_name: Option<String>,
    /// Customer address.
    pub customer_address: Option<String>,
    /// Customer phone.
    pub customer_phone: Option<String>,
    /// Customer email.
    pub customer_email: Option<String>,
    /// Customer tax registration ID.
    pub customer_tax_id: Option<String>,
    /// Notes copied from linked sales order, if any.
    pub notes: Option<String>,
    /// Line items.
    pub items: Vec<DocumentLineItemRecord>,
}

/// Complete read-only snapshot of a Purchase Order for PDF generation, preview, and printing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseOrderDocumentRecord {
    /// PO UUIDv7.
    pub id: String,
    /// PO number (e.g. `PO-00001`).
    pub doc_number: String,
    /// Status.
    pub status: String,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Subtotal in minor units.
    pub subtotal_minor: i64,
    /// Discount total in minor units.
    pub discount_minor: i64,
    /// Tax total in minor units.
    pub tax_minor: i64,
    /// Shipping in minor units.
    pub shipping_minor: i64,
    /// Grand total in minor units.
    pub total_minor: i64,
    /// Order creation date (UTC ms).
    pub order_date_ms: i64,
    /// Expected delivery date (UTC ms).
    pub expected_date_ms: Option<i64>,
    /// Supplier name.
    pub supplier_name: String,
    /// Supplier address.
    pub supplier_address: Option<String>,
    /// Supplier phone.
    pub supplier_phone: Option<String>,
    /// Supplier email.
    pub supplier_email: Option<String>,
    /// Supplier tax registration ID.
    pub supplier_tax_id: Option<String>,
    /// PO notes / delivery instructions.
    pub notes: Option<String>,
    /// Line items.
    pub items: Vec<DocumentLineItemRecord>,
}

/// Fetches a complete Sales Invoice snapshot scoped to `business_id`.
pub fn get_sales_invoice_document(
    db: &Database,
    business_id: EntityId,
    invoice_id: EntityId,
) -> Result<SalesInvoiceDocumentRecord, StorageError> {
    let conn = db.connection();
    let header = conn
        .query_row(
            "SELECT
                si.doc_number, si.status, si.currency_code,
                si.subtotal_minor, si.discount_minor, si.tax_minor, si.shipping_minor,
                si.total_minor, si.paid_minor, si.invoice_date_ms, si.due_date_ms,
                c.name, c.address, c.phone, c.email, c.tax_identifier, so.notes
             FROM sales_invoices si
             LEFT JOIN customers c ON c.id = si.customer_id
             LEFT JOIN sales_orders so ON so.id = si.so_id
             WHERE si.id = ?1 AND si.business_id = ?2",
            params![
                invoice_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, Option<i64>>(10)?,
                    r.get::<_, Option<String>>(11)?,
                    r.get::<_, Option<String>>(12)?,
                    r.get::<_, Option<String>>(13)?,
                    r.get::<_, Option<String>>(14)?,
                    r.get::<_, Option<String>>(15)?,
                    r.get::<_, Option<String>>(16)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| StorageError::NotFound("Sales invoice not found.".to_owned()))?;

    let mut stmt = conn.prepare(
        "SELECT
            i.description_snap, p.sku, u.code,
            i.quantity_scaled, i.unit_price_minor, i.discount_bps,
            i.tax_rate_bps, i.line_tax_minor, i.line_total_minor
         FROM sales_invoice_items i
         INNER JOIN products p ON p.id = i.product_id
         INNER JOIN units u ON u.id = p.unit_id
         WHERE i.invoice_id = ?1
         ORDER BY i.rowid ASC",
    )?;
    let mut items = stmt
        .query_map([invoice_id.as_bytes().as_slice()], |r| {
            Ok(DocumentLineItemRecord {
                product_name: r.get(0)?,
                sku: r.get(1)?,
                unit_code: r.get(2)?,
                quantity_scaled: r.get(3)?,
                unit_price_minor: r.get(4)?,
                discount_bps: r.get(5)?,
                tax_rate_bps: r.get(6)?,
                line_tax_minor: r.get(7)?,
                line_total_minor: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    // Existing `issue_sales_invoice` links invoices to `sales_orders` without copying
    // into `sales_invoice_items`. Fall back cleanly to the linked sales order snapshot lines
    // so both newly snapshotted and historical invoices render complete line items.
    if items.is_empty() {
        let mut so_stmt = conn.prepare(
            "SELECT
                p.name, p.sku, u.code,
                soi.ordered_scaled, soi.unit_price_minor, soi.discount_bps,
                soi.tax_rate_bps, soi.line_tax_minor, soi.line_total_minor
             FROM sales_invoices si
             INNER JOIN sales_order_items soi ON soi.so_id = si.so_id
             INNER JOIN products p ON p.id = soi.product_id
             INNER JOIN units u ON u.id = p.unit_id
             WHERE si.id = ?1 AND si.business_id = ?2
             ORDER BY soi.rowid ASC",
        )?;
        items = so_stmt
            .query_map(
                params![
                    invoice_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| {
                    Ok(DocumentLineItemRecord {
                        product_name: r.get(0)?,
                        sku: r.get(1)?,
                        unit_code: r.get(2)?,
                        quantity_scaled: r.get(3)?,
                        unit_price_minor: r.get(4)?,
                        discount_bps: r.get(5)?,
                        tax_rate_bps: r.get(6)?,
                        line_tax_minor: r.get(7)?,
                        line_total_minor: r.get(8)?,
                    })
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
    }

    Ok(SalesInvoiceDocumentRecord {
        id: invoice_id.to_string(),
        doc_number: header.0,
        status: header.1,
        currency_code: header.2,
        subtotal_minor: header.3,
        discount_minor: header.4,
        tax_minor: header.5,
        shipping_minor: header.6,
        total_minor: header.7,
        paid_minor: header.8,
        invoice_date_ms: header.9,
        due_date_ms: header.10,
        customer_name: header.11,
        customer_address: header.12,
        customer_phone: header.13,
        customer_email: header.14,
        customer_tax_id: header.15,
        notes: header.16,
        items,
    })
}

/// Fetches a complete Purchase Order snapshot scoped to `business_id`.
pub fn get_purchase_order_document(
    db: &Database,
    business_id: EntityId,
    po_id: EntityId,
) -> Result<PurchaseOrderDocumentRecord, StorageError> {
    let conn = db.connection();
    let header = conn
        .query_row(
            "SELECT
                po.doc_number, po.status, po.currency_code,
                po.subtotal_minor, po.discount_minor, po.tax_minor, po.shipping_minor,
                po.total_minor, po.created_at, po.expected_date_ms,
                s.name, s.address, s.phone, s.email, s.tax_identifier, po.notes
             FROM purchase_orders po
             INNER JOIN suppliers s ON s.id = po.supplier_id
             WHERE po.id = ?1 AND po.business_id = ?2",
            params![
                po_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, Option<i64>>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, Option<String>>(11)?,
                    r.get::<_, Option<String>>(12)?,
                    r.get::<_, Option<String>>(13)?,
                    r.get::<_, Option<String>>(14)?,
                    r.get::<_, Option<String>>(15)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| StorageError::NotFound("Purchase order not found.".to_owned()))?;

    let mut stmt = conn.prepare(
        "SELECT
            p.name, p.sku, u.code,
            i.ordered_scaled, i.unit_cost_minor, i.discount_bps,
            i.tax_rate_bps, i.line_tax_minor, i.line_total_minor
         FROM purchase_order_items i
         INNER JOIN products p ON p.id = i.product_id
         INNER JOIN units u ON u.id = p.unit_id
         WHERE i.po_id = ?1
         ORDER BY i.rowid ASC",
    )?;
    let items = stmt
        .query_map([po_id.as_bytes().as_slice()], |r| {
            Ok(DocumentLineItemRecord {
                product_name: r.get(0)?,
                sku: r.get(1)?,
                unit_code: r.get(2)?,
                quantity_scaled: r.get(3)?,
                unit_price_minor: r.get(4)?,
                discount_bps: r.get(5)?,
                tax_rate_bps: r.get(6)?,
                line_tax_minor: r.get(7)?,
                line_total_minor: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(PurchaseOrderDocumentRecord {
        id: po_id.to_string(),
        doc_number: header.0,
        status: header.1,
        currency_code: header.2,
        subtotal_minor: header.3,
        discount_minor: header.4,
        tax_minor: header.5,
        shipping_minor: header.6,
        total_minor: header.7,
        order_date_ms: header.8,
        expected_date_ms: header.9,
        supplier_name: header.10,
        supplier_address: header.11,
        supplier_phone: header.12,
        supplier_email: header.13,
        supplier_tax_id: header.14,
        notes: header.15,
        items,
    })
}

/// Sales-by-product report row (exact integer minor-unit math).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesProductReportRow {
    /// Product SKU.
    pub sku: String,
    /// Product name (snapshot from invoice line).
    pub product_name: String,
    /// Total quantity sold scaled by 10,000.
    pub qty_sold_scaled: i64,
    /// Gross line total in minor units.
    pub revenue_minor: i64,
    /// Total tax in minor units.
    pub tax_minor: i64,
    /// Number of invoices containing this product.
    pub invoice_count: i64,
}

/// Sales-by-customer report row (exact integer minor-unit math).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesCustomerReportRow {
    /// Customer name (or `Walk-in Customer`).
    pub customer_name: String,
    /// Number of invoices.
    pub invoice_count: i64,
    /// Total invoiced in minor units.
    pub total_invoiced_minor: i64,
    /// Total paid in minor units.
    pub total_paid_minor: i64,
    /// Total outstanding in minor units.
    pub outstanding_minor: i64,
}

/// Payment-method breakdown row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentMethodBreakdownRow {
    /// Payment method code.
    pub method: String,
    /// Number of payments.
    pub payment_count: i64,
    /// Total collected in minor units.
    pub total_minor: i64,
}

/// Period sales, tax, discount, and net-sales summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnterpriseSalesInsights {
    /// Gross invoiced subtotal in minor units.
    pub gross_sales_minor: i64,
    /// Total discount in minor units.
    pub total_discount_minor: i64,
    /// Total tax in minor units.
    pub total_tax_minor: i64,
    /// Total shipping in minor units.
    pub total_shipping_minor: i64,
    /// Total invoiced grand total in minor units.
    pub total_invoiced_minor: i64,
    /// Total refunded returns in minor units.
    pub total_refunded_minor: i64,
    /// Net sales (`total_invoiced - total_refunded`) in minor units.
    pub net_sales_minor: i64,
    /// Invoice count in period.
    pub invoice_count: i64,
    /// Average order value (`total_invoiced / invoice_count`) in minor units.
    pub average_order_value_minor: i64,
    /// Top products by revenue.
    pub top_products: Vec<SalesProductReportRow>,
    /// Top customers by revenue.
    pub top_customers: Vec<SalesCustomerReportRow>,
    /// Breakdown by payment method.
    pub payment_methods: Vec<PaymentMethodBreakdownRow>,
}

/// Returns sales aggregated by product for `[from_ms, to_ms]`.
pub fn get_sales_by_product_report(
    db: &Database,
    business_id: EntityId,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<SalesProductReportRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            p.sku,
            sii.description_snap,
            COALESCE(SUM(sii.quantity_scaled), 0),
            COALESCE(SUM(sii.line_total_minor), 0),
            COALESCE(SUM(sii.line_tax_minor), 0),
            COUNT(DISTINCT si.id)
         FROM sales_invoice_items sii
         INNER JOIN sales_invoices si ON si.id = sii.invoice_id
         INNER JOIN products p ON p.id = sii.product_id
         WHERE si.business_id = ?1
           AND si.status != 'CANCELLED'
           AND si.created_at >= ?2
           AND si.created_at <= ?3
         GROUP BY p.sku, sii.description_snap
         ORDER BY SUM(sii.line_total_minor) DESC",
    )?;
    let rows = stmt
        .query_map(
            params![business_id.as_bytes().as_slice(), from_ms, to_ms],
            |r| {
                Ok(SalesProductReportRow {
                    sku: r.get(0)?,
                    product_name: r.get(1)?,
                    qty_sold_scaled: r.get(2)?,
                    revenue_minor: r.get(3)?,
                    tax_minor: r.get(4)?,
                    invoice_count: r.get(5)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Returns sales aggregated by customer for `[from_ms, to_ms]`.
pub fn get_sales_by_customer_report(
    db: &Database,
    business_id: EntityId,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<SalesCustomerReportRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            COALESCE(c.name, 'Walk-in Customer') AS cname,
            COUNT(*),
            COALESCE(SUM(si.total_minor), 0),
            COALESCE(SUM(si.paid_minor), 0)
         FROM sales_invoices si
         LEFT JOIN customers c ON c.id = si.customer_id
         WHERE si.business_id = ?1
           AND si.status != 'CANCELLED'
           AND si.created_at >= ?2
           AND si.created_at <= ?3
         GROUP BY cname
         ORDER BY SUM(si.total_minor) DESC",
    )?;
    let rows = stmt
        .query_map(
            params![business_id.as_bytes().as_slice(), from_ms, to_ms],
            |r| {
                let invoiced: i64 = r.get(2)?;
                let paid: i64 = r.get(3)?;
                Ok(SalesCustomerReportRow {
                    customer_name: r.get(0)?,
                    invoice_count: r.get(1)?,
                    total_invoiced_minor: invoiced,
                    total_paid_minor: paid,
                    outstanding_minor: invoiced.saturating_sub(paid).max(0),
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Computes comprehensive period Sales Dashboard insights from SQLite.
pub fn get_enterprise_sales_insights(
    db: &Database,
    business_id: EntityId,
    from_ms: i64,
    to_ms: i64,
) -> Result<EnterpriseSalesInsights, StorageError> {
    let conn = db.connection();
    let bid = business_id.as_bytes().as_slice();

    let (
        gross_sales_minor,
        total_discount_minor,
        total_tax_minor,
        total_shipping_minor,
        total_invoiced_minor,
        invoice_count,
    ): (i64, i64, i64, i64, i64, i64) = conn.query_row(
        "SELECT
            COALESCE(SUM(subtotal_minor), 0),
            COALESCE(SUM(discount_minor), 0),
            COALESCE(SUM(tax_minor), 0),
            COALESCE(SUM(shipping_minor), 0),
            COALESCE(SUM(total_minor), 0),
            COUNT(*)
         FROM sales_invoices
         WHERE business_id = ?1
           AND status != 'CANCELLED'
           AND created_at >= ?2
           AND created_at <= ?3",
        params![bid, from_ms, to_ms],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        },
    )?;

    let total_refunded_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(total_return_minor), 0)
         FROM returns
         WHERE business_id = ?1 AND created_at >= ?2 AND created_at <= ?3",
        params![bid, from_ms, to_ms],
        |r| r.get(0),
    )?;

    let mut pm_stmt = conn.prepare(
        "SELECT method, COUNT(*), COALESCE(SUM(amount_minor), 0)
         FROM payments
         WHERE business_id = ?1
           AND direction = 'IN'
           AND reference_type = 'SALE'
           AND created_at >= ?2
           AND created_at <= ?3
         GROUP BY method
         ORDER BY SUM(amount_minor) DESC",
    )?;
    let payment_methods = pm_stmt
        .query_map(params![bid, from_ms, to_ms], |r| {
            Ok(PaymentMethodBreakdownRow {
                method: r.get(0)?,
                payment_count: r.get(1)?,
                total_minor: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut top_products = get_sales_by_product_report(db, business_id, from_ms, to_ms)?;
    top_products.truncate(10);
    let mut top_customers = get_sales_by_customer_report(db, business_id, from_ms, to_ms)?;
    top_customers.truncate(10);

    let aov = if invoice_count > 0 {
        total_invoiced_minor / invoice_count
    } else {
        0
    };

    Ok(EnterpriseSalesInsights {
        gross_sales_minor,
        total_discount_minor,
        total_tax_minor,
        total_shipping_minor,
        total_invoiced_minor,
        total_refunded_minor,
        net_sales_minor: total_invoiced_minor
            .saturating_sub(total_refunded_minor)
            .max(0),
        invoice_count,
        average_order_value_minor: aov,
        top_products,
        top_customers,
        payment_methods,
    })
}
