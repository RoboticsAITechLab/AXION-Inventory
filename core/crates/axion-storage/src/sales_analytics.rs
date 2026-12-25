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
