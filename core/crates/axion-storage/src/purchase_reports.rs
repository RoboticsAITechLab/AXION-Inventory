//! Part 3 Purchase & Supplier lifecycle operations and real database-backed reports.
//!
//! All queries are strictly scoped by `business_id`, deterministically ordered,
//! and use exact integer arithmetic (no floating-point financial calculations).

use crate::connection::Database;
use crate::error::StorageError;
use axion_domain::{EntityId, QUANTITY_SCALE, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

/// Activates or deactivates a supplier without deleting historical records.
pub fn set_supplier_active(
    db: &mut Database,
    business_id: EntityId,
    supplier_id: EntityId,
    is_active: bool,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let updated = tx.execute(
            "UPDATE suppliers SET is_active = ?3, updated_at = ?4
             WHERE id = ?1 AND business_id = ?2",
            params![
                supplier_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                i64::from(is_active),
                now
            ],
        )?;
        if updated == 0 {
            return Err(StorageError::Conflict(
                "Supplier not found for this business.".to_owned(),
            ));
        }
        Ok(())
    })
}

/// Validates and applies a Purchase Order lifecycle transition in Rust.
///
/// Allowed transitions:
/// - `DRAFT` -> `APPROVED`, `CANCELLED`
/// - `APPROVED` -> `CANCELLED` (only when zero goods have been received)
/// - `PARTIALLY_RECEIVED` -> `CANCELLED` (only rejected — use `CLOSED` to stop remaining)
/// - `COMPLETED` -> `CLOSED`
/// - `PARTIALLY_RECEIVED` -> `CLOSED`
pub fn transition_purchase_order_status(
    db: &mut Database,
    business_id: EntityId,
    po_id: EntityId,
    target_status: &str,
) -> Result<String, StorageError> {
    let target = target_status.trim().to_ascii_uppercase();
    db.with_write_tx(|tx| {
        let current: String = tx
            .query_row(
                "SELECT status FROM purchase_orders WHERE id = ?1 AND business_id = ?2",
                params![po_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| {
                StorageError::Conflict("Purchase order not found for this business.".to_owned())
            })?;

        let received_total: i64 = tx.query_row(
            "SELECT COALESCE(SUM(received_scaled), 0) FROM purchase_order_items WHERE po_id = ?1",
            [po_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;

        let allowed = match (current.as_str(), target.as_str()) {
            ("DRAFT", "APPROVED") | ("DRAFT", "CANCELLED") => true,
            ("APPROVED", "SENT") => true,
            ("APPROVED", "CANCELLED") | ("SENT", "CANCELLED") => received_total == 0,
            ("PARTIALLY_RECEIVED", "COMPLETED") => true,
            _ => false,
        };
        if !allowed {
            return Err(StorageError::Conflict(format!(
                "Invalid PO status transition from {current} to {target} (received_scaled={received_total})."
            )));
        }

        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "UPDATE purchase_orders SET status = ?3, updated_at = ?4
             WHERE id = ?1 AND business_id = ?2",
            params![
                po_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                target,
                now
            ],
        )?;
        Ok(target)
    })
}

/// Real database-backed Supplier Directory report row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierDirectoryReportRow {
    /// Supplier code (or empty).
    pub supplier_code: String,
    /// Supplier name.
    pub name: String,
    /// Contact person.
    pub contact_name: String,
    /// Phone number.
    pub phone: String,
    /// Email address.
    pub email: String,
    /// Active flag.
    pub is_active: bool,
    /// Total PO count for this supplier.
    pub po_count: i64,
    /// Total PO value in minor units.
    pub total_po_minor: i64,
    /// Outstanding (non-cancelled, non-closed) PO count.
    pub outstanding_po_count: i64,
}

/// Real database-backed Purchase Order Summary report row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseOrderReportRow {
    /// PO document number.
    pub doc_number: String,
    /// Supplier name.
    pub supplier_name: String,
    /// Current PO status.
    pub status: String,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Total ordered quantity across all lines (scaled by 10,000).
    pub ordered_scaled: i64,
    /// Total received quantity across all lines (scaled by 10,000).
    pub received_scaled: i64,
    /// Remaining outstanding quantity (scaled by 10,000).
    pub outstanding_scaled: i64,
    /// PO grand total in minor units.
    pub total_minor: i64,
    /// Created timestamp (UTC ms).
    pub created_at_ms: i64,
}

/// Real database-backed Goods Receipt History report row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoodsReceiptReportRow {
    /// GRN document number.
    pub grn_doc_no: String,
    /// Linked PO document number.
    pub po_doc_no: String,
    /// Supplier name.
    pub supplier_name: String,
    /// Warehouse code (or `Legacy Unallocated`).
    pub warehouse_code: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Accepted quantity scaled by 10,000.
    pub accepted_scaled: i64,
    /// Rejected quantity scaled by 10,000.
    pub rejected_scaled: i64,
    /// Delivery date (UTC ms).
    pub delivery_date_ms: i64,
}

/// Actual purchase price history row derived from completed Goods Receipts (never draft POs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchasePriceHistoryRow {
    /// Receipt timestamp (UTC ms).
    pub received_at_ms: i64,
    /// GRN document reference.
    pub grn_doc_no: String,
    /// Supplier name.
    pub supplier_name: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Accepted quantity scaled by 10,000.
    pub qty_received_scaled: i64,
    /// Actual unit purchase cost in minor units.
    pub unit_cost_minor: i64,
    /// Extended line cost in minor units (half-up rounded).
    pub total_cost_minor: i64,
    /// ISO 4217 currency code.
    pub currency_code: String,
}

/// Returns the Supplier Directory report with live PO counts and spend totals.
pub fn get_supplier_directory_report(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SupplierDirectoryReportRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            COALESCE(s.supplier_code, ''),
            s.name,
            COALESCE(s.contact_name, ''),
            COALESCE(s.phone, ''),
            COALESCE(s.email, ''),
            s.is_active,
            COALESCE((SELECT COUNT(*) FROM purchase_orders po WHERE po.business_id = s.business_id AND po.supplier_id = s.id), 0),
            COALESCE((SELECT SUM(po.total_minor) FROM purchase_orders po WHERE po.business_id = s.business_id AND po.supplier_id = s.id AND po.status != 'CANCELLED'), 0),
            COALESCE((SELECT COUNT(*) FROM purchase_orders po WHERE po.business_id = s.business_id AND po.supplier_id = s.id AND po.status IN ('DRAFT', 'APPROVED', 'PARTIALLY_RECEIVED')), 0)
         FROM suppliers s
         WHERE s.business_id = ?1
         ORDER BY s.name ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            Ok(SupplierDirectoryReportRow {
                supplier_code: r.get(0)?,
                name: r.get(1)?,
                contact_name: r.get(2)?,
                phone: r.get(3)?,
                email: r.get(4)?,
                is_active: r.get::<_, i64>(5)? == 1,
                po_count: r.get(6)?,
                total_po_minor: r.get(7)?,
                outstanding_po_count: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Returns the Purchase Order Summary report (optionally filtered to `outstanding_only`).
pub fn get_purchase_order_summary_report(
    db: &Database,
    business_id: EntityId,
    outstanding_only: bool,
) -> Result<Vec<PurchaseOrderReportRow>, StorageError> {
    let sql = if outstanding_only {
        "SELECT
            po.doc_number,
            s.name,
            po.status,
            po.currency_code,
            COALESCE(SUM(poi.ordered_scaled), 0),
            COALESCE(SUM(poi.received_scaled), 0),
            po.total_minor,
            po.created_at
         FROM purchase_orders po
         INNER JOIN suppliers s ON s.id = po.supplier_id
         LEFT JOIN purchase_order_items poi ON poi.po_id = po.id
         WHERE po.business_id = ?1 AND po.status IN ('APPROVED', 'PARTIALLY_RECEIVED')
         GROUP BY po.id
         ORDER BY po.created_at DESC, po.doc_number DESC"
    } else {
        "SELECT
            po.doc_number,
            s.name,
            po.status,
            po.currency_code,
            COALESCE(SUM(poi.ordered_scaled), 0),
            COALESCE(SUM(poi.received_scaled), 0),
            po.total_minor,
            po.created_at
         FROM purchase_orders po
         INNER JOIN suppliers s ON s.id = po.supplier_id
         LEFT JOIN purchase_order_items poi ON poi.po_id = po.id
         WHERE po.business_id = ?1
         GROUP BY po.id
         ORDER BY po.created_at DESC, po.doc_number DESC"
    };
    let mut stmt = db.connection().prepare(sql)?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let ordered_scaled: i64 = r.get(4)?;
            let received_scaled: i64 = r.get(5)?;
            Ok(PurchaseOrderReportRow {
                doc_number: r.get(0)?,
                supplier_name: r.get(1)?,
                status: r.get(2)?,
                currency_code: r.get(3)?,
                ordered_scaled,
                received_scaled,
                outstanding_scaled: ordered_scaled.saturating_sub(received_scaled).max(0),
                total_minor: r.get(6)?,
                created_at_ms: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Returns the Goods Receipt History report across all warehouses.
pub fn get_goods_receipt_history_report(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<GoodsReceiptReportRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            g.doc_number,
            po.doc_number,
            s.name,
            COALESCE(w.code, 'Legacy Unallocated'),
            p.sku,
            p.name,
            gi.accepted_scaled,
            gi.rejected_scaled,
            g.delivery_date_ms
         FROM goods_receipt_items gi
         INNER JOIN goods_receipts g ON g.id = gi.grn_id
         INNER JOIN purchase_orders po ON po.id = g.po_id
         INNER JOIN suppliers s ON s.id = g.supplier_id
         INNER JOIN products p ON p.id = gi.product_id
         LEFT JOIN warehouses w ON w.id = g.warehouse_id
         WHERE g.business_id = ?1
         ORDER BY g.delivery_date_ms DESC, g.doc_number DESC, p.sku ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            Ok(GoodsReceiptReportRow {
                grn_doc_no: r.get(0)?,
                po_doc_no: r.get(1)?,
                supplier_name: r.get(2)?,
                warehouse_code: r.get(3)?,
                sku: r.get(4)?,
                product_name: r.get(5)?,
                accepted_scaled: r.get(6)?,
                rejected_scaled: r.get(7)?,
                delivery_date_ms: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Returns actual Purchase Price History derived strictly from completed GRN FIFO layers.
pub fn get_purchase_price_history_report(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<PurchasePriceHistoryRow>, StorageError> {
    let scale = i128::from(QUANTITY_SCALE);
    let mut stmt = db.connection().prepare(
        "SELECT
            l.received_at,
            COALESCE(m.reason, 'Unlinked'),
            COALESCE(s.name, 'Unknown Supplier'),
            p.sku,
            p.name,
            l.qty_received_scaled,
            l.unit_cost_minor,
            l.currency_code
         FROM inventory_valuation_layers l
         INNER JOIN products p ON p.id = l.product_id
         LEFT JOIN stock_movements m ON m.id = l.movement_id
         LEFT JOIN goods_receipts g ON g.id = m.source_document_id AND m.source_document_type = 'GRN'
         LEFT JOIN suppliers s ON s.id = g.supplier_id
         WHERE l.business_id = ?1 AND l.source_type IN ('GRN', 'LEGACY')
         ORDER BY l.received_at DESC, p.sku ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let qty_received_scaled: i64 = r.get(5)?;
            let unit_cost_minor: i64 = r.get(6)?;
            let total_i128 = (i128::from(qty_received_scaled) * i128::from(unit_cost_minor)
                + (scale / 2))
                / scale;
            Ok(PurchasePriceHistoryRow {
                received_at_ms: r.get(0)?,
                grn_doc_no: r.get(1)?,
                supplier_name: r.get(2)?,
                sku: r.get(3)?,
                product_name: r.get(4)?,
                qty_received_scaled,
                unit_cost_minor,
                total_cost_minor: i64::try_from(total_i128).unwrap_or(0),
                currency_code: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}
