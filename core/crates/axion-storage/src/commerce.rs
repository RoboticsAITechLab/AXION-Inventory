//! Atomic Phase 5 storage: Suppliers, Customers, Document Numbering,
//! Purchase Orders, Goods Received Notes (GRN), Purchase Invoices,
//! Sales Orders (with Reservations), Sales Fulfilment, Sales Invoices, and Payments.
//!
//! All stock changes delegate strictly to the existing `stock_movements` /
//! `stock_balances` ledger inside the caller's `BEGIN IMMEDIATE` transaction.

use crate::{Database, StorageError};
use axion_domain::accounting::{ValuationLayer, calculate_fifo_cogs};
use axion_domain::commerce::{
    calculate_document_totals, calculate_line_totals, format_document_number,
};
use axion_domain::{Currency, EntityId, MovementType, Quantity, RoundingMode, UtcTimestamp};
use rusqlite::{OptionalExtension, Transaction, params};

pub(crate) fn read_id(bytes: Vec<u8>) -> Result<EntityId, rusqlite::Error> {
    EntityId::from_slice(&bytes).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Blob,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })
}

pub(crate) fn next_doc_number(
    tx: &Transaction<'_>,
    business_id: EntityId,
    doc_type: &str,
    default_prefix: &str,
) -> Result<String, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    tx.execute(
        "INSERT OR IGNORE INTO document_sequences (business_id, doc_type, prefix, next_number, padding, updated_at)
         VALUES (?1, ?2, ?3, 1, 5, ?4)",
        params![business_id.as_bytes().as_slice(), doc_type, default_prefix, now],
    )?;
    let (prefix, seq, padding): (String, i64, u32) = tx.query_row(
        "SELECT prefix, next_number, padding FROM document_sequences WHERE business_id = ?1 AND doc_type = ?2",
        params![business_id.as_bytes().as_slice(), doc_type],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    tx.execute(
        "UPDATE document_sequences SET next_number = next_number + 1, updated_at = ?3
         WHERE business_id = ?1 AND doc_type = ?2",
        params![business_id.as_bytes().as_slice(), doc_type, now],
    )?;
    Ok(format_document_number(&prefix, seq, padding))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_stock_ledger(
    tx: &Transaction<'_>,
    business_id: EntityId,
    product_id: EntityId,
    movement_type: MovementType,
    signed_delta: Quantity,
    unit_cost_minor: Option<i64>,
    source_doc_type: &str,
    source_doc_id: EntityId,
    reason: &str,
    now: i64,
) -> Result<EntityId, StorageError> {
    let prev_scaled: i64 = tx
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE business_id = ?1 AND product_id = ?2",
            params![
                business_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice()
            ],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);
    let next = Quantity::from_scaled(prev_scaled).checked_add(signed_delta)?;
    let mov_id = EntityId::new_v7();
    tx.execute(
        "INSERT INTO stock_movements (
            id, business_id, product_id, movement_type, quantity_delta_scaled,
            unit_cost_minor, previous_quantity_scaled, resulting_quantity_scaled,
            source_document_type, source_document_id, reason, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            mov_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice(),
            product_id.as_bytes().as_slice(),
            movement_type.as_str(),
            signed_delta.scaled(),
            unit_cost_minor,
            prev_scaled,
            next.scaled(),
            source_doc_type,
            source_doc_id.as_bytes().as_slice(),
            reason,
            now,
        ],
    )?;
    tx.execute(
        "INSERT INTO stock_balances (business_id, product_id, on_hand_scaled, last_movement_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (business_id, product_id) DO UPDATE SET
             on_hand_scaled = excluded.on_hand_scaled,
             last_movement_id = excluded.last_movement_id,
             updated_at = excluded.updated_at",
        params![
            business_id.as_bytes().as_slice(),
            product_id.as_bytes().as_slice(),
            next.scaled(),
            mov_id.as_bytes().as_slice(),
            now,
        ],
    )?;
    Ok(mov_id)
}

// ============================================================================
// Suppliers & Customers
// ============================================================================

/// Supplier summary record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierRecord {
    /// Supplier UUIDv7.
    pub id: EntityId,
    /// Optional unique supplier code.
    pub supplier_code: Option<String>,
    /// Business/display name.
    pub name: String,
    /// Contact person.
    pub contact_name: Option<String>,
    /// Phone.
    pub phone: Option<String>,
    /// Email.
    pub email: Option<String>,
    /// Active flag.
    pub is_active: bool,
    /// Outstanding payable computed from purchase invoices.
    pub outstanding_minor: i64,
}

/// Customer summary record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerRecord {
    /// Customer UUIDv7.
    pub id: EntityId,
    /// Optional unique customer code.
    pub customer_code: Option<String>,
    /// Customer type (`INDIVIDUAL` or `BUSINESS`).
    pub customer_type: String,
    /// Display name.
    pub name: String,
    /// Phone.
    pub phone: Option<String>,
    /// Email.
    pub email: Option<String>,
    /// Credit limit in minor currency units.
    pub credit_limit_minor: i64,
    /// Active flag.
    pub is_active: bool,
    /// Outstanding receivable computed from sales invoices.
    pub outstanding_minor: i64,
}

/// Creates a supplier record.
pub fn create_supplier(
    db: &mut Database,
    business_id: EntityId,
    supplier_code: Option<&str>,
    name: &str,
    contact_name: Option<&str>,
    phone: Option<&str>,
    email: Option<&str>,
) -> Result<SupplierRecord, StorageError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(StorageError::Conflict(
            "Supplier name is required.".to_owned(),
        ));
    }
    let code = supplier_code
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_uppercase());
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO suppliers (id, business_id, supplier_code, name, contact_name, phone, email, is_active, version, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, 1, ?8, ?8)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                code.as_deref(),
                trimmed,
                contact_name,
                phone,
                email,
                now
            ],
        )?;
        Ok(SupplierRecord {
            id,
            supplier_code: code,
            name: trimmed.to_owned(),
            contact_name: contact_name.map(str::to_owned),
            phone: phone.map(str::to_owned),
            email: email.map(str::to_owned),
            is_active: true,
            outstanding_minor: 0,
        })
    })
}

/// Lists active suppliers with live outstanding payable balance.
pub fn list_suppliers(
    db: &Database,
    business_id: EntityId,
    search: Option<&str>,
) -> Result<Vec<SupplierRecord>, StorageError> {
    let pat = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let mut stmt = db.connection().prepare(
        "SELECT s.id, s.supplier_code, s.name, s.contact_name, s.phone, s.email, s.is_active,
                COALESCE(SUM(CASE WHEN pi.status IN ('APPROVED', 'PARTIALLY_PAID') THEN pi.total_minor - pi.paid_minor ELSE 0 END), 0)
         FROM suppliers s
         LEFT JOIN purchase_invoices pi ON pi.supplier_id = s.id AND pi.business_id = s.business_id
         WHERE s.business_id = ?1 AND s.deleted_at IS NULL
           AND (?2 IS NULL OR lower(s.name) LIKE ?2 OR lower(COALESCE(s.supplier_code, '')) LIKE ?2 OR lower(COALESCE(s.phone, '')) LIKE ?2)
         GROUP BY s.id
         ORDER BY s.name ASC",
    )?;
    let rows = stmt.query_map(
        params![business_id.as_bytes().as_slice(), pat.as_deref()],
        |r| {
            Ok(SupplierRecord {
                id: read_id(r.get(0)?)?,
                supplier_code: r.get(1)?,
                name: r.get(2)?,
                contact_name: r.get(3)?,
                phone: r.get(4)?,
                email: r.get(5)?,
                is_active: r.get::<_, i64>(6)? == 1,
                outstanding_minor: r.get(7)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Archives a supplier only if no purchase orders or invoices reference it.
pub fn archive_supplier(
    db: &mut Database,
    business_id: EntityId,
    supplier_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        let refs: i64 = tx.query_row(
            "SELECT COUNT(*) FROM purchase_orders WHERE business_id = ?1 AND supplier_id = ?2",
            params![business_id.as_bytes().as_slice(), supplier_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if refs > 0 {
            return Err(StorageError::Conflict(
                "Cannot archive supplier referenced by purchase orders.".to_owned(),
            ));
        }
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "UPDATE suppliers SET is_active = 0, deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND business_id = ?3",
            params![now, supplier_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )?;
        Ok(())
    })
}

/// Creates a customer record.
#[allow(clippy::too_many_arguments)]
pub fn create_customer(
    db: &mut Database,
    business_id: EntityId,
    customer_code: Option<&str>,
    customer_type: &str,
    name: &str,
    phone: Option<&str>,
    email: Option<&str>,
    credit_limit_minor: i64,
) -> Result<CustomerRecord, StorageError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(StorageError::Conflict(
            "Customer name is required.".to_owned(),
        ));
    }
    let ctype = if customer_type.eq_ignore_ascii_case("BUSINESS") {
        "BUSINESS"
    } else {
        "INDIVIDUAL"
    };
    let code = customer_code
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_uppercase());
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO customers (id, business_id, customer_code, customer_type, name, phone, email, credit_limit_minor, is_active, version, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, 1, ?9, ?9)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                code.as_deref(),
                ctype,
                trimmed,
                phone,
                email,
                credit_limit_minor.max(0),
                now
            ],
        )?;
        Ok(CustomerRecord {
            id,
            customer_code: code,
            customer_type: ctype.to_owned(),
            name: trimmed.to_owned(),
            phone: phone.map(str::to_owned),
            email: email.map(str::to_owned),
            credit_limit_minor: credit_limit_minor.max(0),
            is_active: true,
            outstanding_minor: 0,
        })
    })
}

/// Lists active customers with live outstanding receivable balance.
pub fn list_customers(
    db: &Database,
    business_id: EntityId,
    search: Option<&str>,
) -> Result<Vec<CustomerRecord>, StorageError> {
    let pat = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let mut stmt = db.connection().prepare(
        "SELECT c.id, c.customer_code, c.customer_type, c.name, c.phone, c.email, c.credit_limit_minor, c.is_active,
                COALESCE(SUM(CASE WHEN si.status IN ('ISSUED', 'PARTIALLY_PAID', 'OVERDUE') THEN si.total_minor - si.paid_minor ELSE 0 END), 0)
         FROM customers c
         LEFT JOIN sales_invoices si ON si.customer_id = c.id AND si.business_id = c.business_id
         WHERE c.business_id = ?1 AND c.deleted_at IS NULL
           AND (?2 IS NULL OR lower(c.name) LIKE ?2 OR lower(COALESCE(c.customer_code, '')) LIKE ?2 OR lower(COALESCE(c.phone, '')) LIKE ?2)
         GROUP BY c.id
         ORDER BY c.name ASC",
    )?;
    let rows = stmt.query_map(
        params![business_id.as_bytes().as_slice(), pat.as_deref()],
        |r| {
            Ok(CustomerRecord {
                id: read_id(r.get(0)?)?,
                customer_code: r.get(1)?,
                customer_type: r.get(2)?,
                name: r.get(3)?,
                phone: r.get(4)?,
                email: r.get(5)?,
                credit_limit_minor: r.get(6)?,
                is_active: r.get::<_, i64>(7)? == 1,
                outstanding_minor: r.get(8)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

// ============================================================================
// Purchase Orders, GRN, Purchase Invoices
// ============================================================================

/// Line item input for creating a Purchase Order.
#[derive(Debug, Clone)]
pub struct PoLineInput {
    /// Product ID.
    pub product_id: EntityId,
    /// Ordered fixed-point quantity.
    pub ordered_scaled: i64,
    /// Unit purchase cost in minor units.
    pub unit_cost_minor: i64,
    /// Discount in basis points.
    pub discount_bps: i64,
    /// Tax rate in basis points.
    pub tax_rate_bps: i64,
}

/// Summary view of a Purchase Order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseOrderSummary {
    /// PO UUIDv7.
    pub id: EntityId,
    /// Unique sequential document number (`PO-00001`).
    pub doc_number: String,
    /// Supplier name.
    pub supplier_name: String,
    /// Status code.
    pub status: String,
    /// Currency code.
    pub currency_code: String,
    /// Total in minor units.
    pub total_minor: i64,
    /// Creation timestamp (UTC ms).
    pub created_at: i64,
}

/// Creates a Purchase Order with Rust-computed exact integer totals.
pub fn create_purchase_order(
    db: &mut Database,
    business_id: EntityId,
    supplier_id: EntityId,
    currency_code: &str,
    shipping_minor: i64,
    notes: Option<&str>,
    lines: &[PoLineInput],
) -> Result<(EntityId, String, i64), StorageError> {
    if lines.is_empty() {
        return Err(StorageError::Conflict(
            "Purchase order requires at least one line.".to_owned(),
        ));
    }
    let currency = Currency::from_code(currency_code)?;
    let mut line_totals = Vec::with_capacity(lines.len());
    for l in lines {
        line_totals.push(calculate_line_totals(
            l.ordered_scaled,
            l.unit_cost_minor,
            l.discount_bps,
            l.tax_rate_bps,
            currency,
            RoundingMode::HalfEven,
        )?);
    }
    let doc_totals = calculate_document_totals(&line_totals, shipping_minor)?;

    db.with_write_tx(|tx| {
        let doc_no = next_doc_number(tx, business_id, "PO", "PO")?;
        let po_id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO purchase_orders (
                id, business_id, supplier_id, doc_number, status, currency_code,
                subtotal_minor, discount_minor, tax_minor, shipping_minor, total_minor,
                notes, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, 'APPROVED', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
            params![
                po_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                supplier_id.as_bytes().as_slice(),
                doc_no,
                currency.code(),
                doc_totals.subtotal_minor,
                doc_totals.discount_minor,
                doc_totals.tax_minor,
                doc_totals.shipping_minor,
                doc_totals.total_minor,
                notes,
                now,
            ],
        )?;
        for (l, t) in lines.iter().zip(line_totals.iter()) {
            tx.execute(
                "INSERT INTO purchase_order_items (
                    id, po_id, product_id, ordered_scaled, received_scaled,
                    unit_cost_minor, discount_bps, tax_rate_bps, line_tax_minor, line_total_minor
                 ) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8, ?9)",
                params![
                    EntityId::new_v7().as_bytes().as_slice(),
                    po_id.as_bytes().as_slice(),
                    l.product_id.as_bytes().as_slice(),
                    l.ordered_scaled,
                    l.unit_cost_minor,
                    l.discount_bps,
                    l.tax_rate_bps,
                    t.tax_minor,
                    t.total_minor,
                ],
            )?;
        }
        Ok((po_id, doc_no, doc_totals.total_minor))
    })
}

/// Replaces line items on an editable (unreceived DRAFT or APPROVED) Purchase Order
/// and recalculates exact integer document totals atomically in Rust.
pub fn update_draft_purchase_order_lines(
    db: &mut Database,
    business_id: EntityId,
    po_id: EntityId,
    shipping_minor: i64,
    notes: Option<&str>,
    lines: &[PoLineInput],
) -> Result<i64, StorageError> {
    if lines.is_empty() {
        return Err(StorageError::Conflict(
            "Purchase order requires at least one line.".to_owned(),
        ));
    }
    if shipping_minor < 0 {
        return Err(StorageError::Conflict(
            "Shipping charge cannot be negative.".to_owned(),
        ));
    }
    for l in lines {
        if l.ordered_scaled <= 0 {
            return Err(StorageError::Conflict(
                "Line ordered quantity must be greater than zero.".to_owned(),
            ));
        }
        if l.unit_cost_minor < 0 {
            return Err(StorageError::Conflict(
                "Line unit cost cannot be negative.".to_owned(),
            ));
        }
    }

    db.with_write_tx(|tx| {
        let row: Option<(String, String, i64)> = tx
            .query_row(
                "SELECT po.status, po.currency_code,
                        COALESCE((SELECT SUM(received_scaled) FROM purchase_order_items WHERE po_id = po.id), 0)
                 FROM purchase_orders po
                 WHERE po.id = ?1 AND po.business_id = ?2",
                params![po_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((status, currency_code, received_sum)) = row else {
            return Err(StorageError::NotFound("Purchase order not found.".to_owned()));
        };
        if !matches!(status.as_str(), "DRAFT" | "APPROVED") || received_sum > 0 {
            return Err(StorageError::Conflict(format!(
                "Cannot edit purchase order in status '{status}' (received qty: {received_sum})."
            )));
        }

        let currency = Currency::from_code(&currency_code)?;
        let mut line_totals = Vec::with_capacity(lines.len());
        for l in lines {
            line_totals.push(calculate_line_totals(
                l.ordered_scaled,
                l.unit_cost_minor,
                l.discount_bps,
                l.tax_rate_bps,
                currency,
                RoundingMode::HalfEven,
            )?);
        }
        let doc_totals = calculate_document_totals(&line_totals, shipping_minor)?;
        let now = UtcTimestamp::now().epoch_millis();

        tx.execute(
            "DELETE FROM purchase_order_items WHERE po_id = ?1",
            [po_id.as_bytes().as_slice()],
        )?;
        for (l, t) in lines.iter().zip(line_totals.iter()) {
            tx.execute(
                "INSERT INTO purchase_order_items (
                    id, po_id, product_id, ordered_scaled, received_scaled,
                    unit_cost_minor, discount_bps, tax_rate_bps, line_tax_minor, line_total_minor
                 ) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8, ?9)",
                params![
                    EntityId::new_v7().as_bytes().as_slice(),
                    po_id.as_bytes().as_slice(),
                    l.product_id.as_bytes().as_slice(),
                    l.ordered_scaled,
                    l.unit_cost_minor,
                    l.discount_bps,
                    l.tax_rate_bps,
                    t.tax_minor,
                    t.total_minor,
                ],
            )?;
        }
        tx.execute(
            "UPDATE purchase_orders
             SET subtotal_minor = ?1, discount_minor = ?2, tax_minor = ?3,
                 shipping_minor = ?4, total_minor = ?5,
                 notes = COALESCE(?6, notes), updated_at = ?7
             WHERE id = ?8",
            params![
                doc_totals.subtotal_minor,
                doc_totals.discount_minor,
                doc_totals.tax_minor,
                doc_totals.shipping_minor,
                doc_totals.total_minor,
                notes,
                now,
                po_id.as_bytes().as_slice(),
            ],
        )?;
        Ok(doc_totals.total_minor)
    })
}

/// Line item summary for a Purchase Order (used for GRN receiving).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoItemSummary {
    /// PO item UUIDv7.
    pub id: EntityId,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product name.
    pub product_name: String,
    /// Product SKU.
    pub sku: String,
    /// Ordered quantity scaled.
    pub ordered_scaled: i64,
    /// Already received quantity scaled.
    pub received_scaled: i64,
    /// Unit cost in minor units.
    pub unit_cost_minor: i64,
}

/// Lists line items for a Purchase Order.
pub fn list_po_items(
    db: &Database,
    business_id: EntityId,
    po_id: EntityId,
) -> Result<Vec<PoItemSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT i.id, i.product_id, p.name, p.sku, i.ordered_scaled, i.received_scaled, i.unit_cost_minor
         FROM purchase_order_items i
         INNER JOIN purchase_orders po ON po.id = i.po_id
         INNER JOIN products p ON p.id = i.product_id
         WHERE i.po_id = ?1 AND po.business_id = ?2",
    )?;
    let rows = stmt.query_map(
        params![
            po_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice()
        ],
        |r| {
            Ok(PoItemSummary {
                id: read_id(r.get(0)?)?,
                product_id: read_id(r.get(1)?)?,
                product_name: r.get(2)?,
                sku: r.get(3)?,
                ordered_scaled: r.get(4)?,
                received_scaled: r.get(5)?,
                unit_cost_minor: r.get(6)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Line item summary for a Sales Order (used for fulfilment).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoItemSummary {
    /// SO item UUIDv7.
    pub id: EntityId,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product name.
    pub product_name: String,
    /// Product SKU.
    pub sku: String,
    /// Ordered quantity scaled.
    pub ordered_scaled: i64,
    /// Already fulfilled quantity scaled.
    pub fulfilled_scaled: i64,
    /// Unit price in minor units.
    pub unit_price_minor: i64,
}

/// Lists line items for a Sales Order.
pub fn list_so_items(
    db: &Database,
    business_id: EntityId,
    so_id: EntityId,
) -> Result<Vec<SoItemSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT i.id, i.product_id, p.name, p.sku, i.ordered_scaled, i.fulfilled_scaled, i.unit_price_minor
         FROM sales_order_items i
         INNER JOIN sales_orders so ON so.id = i.so_id
         INNER JOIN products p ON p.id = i.product_id
         WHERE i.so_id = ?1 AND so.business_id = ?2",
    )?;
    let rows = stmt.query_map(
        params![
            so_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice()
        ],
        |r| {
            Ok(SoItemSummary {
                id: read_id(r.get(0)?)?,
                product_id: read_id(r.get(1)?)?,
                product_name: r.get(2)?,
                sku: r.get(3)?,
                ordered_scaled: r.get(4)?,
                fulfilled_scaled: r.get(5)?,
                unit_price_minor: r.get(6)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lists purchase orders for the business.
pub fn list_purchase_orders(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<PurchaseOrderSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT po.id, po.doc_number, s.name, po.status, po.currency_code, po.total_minor, po.created_at
         FROM purchase_orders po
         INNER JOIN suppliers s ON s.id = po.supplier_id
         WHERE po.business_id = ?1
         ORDER BY po.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(PurchaseOrderSummary {
            id: read_id(r.get(0)?)?,
            doc_number: r.get(1)?,
            supplier_name: r.get(2)?,
            status: r.get(3)?,
            currency_code: r.get(4)?,
            total_minor: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn default_warehouse_id_tx(
    tx: &Transaction<'_>,
    business_id: EntityId,
) -> Result<Option<Vec<u8>>, StorageError> {
    let wh: Option<Vec<u8>> = tx
        .query_row(
            "SELECT id FROM warehouses WHERE business_id = ?1 AND is_default = 1 LIMIT 1",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .optional()?;
    if wh.is_some() {
        return Ok(wh);
    }
    let fallback: Option<Vec<u8>> = tx
        .query_row(
            "SELECT id FROM warehouses WHERE business_id = ?1 AND is_active = 1 ORDER BY created_at ASC LIMIT 1",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(fallback)
}

/// Records a Goods Received Note (GRN), updating PO progress and appending
/// immutable `PURCHASE_RECEIPT` movements to the existing stock ledger.
/// Assigns the created FIFO cost layer to the business default warehouse when available.
#[allow(clippy::too_many_arguments)]
pub fn receive_po_goods(
    db: &mut Database,
    business_id: EntityId,
    po_id: EntityId,
    po_item_id: EntityId,
    product_id: EntityId,
    accepted_scaled: i64,
    rejected_scaled: i64,
    unit_cost_minor: i64,
    delivery_ref: Option<&str>,
    idempotency_key: Option<&str>,
) -> Result<String, StorageError> {
    receive_po_goods_to_warehouse(
        db,
        business_id,
        po_id,
        po_item_id,
        product_id,
        accepted_scaled,
        rejected_scaled,
        unit_cost_minor,
        delivery_ref,
        idempotency_key,
        None,
    )
}

/// Records a Goods Received Note (GRN) into an explicit warehouse (or default warehouse if `None`),
/// atomically creating a warehouse-specific FIFO cost layer and updating `warehouse_stock`.
#[allow(clippy::too_many_arguments)]
pub fn receive_po_goods_to_warehouse(
    db: &mut Database,
    business_id: EntityId,
    po_id: EntityId,
    po_item_id: EntityId,
    product_id: EntityId,
    accepted_scaled: i64,
    rejected_scaled: i64,
    unit_cost_minor: i64,
    delivery_ref: Option<&str>,
    idempotency_key: Option<&str>,
    warehouse_id: Option<EntityId>,
) -> Result<String, StorageError> {
    if accepted_scaled <= 0 {
        return Err(StorageError::Conflict(
            "Accepted quantity must be positive.".to_owned(),
        ));
    }
    db.with_write_tx(|tx| {
        if let Some(key) = idempotency_key {
            let exists: Option<String> = tx
                .query_row(
                    "SELECT doc_number FROM goods_receipts WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(doc_no) = exists {
                return Ok(doc_no);
            }
        }

        let resolved_wh_id: Option<Vec<u8>> = if let Some(wid) = warehouse_id {
            let active: Option<i64> = tx
                .query_row(
                    "SELECT is_active FROM warehouses WHERE id = ?1 AND business_id = ?2",
                    params![wid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?;
            match active {
                Some(1) => Some(wid.as_bytes().to_vec()),
                Some(_) => {
                    return Err(StorageError::Conflict(
                        "Cannot receive goods into an inactive warehouse.".to_owned(),
                    ));
                }
                None => {
                    return Err(StorageError::Conflict(
                        "Receiving warehouse not found for this business.".to_owned(),
                    ));
                }
            }
        } else {
            default_warehouse_id_tx(tx, business_id)?
        };

        if rejected_scaled < 0 {
            return Err(StorageError::Conflict(
                "Rejected quantity cannot be negative.".to_owned(),
            ));
        }

        let (supplier_id, po_status): (Vec<u8>, String) = tx.query_row(
            "SELECT supplier_id, status FROM purchase_orders WHERE id = ?1 AND business_id = ?2",
            params![po_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if po_status == "CANCELLED" {
            return Err(StorageError::Conflict(
                "Cannot receive goods against a cancelled purchase order.".to_owned(),
            ));
        }

        let (ordered_scaled, already_received): (i64, i64) = tx.query_row(
            "SELECT ordered_scaled, received_scaled FROM purchase_order_items
             WHERE id = ?1 AND po_id = ?2",
            params![
                po_item_id.as_bytes().as_slice(),
                po_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let remaining_scaled = ordered_scaled.saturating_sub(already_received);
        if accepted_scaled > remaining_scaled {
            return Err(StorageError::Conflict(format!(
                "Cannot receive {accepted_scaled} units: only {remaining_scaled} remaining on this PO line."
            )));
        }
        let grn_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "GRN", "GRN")?;
        let now = UtcTimestamp::now().epoch_millis();

        tx.execute(
            "INSERT INTO goods_receipts (id, business_id, po_id, supplier_id, doc_number, supplier_delivery_ref, delivery_date_ms, idempotency_key, warehouse_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?7)",
            params![
                grn_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                po_id.as_bytes().as_slice(),
                supplier_id.as_slice(),
                doc_no,
                delivery_ref,
                now,
                idempotency_key,
                resolved_wh_id.as_deref(),
            ],
        )?;
        tx.execute(
            "INSERT INTO goods_receipt_items (id, grn_id, po_item_id, product_id, received_scaled, accepted_scaled, rejected_scaled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                grn_id.as_bytes().as_slice(),
                po_item_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                accepted_scaled + rejected_scaled.max(0),
                accepted_scaled,
                rejected_scaled.max(0),
            ],
        )?;
        tx.execute(
            "UPDATE purchase_order_items SET received_scaled = received_scaled + ?1 WHERE id = ?2",
            params![accepted_scaled, po_item_id.as_bytes().as_slice()],
        )?;

        let remaining: i64 = tx.query_row(
            "SELECT COALESCE(SUM(MAX(ordered_scaled - received_scaled, 0)), 0) FROM purchase_order_items WHERE po_id = ?1",
            [po_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let new_status = if remaining == 0 {
            "COMPLETED"
        } else {
            "PARTIALLY_RECEIVED"
        };
        tx.execute(
            "UPDATE purchase_orders SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![new_status, now, po_id.as_bytes().as_slice()],
        )?;

        let mov_id = append_stock_ledger(
            tx,
            business_id,
            product_id,
            MovementType::PurchaseReceipt,
            Quantity::from_scaled(accepted_scaled),
            Some(unit_cost_minor),
            "GRN",
            grn_id,
            &doc_no,
            now,
        )?;

        if let Some(ref wh_b) = resolved_wh_id {
            tx.execute(
                "INSERT INTO warehouse_stock (warehouse_id, product_id, business_id, quantity_scaled, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(warehouse_id, product_id) DO UPDATE SET
                     quantity_scaled = warehouse_stock.quantity_scaled + excluded.quantity_scaled,
                     updated_at = excluded.updated_at",
                params![
                    wh_b.as_slice(),
                    product_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    accepted_scaled,
                    now
                ],
            )?;
        }

        // Record a real warehouse-owned FIFO valuation cost layer atomically with the GRN receipt.
        let po_currency: String = tx.query_row(
            "SELECT currency_code FROM purchase_orders WHERE id = ?1",
            [po_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let layer_id = EntityId::new_v7();
        let layer_status = if resolved_wh_id.is_some() {
            "OPEN"
        } else {
            "UNALLOCATED"
        };
        tx.execute(
            "INSERT INTO inventory_valuation_layers (
                id, business_id, product_id, movement_id, warehouse_id, source_type, status,
                qty_received_scaled, qty_remaining_scaled, unit_cost_minor, currency_code, received_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, 'GRN', ?6, ?7, ?7, ?8, ?9, ?10)",
            params![
                layer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                mov_id.as_bytes().as_slice(),
                resolved_wh_id.as_deref(),
                layer_status,
                accepted_scaled,
                unit_cost_minor,
                po_currency,
                now
            ],
        )?;

        // Update supplier_products.last_price_minor strictly from actual completed GRNs.
        tx.execute(
            "UPDATE supplier_products
             SET last_price_minor = ?4, currency_code = ?5, updated_at = ?6
             WHERE business_id = ?1 AND supplier_id = ?2 AND product_id = ?3",
            params![
                business_id.as_bytes().as_slice(),
                supplier_id.as_slice(),
                product_id.as_bytes().as_slice(),
                unit_cost_minor,
                po_currency,
                now
            ],
        )?;
        Ok(doc_no)
    })
}

// ============================================================================
// Sales Orders, Fulfilment, Invoices & Payments
// ============================================================================

/// Creates a Sales Order and optionally reserves stock WITHOUT creating a stock movement.
pub fn create_sales_order(
    db: &mut Database,
    business_id: EntityId,
    customer_id: Option<EntityId>,
    currency_code: &str,
    shipping_minor: i64,
    lines: &[PoLineInput],
) -> Result<(EntityId, String, i64), StorageError> {
    if lines.is_empty() {
        return Err(StorageError::Conflict(
            "Sales order requires at least one line.".to_owned(),
        ));
    }
    let currency = Currency::from_code(currency_code)?;
    let mut line_totals = Vec::with_capacity(lines.len());
    for l in lines {
        line_totals.push(calculate_line_totals(
            l.ordered_scaled,
            l.unit_cost_minor,
            l.discount_bps,
            l.tax_rate_bps,
            currency,
            RoundingMode::HalfEven,
        )?);
    }
    let doc_totals = calculate_document_totals(&line_totals, shipping_minor)?;

    db.with_write_tx(|tx| {
        let doc_no = next_doc_number(tx, business_id, "SO", "SO")?;
        let so_id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO sales_orders (
                id, business_id, customer_id, doc_number, status, currency_code,
                subtotal_minor, discount_minor, tax_minor, shipping_minor, total_minor,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, 'CONFIRMED', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
            params![
                so_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                customer_id.map(|c| *c.as_bytes()),
                doc_no,
                currency.code(),
                doc_totals.subtotal_minor,
                doc_totals.discount_minor,
                doc_totals.tax_minor,
                doc_totals.shipping_minor,
                doc_totals.total_minor,
                now,
            ],
        )?;
        for (l, t) in lines.iter().zip(line_totals.iter()) {
            tx.execute(
                "INSERT INTO sales_order_items (
                    id, so_id, product_id, ordered_scaled, fulfilled_scaled, reserved_scaled,
                    unit_price_minor, discount_bps, tax_rate_bps, line_tax_minor, line_total_minor
                 ) VALUES (?1, ?2, ?3, ?4, 0, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    EntityId::new_v7().as_bytes().as_slice(),
                    so_id.as_bytes().as_slice(),
                    l.product_id.as_bytes().as_slice(),
                    l.ordered_scaled,
                    l.unit_cost_minor,
                    l.discount_bps,
                    l.tax_rate_bps,
                    t.tax_minor,
                    t.total_minor,
                ],
            )?;
        }
        Ok((so_id, doc_no, doc_totals.total_minor))
    })
}

/// Fulfils a Sales Order line from the default warehouse, atomically deducting stock
/// via `stock_movements` (`SALE`) and consuming warehouse-specific FIFO layers.
pub fn fulfil_sales_order_line(
    db: &mut Database,
    business_id: EntityId,
    so_id: EntityId,
    so_item_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    idempotency_key: Option<&str>,
) -> Result<String, StorageError> {
    fulfil_sales_order_line_from_warehouse(
        db,
        business_id,
        so_id,
        so_item_id,
        product_id,
        quantity_scaled,
        idempotency_key,
        None,
    )
}

/// Fulfils a Sales Order line from an explicit warehouse (or default warehouse if `None`),
/// atomically deducting `stock_balances`, `warehouse_stock`, and that warehouse's FIFO layers.
#[allow(clippy::too_many_arguments)]
pub fn fulfil_sales_order_line_from_warehouse(
    db: &mut Database,
    business_id: EntityId,
    so_id: EntityId,
    so_item_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    idempotency_key: Option<&str>,
    warehouse_id: Option<EntityId>,
) -> Result<String, StorageError> {
    if quantity_scaled <= 0 {
        return Err(StorageError::Conflict(
            "Fulfilment quantity must be positive.".to_owned(),
        ));
    }
    db.with_write_tx(|tx| {
        if let Some(key) = idempotency_key {
            let exists: Option<String> = tx
                .query_row(
                    "SELECT doc_number FROM sales_fulfilments WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(doc_no) = exists {
                return Ok(doc_no);
            }
        }

        let resolved_wh_id: Option<Vec<u8>> = if let Some(wid) = warehouse_id {
            let active: Option<i64> = tx
                .query_row(
                    "SELECT is_active FROM warehouses WHERE id = ?1 AND business_id = ?2",
                    params![wid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?;
            match active {
                Some(1) => Some(wid.as_bytes().to_vec()),
                Some(_) => {
                    return Err(StorageError::Conflict(
                        "Cannot fulfil an order from an inactive warehouse.".to_owned(),
                    ));
                }
                None => {
                    return Err(StorageError::Conflict(
                        "Fulfilment warehouse not found for this business.".to_owned(),
                    ));
                }
            }
        } else {
            default_warehouse_id_tx(tx, business_id)?
        };

        let ful_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "SHP", "SHP")?;
        let now = UtcTimestamp::now().epoch_millis();

        tx.execute(
            "INSERT INTO sales_fulfilments (id, business_id, so_id, doc_number, status, dispatch_date_ms, idempotency_key, warehouse_id, created_at)
             VALUES (?1, ?2, ?3, ?4, 'DISPATCHED', ?5, ?6, ?7, ?5)",
            params![
                ful_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                so_id.as_bytes().as_slice(),
                doc_no,
                now,
                idempotency_key,
                resolved_wh_id.as_deref(),
            ],
        )?;
        tx.execute(
            "INSERT INTO sales_fulfilment_items (id, fulfilment_id, so_item_id, product_id, quantity_scaled)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                ful_id.as_bytes().as_slice(),
                so_item_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                quantity_scaled,
            ],
        )?;
        tx.execute(
            "UPDATE sales_order_items
             SET fulfilled_scaled = fulfilled_scaled + ?1,
                 reserved_scaled = MAX(reserved_scaled - ?1, 0)
             WHERE id = ?2",
            params![quantity_scaled, so_item_id.as_bytes().as_slice()],
        )?;

        let remaining: i64 = tx.query_row(
            "SELECT COALESCE(SUM(MAX(ordered_scaled - fulfilled_scaled, 0)), 0) FROM sales_order_items WHERE so_id = ?1",
            [so_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let new_status = if remaining == 0 {
            "FULFILLED"
        } else {
            "PARTIALLY_FULFILLED"
        };
        tx.execute(
            "UPDATE sales_orders SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![new_status, now, so_id.as_bytes().as_slice()],
        )?;

        let neg = Quantity::from_scaled(quantity_scaled).checked_neg()?;
        append_stock_ledger(
            tx,
            business_id,
            product_id,
            MovementType::Sale,
            neg,
            None,
            "FULFILMENT",
            ful_id,
            &doc_no,
            now,
        )?;

        // Decrement warehouse_stock if this warehouse holds a balance for the product.
        if let Some(ref wh_b) = resolved_wh_id {
            let cur_wh_qty: Option<i64> = tx
                .query_row(
                    "SELECT quantity_scaled FROM warehouse_stock WHERE warehouse_id = ?1 AND product_id = ?2",
                    params![wh_b.as_slice(), product_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(q) = cur_wh_qty {
                let next_q = q.saturating_sub(quantity_scaled).max(0);
                tx.execute(
                    "UPDATE warehouse_stock SET quantity_scaled = ?3, updated_at = ?4
                     WHERE warehouse_id = ?1 AND product_id = ?2",
                    params![wh_b.as_slice(), product_id.as_bytes().as_slice(), next_q, now],
                )?;
            }
        }

        // Consume FIFO valuation cost layers strictly from the fulfilling warehouse.
        // If no warehouse-specific layers exist, fall back to legacy unallocated (warehouse_id IS NULL)
        // layers without fabricating warehouse ownership.
        let mut rows: Vec<(Vec<u8>, i64, i64, String)> = Vec::new();
        if let Some(ref wh_b) = resolved_wh_id {
            let mut wh_stmt = tx.prepare(
                "SELECT id, qty_remaining_scaled, unit_cost_minor, currency_code
                 FROM inventory_valuation_layers
                 WHERE business_id = ?1 AND product_id = ?2 AND warehouse_id = ?3
                   AND qty_remaining_scaled > 0
                 ORDER BY received_at ASC, id ASC",
            )?;
            rows = wh_stmt
                .query_map(
                    params![
                        business_id.as_bytes().as_slice(),
                        product_id.as_bytes().as_slice(),
                        wh_b.as_slice()
                    ],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?
                .collect::<Result<Vec<_>, _>>()?;
        }

        if rows.is_empty() {
            let mut layer_stmt = tx.prepare(
                "SELECT id, qty_remaining_scaled, unit_cost_minor, currency_code
                 FROM inventory_valuation_layers
                 WHERE business_id = ?1 AND product_id = ?2 AND warehouse_id IS NULL
                   AND qty_remaining_scaled > 0
                 ORDER BY received_at ASC, id ASC",
            )?;
            rows = layer_stmt
                .query_map(
                    params![
                        business_id.as_bytes().as_slice(),
                        product_id.as_bytes().as_slice()
                    ],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?
                .collect::<Result<Vec<_>, _>>()?;
        }

        if !rows.is_empty() {
            let layers: Vec<ValuationLayer> = rows
                .iter()
                .map(|(_, qty, cost, _)| ValuationLayer {
                    qty_remaining_scaled: *qty,
                    unit_cost_minor: *cost,
                })
                .collect();
            let (_cogs_minor, consumptions) = calculate_fifo_cogs(&layers, quantity_scaled)?;
            for (idx, consumed_scaled) in consumptions {
                let (layer_id_bytes, prev_qty, unit_cost_minor, currency_code) = &rows[idx];
                let new_status = if *prev_qty - consumed_scaled == 0 {
                    "EXHAUSTED"
                } else {
                    "OPEN"
                };
                tx.execute(
                    "UPDATE inventory_valuation_layers
                     SET qty_remaining_scaled = qty_remaining_scaled - ?2,
                         status = CASE WHEN warehouse_id IS NULL THEN 'UNALLOCATED' ELSE ?3 END
                     WHERE id = ?1",
                    params![layer_id_bytes.as_slice(), consumed_scaled, new_status],
                )?;
                tx.execute(
                    "INSERT INTO inventory_valuation_layer_consumptions (
                        id, business_id, fulfilment_id, product_id, layer_id,
                        qty_consumed_scaled, qty_returned_scaled, unit_cost_minor, currency_code, consumed_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8, ?9)",
                    params![
                        EntityId::new_v7().as_bytes().as_slice(),
                        business_id.as_bytes().as_slice(),
                        ful_id.as_bytes().as_slice(),
                        product_id.as_bytes().as_slice(),
                        layer_id_bytes.as_slice(),
                        consumed_scaled,
                        *unit_cost_minor,
                        currency_code,
                        now,
                    ],
                )?;
            }
        }
        Ok(doc_no)
    })
}

/// Issues a sales invoice referencing a sales order and snapshots its line items
/// into `sales_invoice_items` atomically so future catalogue or order edits cannot
/// alter the issued invoice.
pub fn issue_sales_invoice(
    db: &mut Database,
    business_id: EntityId,
    customer_id: Option<EntityId>,
    so_id: Option<EntityId>,
    currency_code: &str,
    total_minor: i64,
    tax_minor: i64,
) -> Result<(EntityId, String), StorageError> {
    let currency = Currency::from_code(currency_code)?;
    let fallback_subtotal = total_minor.saturating_sub(tax_minor).max(0);
    db.with_write_tx(|tx| {
        let (so_customer_id, subtotal, discount, tax, shipping, total) = if let Some(sid) = so_id {
            tx.query_row(
                "SELECT customer_id, subtotal_minor, discount_minor, tax_minor, shipping_minor, total_minor
                 FROM sales_orders WHERE id = ?1 AND business_id = ?2",
                params![sid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| {
                    let cust_bytes: Option<[u8; 16]> = r.get(0)?;
                    let cust_id = cust_bytes.map(EntityId::from_bytes);
                    Ok((
                        cust_id,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()?
            .unwrap_or((
                None,
                fallback_subtotal,
                0,
                tax_minor.max(0),
                0,
                total_minor.max(0),
            ))
        } else {
            (
                None,
                fallback_subtotal,
                0,
                tax_minor.max(0),
                0,
                total_minor.max(0),
            )
        };
        let resolved_customer_id = customer_id.or(so_customer_id);

        let id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "INV", "INV")?;
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO sales_invoices (
                id, business_id, customer_id, so_id, doc_number, status, currency_code,
                subtotal_minor, discount_minor, tax_minor, shipping_minor, total_minor, paid_minor,
                invoice_date_ms, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 'ISSUED', ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12, ?12)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                resolved_customer_id.map(|c| *c.as_bytes()),
                so_id.map(|s| *s.as_bytes()),
                doc_no,
                currency.code(),
                subtotal,
                discount,
                tax,
                shipping,
                total,
                now,
            ],
        )?;

        if let Some(sid) = so_id {
            let mut stmt = tx.prepare(
                "SELECT soi.product_id, p.name, soi.ordered_scaled, soi.unit_price_minor,
                        soi.discount_bps, soi.tax_rate_bps, soi.line_tax_minor, soi.line_total_minor
                 FROM sales_order_items soi
                 INNER JOIN products p ON p.id = soi.product_id
                 WHERE soi.so_id = ?1
                 ORDER BY soi.rowid ASC",
            )?;
            type SnapshotLine = (Vec<u8>, String, i64, i64, i64, i64, i64, i64);
            let lines: Vec<SnapshotLine> = stmt
                .query_map([sid.as_bytes().as_slice()], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            for (
                prod_bytes,
                desc_snap,
                qty_scaled,
                unit_price,
                disc_bps,
                tax_bps,
                line_tax,
                line_total,
            ) in lines
            {
                let item_id = EntityId::new_v7();
                tx.execute(
                    "INSERT INTO sales_invoice_items (
                        id, invoice_id, product_id, description_snap,
                        quantity_scaled, unit_price_minor, discount_bps,
                        tax_rate_bps, line_tax_minor, line_total_minor
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        item_id.as_bytes().as_slice(),
                        id.as_bytes().as_slice(),
                        prod_bytes.as_slice(),
                        desc_snap,
                        qty_scaled,
                        unit_price,
                        disc_bps,
                        tax_bps,
                        line_tax,
                        line_total,
                    ],
                )?;
            }
        }

        Ok((id, doc_no))
    })
}

/// Summary view of a Sales Order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesOrderSummary {
    /// SO UUIDv7.
    pub id: EntityId,
    /// Unique sequential document number (`SO-00001`).
    pub doc_number: String,
    /// Optional customer name.
    pub customer_name: Option<String>,
    /// Status code.
    pub status: String,
    /// Currency code.
    pub currency_code: String,
    /// Total in minor units.
    pub total_minor: i64,
    /// Creation timestamp (UTC ms).
    pub created_at: i64,
}

/// Summary view of a Sales Invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesInvoiceSummary {
    /// Invoice UUIDv7.
    pub id: EntityId,
    /// Unique sequential document number (`INV-00001`).
    pub doc_number: String,
    /// Optional customer name.
    pub customer_name: Option<String>,
    /// Status code.
    pub status: String,
    /// Currency code.
    pub currency_code: String,
    /// Total in minor units.
    pub total_minor: i64,
    /// Paid in minor units.
    pub paid_minor: i64,
    /// Creation timestamp (UTC ms).
    pub created_at: i64,
    /// Optional linked Sales Order UUIDv7.
    pub so_id: Option<EntityId>,
}

/// Lists sales orders for the business.
pub fn list_sales_orders(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SalesOrderSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT so.id, so.doc_number, c.name, so.status, so.currency_code, so.total_minor, so.created_at
         FROM sales_orders so
         LEFT JOIN customers c ON c.id = so.customer_id
         WHERE so.business_id = ?1
         ORDER BY so.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(SalesOrderSummary {
            id: read_id(r.get(0)?)?,
            doc_number: r.get(1)?,
            customer_name: r.get(2)?,
            status: r.get(3)?,
            currency_code: r.get(4)?,
            total_minor: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lists sales invoices for the business.
pub fn list_sales_invoices(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SalesInvoiceSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT si.id, si.doc_number, c.name, si.status, si.currency_code, si.total_minor, si.paid_minor, si.created_at, si.so_id
         FROM sales_invoices si
         LEFT JOIN customers c ON c.id = si.customer_id
         WHERE si.business_id = ?1
         ORDER BY si.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let so_id_b: Option<Vec<u8>> = r.get(8)?;
        Ok(SalesInvoiceSummary {
            id: read_id(r.get(0)?)?,
            doc_number: r.get(1)?,
            customer_name: r.get(2)?,
            status: r.get(3)?,
            currency_code: r.get(4)?,
            total_minor: r.get(5)?,
            paid_minor: r.get(6)?,
            created_at: r.get(7)?,
            so_id: so_id_b.map(read_id).transpose()?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Records an idempotent customer payment against a `sales_invoices` record.
#[allow(clippy::too_many_arguments)]
pub fn record_sales_invoice_payment(
    db: &mut Database,
    business_id: EntityId,
    invoice_id: EntityId,
    method: &str,
    currency_code: &str,
    amount_minor: i64,
    external_ref: Option<&str>,
    idempotency_key: Option<&str>,
) -> Result<String, StorageError> {
    if amount_minor <= 0 {
        return Err(StorageError::Conflict(
            "Payment amount must be positive.".to_owned(),
        ));
    }
    let currency = Currency::from_code(currency_code)?;
    db.with_write_tx(|tx| {
        if let Some(key) = idempotency_key {
            let exists: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT id FROM payments WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_some() {
                let status: String = tx.query_row(
                    "SELECT status FROM sales_invoices WHERE id = ?1",
                    [invoice_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )?;
                return Ok(status);
            }
        }

        let (total_minor, paid_minor): (i64, i64) = tx.query_row(
            "SELECT total_minor, paid_minor FROM sales_invoices WHERE id = ?1 AND business_id = ?2",
            params![
                invoice_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let new_paid = paid_minor.saturating_add(amount_minor);
        if new_paid > total_minor {
            return Err(StorageError::Conflict(
                "Payment exceeds invoice outstanding balance.".to_owned(),
            ));
        }

        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO payments (
                id, business_id, direction, reference_type, reference_id,
                method, currency_code, amount_minor, external_ref, idempotency_key, created_at
             ) VALUES (?1, ?2, 'IN', 'SALE', ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                invoice_id.as_bytes().as_slice(),
                method,
                currency.code(),
                amount_minor,
                external_ref,
                idempotency_key,
                now,
            ],
        )?;
        let status = if new_paid >= total_minor {
            "PAID"
        } else {
            "PARTIALLY_PAID"
        };
        tx.execute(
            "UPDATE sales_invoices SET paid_minor = ?1, status = ?2 WHERE id = ?3",
            params![new_paid, status, invoice_id.as_bytes().as_slice()],
        )?;
        Ok(status.to_owned())
    })
}

// ============================================================================
// Purchase Requisitions
// ============================================================================

/// Summary view of a Purchase Requisition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequisitionSummary {
    /// Requisition UUIDv7.
    pub id: EntityId,
    /// Unique sequential doc number (`PR-00001`).
    pub doc_number: String,
    /// Status (`DRAFT`, `SUBMITTED`, `APPROVED`, `REJECTED`, `CONVERTED`).
    pub status: String,
    /// Business justification.
    pub justification: Option<String>,
    /// Creation timestamp (UTC ms).
    pub created_at: i64,
}

/// Creates a purchase requisition with a requested product line.
pub fn create_requisition(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    justification: Option<&str>,
) -> Result<RequisitionSummary, StorageError> {
    if quantity_scaled <= 0 {
        return Err(StorageError::Conflict(
            "Requisition quantity must be positive.".to_owned(),
        ));
    }
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "PR", "PR")?;
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO purchase_requisitions (id, business_id, doc_number, status, justification, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'DRAFT', ?4, ?5, ?5)",
            params![id.as_bytes().as_slice(), business_id.as_bytes().as_slice(), doc_no, justification, now],
        )?;
        tx.execute(
            "INSERT INTO purchase_requisition_items (id, requisition_id, product_id, quantity_scaled)
             VALUES (?1, ?2, ?3, ?4)",
            params![EntityId::new_v7().as_bytes().as_slice(), id.as_bytes().as_slice(), product_id.as_bytes().as_slice(), quantity_scaled],
        )?;
        Ok(RequisitionSummary {
            id,
            doc_number: doc_no,
            status: "DRAFT".to_owned(),
            justification: justification.map(str::to_owned),
            created_at: now,
        })
    })
}

/// Updates a requisition's status (`SUBMITTED`, `APPROVED`, `REJECTED`, `CONVERTED`).
pub fn update_requisition_status(
    db: &mut Database,
    business_id: EntityId,
    req_id: EntityId,
    new_status: &str,
) -> Result<(), StorageError> {
    let valid = matches!(
        new_status,
        "SUBMITTED" | "APPROVED" | "REJECTED" | "CONVERTED"
    );
    if !valid {
        return Err(StorageError::Conflict(
            "Invalid requisition status.".to_owned(),
        ));
    }
    db.with_write_tx(|tx| {
        let now = UtcTimestamp::now().epoch_millis();
        let changed = tx.execute(
            "UPDATE purchase_requisitions SET status = ?1, updated_at = ?2 WHERE id = ?3 AND business_id = ?4",
            params![new_status, now, req_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Requisition not found.".to_owned()));
        }
        Ok(())
    })
}

/// Lists purchase requisitions for the business.
pub fn list_requisitions(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<RequisitionSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, doc_number, status, justification, created_at
         FROM purchase_requisitions WHERE business_id = ?1 ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(RequisitionSummary {
            id: read_id(r.get(0)?)?,
            doc_number: r.get(1)?,
            status: r.get(2)?,
            justification: r.get(3)?,
            created_at: r.get(4)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

// ============================================================================
// GRNs & Purchase Returns
// ============================================================================

/// Summary view of a Goods Received Note line for return selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrnItemSummary {
    /// GRN UUIDv7.
    pub grn_id: EntityId,
    /// GRN document number.
    pub grn_number: String,
    /// GRN item UUIDv7.
    pub grn_item_id: EntityId,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product name.
    pub product_name: String,
    /// Accepted quantity scaled.
    pub accepted_scaled: i64,
    /// Already returned quantity scaled.
    pub returned_scaled: i64,
    /// Parent Purchase Order UUIDv7.
    pub po_id: EntityId,
}

/// Lists GRN items with remaining returnable quantities.
pub fn list_grn_items(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<GrnItemSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT g.id, g.doc_number, gi.id, gi.product_id, p.name, gi.accepted_scaled, gi.returned_scaled, g.po_id
         FROM goods_receipt_items gi
         INNER JOIN goods_receipts g ON g.id = gi.grn_id
         INNER JOIN products p ON p.id = gi.product_id
         WHERE g.business_id = ?1
         ORDER BY g.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(GrnItemSummary {
            grn_id: read_id(r.get(0)?)?,
            grn_number: r.get(1)?,
            grn_item_id: read_id(r.get(2)?)?,
            product_id: read_id(r.get(3)?)?,
            product_name: r.get(4)?,
            accepted_scaled: r.get(5)?,
            returned_scaled: r.get(6)?,
            po_id: read_id(r.get(7)?)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Records a Purchase Return against a GRN item, deducting stock via `SUPPLIER_RETURN`.
#[allow(clippy::too_many_arguments)]
pub fn create_purchase_return(
    db: &mut Database,
    business_id: EntityId,
    grn_item_id: EntityId,
    quantity_scaled: i64,
    unit_cost_minor: i64,
    reason: &str,
    idempotency_key: Option<&str>,
) -> Result<String, StorageError> {
    create_purchase_return_with_invoice(
        db,
        business_id,
        grn_item_id,
        quantity_scaled,
        unit_cost_minor,
        reason,
        idempotency_key,
        None,
    )
}

/// Records a Purchase Return against a GRN item with an optional explicit `original_invoice_id`.
///
/// Safety rule: when multiple non-cancelled purchase invoices exist for the same Purchase Order
/// and `original_invoice_id` is `None`, the return is **rejected** rather than silently
/// selecting the latest invoice.
#[allow(clippy::too_many_arguments)]
pub fn create_purchase_return_with_invoice(
    db: &mut Database,
    business_id: EntityId,
    grn_item_id: EntityId,
    quantity_scaled: i64,
    unit_cost_minor: i64,
    reason: &str,
    idempotency_key: Option<&str>,
    original_invoice_id: Option<EntityId>,
) -> Result<String, StorageError> {
    if quantity_scaled <= 0 {
        return Err(StorageError::Conflict(
            "Return quantity must be positive.".to_owned(),
        ));
    }
    if reason.trim().is_empty() {
        return Err(StorageError::Conflict(
            "Return reason is required.".to_owned(),
        ));
    }
    db.with_write_tx(|tx| {
        if let Some(key) = idempotency_key {
            let exists: Option<String> = tx
                .query_row(
                    "SELECT doc_number FROM purchase_returns WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(doc_no) = exists {
                return Ok(doc_no);
            }
        }

        let (grn_id_b, supplier_id_b, product_id_b, accepted, returned, currency_code, po_unit_cost): (
            Vec<u8>,
            Vec<u8>,
            Vec<u8>,
            i64,
            i64,
            String,
            i64,
        ) = tx.query_row(
            "SELECT g.id, g.supplier_id, gi.product_id, gi.accepted_scaled, gi.returned_scaled,
                    COALESCE(po.currency_code, b.default_currency),
                    COALESCE(poi.unit_cost_minor, 0)
             FROM goods_receipt_items gi
             INNER JOIN goods_receipts g ON g.id = gi.grn_id
             LEFT JOIN purchase_order_items poi ON poi.id = gi.po_item_id
             LEFT JOIN purchase_orders po ON po.id = g.po_id
             INNER JOIN businesses b ON b.id = g.business_id
             WHERE gi.id = ?1 AND g.business_id = ?2",
            params![grn_item_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )?;
        let eligible = accepted.saturating_sub(returned);
        if quantity_scaled > eligible {
            return Err(StorageError::Conflict(
                "Return quantity exceeds remaining received quantity.".to_owned(),
            ));
        }

        let grn_id = read_id(grn_id_b)?;
        let product_id = read_id(product_id_b)?;
        let effective_unit_cost = if unit_cost_minor > 0 {
            unit_cost_minor
        } else {
            po_unit_cost.max(0)
        };
        let line_total = i64::try_from(
            (i128::from(quantity_scaled) * i128::from(effective_unit_cost)) / 10_000,
        )
        .unwrap_or(0);
        let ret_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "PRET", "PRET")?;
        let now = UtcTimestamp::now().epoch_millis();

        // Resolve exact original purchase invoice — NEVER silently pick the latest invoice!
        let linked_pinv: Option<(Vec<u8>, i64, i64)> = if let Some(explicit_id) = original_invoice_id {
            let row: Option<(Vec<u8>, i64, i64)> = tx
                .query_row(
                    "SELECT pi.id, pi.total_minor, pi.tax_minor
                     FROM goods_receipts g
                     INNER JOIN purchase_invoices pi ON pi.id = ?3 AND pi.po_id = g.po_id AND pi.business_id = g.business_id
                     WHERE g.id = ?1 AND g.business_id = ?2 AND pi.status != 'CANCELLED'",
                    params![
                        grn_id.as_bytes().as_slice(),
                        business_id.as_bytes().as_slice(),
                        explicit_id.as_bytes().as_slice()
                    ],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if row.is_none() {
                return Err(StorageError::Conflict(
                    "Specified original purchase invoice was not found, is cancelled, or does not belong to this GRN's purchase order."
                        .to_owned(),
                ));
            }
            row
        } else {
            let mut pinv_stmt = tx.prepare(
                "SELECT pi.id, pi.total_minor, pi.tax_minor
                 FROM goods_receipts g
                 INNER JOIN purchase_invoices pi ON pi.po_id = g.po_id AND pi.business_id = g.business_id
                 WHERE g.id = ?1 AND g.business_id = ?2 AND pi.status != 'CANCELLED'
                 LIMIT 2",
            )?;
            let candidates: Vec<(Vec<u8>, i64, i64)> = pinv_stmt
                .query_map(
                    params![grn_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?
                .collect::<Result<Vec<_>, _>>()?;
            if candidates.len() > 1 {
                return Err(StorageError::Conflict(
                    "Multiple purchase invoices exist for this purchase order. Specify the exact original_invoice_id to prevent reversing input tax from the wrong invoice."
                        .to_owned(),
                ));
            }
            candidates.into_iter().next()
        };

        let (original_pinv_b, tax_minor, taxable_minor, credit_total_minor): (
            Option<Vec<u8>>,
            i64,
            i64,
            i64,
        ) = if let Some((pinv_b, inv_total, inv_tax)) = linked_pinv {
            let inv_net = inv_total.saturating_sub(inv_tax);
            if inv_tax > 0 && inv_net > 0 && line_total > 0 {
                let (already_taxable, already_tax): (i64, i64) = tx.query_row(
                    "SELECT COALESCE(SUM(taxable_minor), 0), COALESCE(SUM(tax_minor), 0)
                     FROM purchase_returns
                     WHERE business_id = ?1 AND original_invoice_id = ?2",
                    params![business_id.as_bytes().as_slice(), pinv_b.as_slice()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                let rem_tax = inv_tax.saturating_sub(already_tax).max(0);
                let rem_net = inv_net.saturating_sub(already_taxable).max(0);
                let rev_tax = if line_total >= rem_net && rem_net > 0 {
                    rem_tax
                } else {
                    let num = i128::from(line_total) * i128::from(inv_tax)
                        + i128::from(inv_net) / 2;
                    i64::try_from(num / i128::from(inv_net))
                        .unwrap_or(0)
                        .clamp(0, rem_tax)
                };
                (
                    Some(pinv_b),
                    rev_tax,
                    line_total,
                    line_total.saturating_add(rev_tax),
                )
            } else {
                (Some(pinv_b), 0, line_total, line_total)
            }
        } else {
            (None, 0, line_total, line_total)
        };

        tx.execute(
            "INSERT INTO purchase_returns (id, business_id, grn_id, supplier_id, doc_number, currency_code, credit_total_minor, original_invoice_id, tax_minor, taxable_minor, reason, idempotency_key, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                ret_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                grn_id.as_bytes().as_slice(),
                supplier_id_b.as_slice(),
                doc_no,
                currency_code,
                credit_total_minor,
                original_pinv_b.as_deref(),
                tax_minor,
                taxable_minor,
                reason.trim(),
                idempotency_key,
                now,
            ],
        )?;

        if let Some(ref pinv_b) = original_pinv_b
            && tax_minor > 0
        {
            let mut comp_stmt = tx.prepare(
                "SELECT component_code, component_label, rate_bps, tax_minor
                 FROM tax_breakdown_lines
                 WHERE business_id = ?1 AND document_type = 'PURCHASE_INVOICE' AND document_id = ?2
                 ORDER BY rowid ASC",
            )?;
            let comps: Vec<(String, String, i64, i64)> = comp_stmt
                .query_map(
                    params![business_id.as_bytes().as_slice(), pinv_b.as_slice()],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?
                .collect::<Result<Vec<_>, _>>()?;
            let comp_sum: i64 = comps.iter().map(|c| c.3.max(0)).sum();
            if comp_sum > 0 {
                let mut allocated = 0i64;
                for (i, (code, label, rate_bps, c_tax)) in comps.iter().enumerate() {
                    let share = if i + 1 == comps.len() {
                        tax_minor.saturating_sub(allocated).max(0)
                    } else {
                        let num = i128::from(tax_minor) * i128::from((*c_tax).max(0))
                            + i128::from(comp_sum) / 2;
                        i64::try_from(num / i128::from(comp_sum))
                            .unwrap_or(0)
                            .min(tax_minor.saturating_sub(allocated).max(0))
                    };
                    allocated = allocated.saturating_add(share);
                    tx.execute(
                        "INSERT INTO return_tax_snapshot_lines (
                            id, business_id, return_type, return_id, original_invoice_id,
                            component_code, component_label, rate_bps, reversed_tax_minor,
                            currency_code, created_at
                         ) VALUES (?1, ?2, 'PURCHASE_RETURN', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                        params![
                            EntityId::new_v7().as_bytes().as_slice(),
                            business_id.as_bytes().as_slice(),
                            ret_id.as_bytes().as_slice(),
                            pinv_b.as_slice(),
                            code,
                            label,
                            rate_bps,
                            share,
                            currency_code,
                            now,
                        ],
                    )?;
                }
            }
        }
        tx.execute(
            "INSERT INTO purchase_return_items (id, return_id, grn_item_id, product_id, quantity_scaled, unit_cost_minor, line_total_minor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                ret_id.as_bytes().as_slice(),
                grn_item_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                quantity_scaled,
                effective_unit_cost,
                line_total,
            ],
        )?;
        tx.execute(
            "UPDATE goods_receipt_items SET returned_scaled = returned_scaled + ?1 WHERE id = ?2",
            params![quantity_scaled, grn_item_id.as_bytes().as_slice()],
        )?;

        let neg = Quantity::from_scaled(quantity_scaled).checked_neg()?;
        append_stock_ledger(
            tx,
            business_id,
            product_id,
            MovementType::SupplierReturn,
            neg,
            Some(effective_unit_cost),
            "PURCHASE_RETURN",
            ret_id,
            &doc_no,
            now,
        )?;
        Ok(doc_no)
    })
}

// ============================================================================
// Supplier Invoices & 3-Way Matching
// ============================================================================

/// Summary view of a supplier purchase invoice with 3-way match status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseInvoiceSummary {
    /// Invoice UUIDv7.
    pub id: EntityId,
    /// Internal doc number (`PINV-00001`).
    pub doc_number: String,
    /// Supplier's external invoice number.
    pub supplier_invoice_no: String,
    /// Supplier name.
    pub supplier_name: String,
    /// Payment status.
    pub status: String,
    /// 3-way match status (`MATCHED`, `QTY_MISMATCH`, `PRICE_MISMATCH`, `UNMATCHED`).
    pub match_status: String,
    /// Currency code.
    pub currency_code: String,
    /// Total minor units.
    pub total_minor: i64,
    /// Paid minor units.
    pub paid_minor: i64,
    /// Optional linked Purchase Order UUIDv7.
    pub po_id: Option<EntityId>,
}

/// Registers a supplier invoice and computes automatic 3-way match status (PO <-> GRN <-> Invoice).
#[allow(clippy::too_many_arguments)]
pub fn create_purchase_invoice(
    db: &mut Database,
    business_id: EntityId,
    supplier_id: EntityId,
    po_id: Option<EntityId>,
    supplier_invoice_no: &str,
    currency_code: &str,
    total_minor: i64,
    tax_minor: i64,
) -> Result<PurchaseInvoiceSummary, StorageError> {
    let inv_no = supplier_invoice_no.trim();
    if inv_no.is_empty() {
        return Err(StorageError::Conflict(
            "Supplier invoice number is required.".to_owned(),
        ));
    }
    let currency = Currency::from_code(currency_code)?;
    let subtotal = total_minor.saturating_sub(tax_minor).max(0);

    db.with_write_tx(|tx| {
        let match_status = if let Some(pid) = po_id {
            let po_row: Option<(i64, i64, i64)> = tx
                .query_row(
                    "SELECT po.total_minor,
                            COALESCE((SELECT SUM(ordered_scaled) FROM purchase_order_items WHERE po_id = po.id), 0),
                            COALESCE((SELECT SUM(received_scaled) FROM purchase_order_items WHERE po_id = po.id), 0)
                     FROM purchase_orders po WHERE po.id = ?1 AND po.business_id = ?2",
                    params![pid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            match po_row {
                Some((_, ordered, received)) if received < ordered => "QTY_MISMATCH",
                Some((po_total, _, _)) if po_total != total_minor => "PRICE_MISMATCH",
                Some(_) => "MATCHED",
                None => "UNMATCHED",
            }
        } else {
            "UNMATCHED"
        };

        let id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "PINV", "PINV")?;
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO purchase_invoices (
                id, business_id, supplier_id, po_id, doc_number, supplier_invoice_no,
                status, match_status, currency_code, subtotal_minor, discount_minor,
                tax_minor, shipping_minor, total_minor, paid_minor, invoice_date_ms, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'APPROVED', ?7, ?8, ?9, 0, ?10, 0, ?11, 0, ?12, ?12)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                supplier_id.as_bytes().as_slice(),
                po_id.map(|p| *p.as_bytes()),
                doc_no,
                inv_no,
                match_status,
                currency.code(),
                subtotal,
                tax_minor.max(0),
                total_minor.max(0),
                now,
            ],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                StorageError::Conflict("Duplicate supplier invoice number for this supplier.".to_owned())
            } else {
                StorageError::Sqlite(e)
            }
        })?;

        let supplier_name: String = tx.query_row(
            "SELECT name FROM suppliers WHERE id = ?1",
            [supplier_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        Ok(PurchaseInvoiceSummary {
            id,
            doc_number: doc_no,
            supplier_invoice_no: inv_no.to_owned(),
            supplier_name,
            status: "APPROVED".to_owned(),
            match_status: match_status.to_owned(),
            currency_code: currency.code().to_owned(),
            total_minor: total_minor.max(0),
            paid_minor: 0,
            po_id,
        })
    })
}

/// Lists supplier invoices with 3-way match status.
pub fn list_purchase_invoices(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<PurchaseInvoiceSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT pi.id, pi.doc_number, pi.supplier_invoice_no, s.name, pi.status, pi.match_status,
                pi.currency_code, pi.total_minor, pi.paid_minor, pi.po_id
         FROM purchase_invoices pi
         INNER JOIN suppliers s ON s.id = pi.supplier_id
         WHERE pi.business_id = ?1
         ORDER BY pi.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let po_id_b: Option<Vec<u8>> = r.get(9)?;
        Ok(PurchaseInvoiceSummary {
            id: read_id(r.get(0)?)?,
            doc_number: r.get(1)?,
            supplier_invoice_no: r.get(2)?,
            supplier_name: r.get(3)?,
            status: r.get(4)?,
            match_status: r.get(5)?,
            currency_code: r.get(6)?,
            total_minor: r.get(7)?,
            paid_minor: r.get(8)?,
            po_id: po_id_b.map(read_id).transpose()?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

// ============================================================================
// Sales Returns live in crate::commerce_returns.
