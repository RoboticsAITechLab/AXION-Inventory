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

fn read_id(bytes: Vec<u8>) -> Result<EntityId, rusqlite::Error> {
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

fn next_doc_number(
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
fn append_stock_ledger(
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

/// Records a Goods Received Note (GRN), updating PO progress and appending
/// immutable `PURCHASE_RECEIPT` movements to the existing stock ledger.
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

        let supplier_id: Vec<u8> = tx.query_row(
            "SELECT supplier_id FROM purchase_orders WHERE id = ?1 AND business_id = ?2",
            params![po_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let grn_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "GRN", "GRN")?;
        let now = UtcTimestamp::now().epoch_millis();

        tx.execute(
            "INSERT INTO goods_receipts (id, business_id, po_id, supplier_id, doc_number, supplier_delivery_ref, delivery_date_ms, idempotency_key, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?7)",
            params![
                grn_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                po_id.as_bytes().as_slice(),
                supplier_id.as_slice(),
                doc_no,
                delivery_ref,
                now,
                idempotency_key,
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

        // Record a real FIFO valuation cost layer atomically with the GRN receipt.
        let po_currency: String = tx.query_row(
            "SELECT currency_code FROM purchase_orders WHERE id = ?1",
            [po_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let layer_id = EntityId::new_v7();
        tx.execute(
            "INSERT INTO inventory_valuation_layers (
                id, business_id, product_id, movement_id, qty_received_scaled, qty_remaining_scaled,
                unit_cost_minor, currency_code, received_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, ?8)",
            params![
                layer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                mov_id.as_bytes().as_slice(),
                accepted_scaled,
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

/// Fulfils a Sales Order line, atomically deducting stock via `stock_movements` (`SALE`).
pub fn fulfil_sales_order_line(
    db: &mut Database,
    business_id: EntityId,
    so_id: EntityId,
    so_item_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    idempotency_key: Option<&str>,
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

        let ful_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "SHP", "SHP")?;
        let now = UtcTimestamp::now().epoch_millis();

        tx.execute(
            "INSERT INTO sales_fulfilments (id, business_id, so_id, doc_number, status, dispatch_date_ms, idempotency_key, created_at)
             VALUES (?1, ?2, ?3, ?4, 'DISPATCHED', ?5, ?6, ?5)",
            params![
                ful_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                so_id.as_bytes().as_slice(),
                doc_no,
                now,
                idempotency_key,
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

        // Consume FIFO valuation cost layers atomically with the stock ledger deduction.
        // If layers exist for this product, they MUST cover `quantity_scaled`; otherwise
        // we fail the transaction explicitly rather than fabricating FIFO COGS.
        let mut layer_stmt = tx.prepare(
            "SELECT id, qty_remaining_scaled, unit_cost_minor, currency_code
             FROM inventory_valuation_layers
             WHERE business_id = ?1 AND product_id = ?2 AND qty_remaining_scaled > 0
             ORDER BY received_at ASC, id ASC",
        )?;
        let rows: Vec<(Vec<u8>, i64, i64, String)> = layer_stmt
            .query_map(
                params![business_id.as_bytes().as_slice(), product_id.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        drop(layer_stmt);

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
                let (layer_id_bytes, _, unit_cost_minor, currency_code) = &rows[idx];
                tx.execute(
                    "UPDATE inventory_valuation_layers
                     SET qty_remaining_scaled = qty_remaining_scaled - ?2
                     WHERE id = ?1",
                    params![layer_id_bytes.as_slice(), consumed_scaled],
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

/// Issues a sales invoice referencing a sales order (immutable once issued).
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
    let subtotal = total_minor.saturating_sub(tax_minor).max(0);
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "INV", "INV")?;
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO sales_invoices (
                id, business_id, customer_id, so_id, doc_number, status, currency_code,
                subtotal_minor, discount_minor, tax_minor, shipping_minor, total_minor, paid_minor,
                invoice_date_ms, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 'ISSUED', ?6, ?7, 0, ?8, 0, ?9, 0, ?10, ?10)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                customer_id.map(|c| *c.as_bytes()),
                so_id.map(|s| *s.as_bytes()),
                doc_no,
                currency.code(),
                subtotal,
                tax_minor.max(0),
                total_minor.max(0),
                now,
            ],
        )?;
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
        "SELECT si.id, si.doc_number, c.name, si.status, si.currency_code, si.total_minor, si.paid_minor, si.created_at
         FROM sales_invoices si
         LEFT JOIN customers c ON c.id = si.customer_id
         WHERE si.business_id = ?1
         ORDER BY si.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(SalesInvoiceSummary {
            id: read_id(r.get(0)?)?,
            doc_number: r.get(1)?,
            customer_name: r.get(2)?,
            status: r.get(3)?,
            currency_code: r.get(4)?,
            total_minor: r.get(5)?,
            paid_minor: r.get(6)?,
            created_at: r.get(7)?,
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
}

/// Lists GRN items with remaining returnable quantities.
pub fn list_grn_items(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<GrnItemSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT g.id, g.doc_number, gi.id, gi.product_id, p.name, gi.accepted_scaled, gi.returned_scaled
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

        let (grn_id_b, supplier_id_b, product_id_b, accepted, returned): (Vec<u8>, Vec<u8>, Vec<u8>, i64, i64) = tx.query_row(
            "SELECT g.id, g.supplier_id, gi.product_id, gi.accepted_scaled, gi.returned_scaled
             FROM goods_receipt_items gi
             INNER JOIN goods_receipts g ON g.id = gi.grn_id
             WHERE gi.id = ?1 AND g.business_id = ?2",
            params![grn_item_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let eligible = accepted.saturating_sub(returned);
        if quantity_scaled > eligible {
            return Err(StorageError::Conflict(
                "Return quantity exceeds remaining received quantity.".to_owned(),
            ));
        }

        let grn_id = read_id(grn_id_b)?;
        let product_id = read_id(product_id_b)?;
        let line_total = i64::try_from(
            (i128::from(quantity_scaled) * i128::from(unit_cost_minor.max(0))) / 10_000,
        )
        .unwrap_or(0);
        let ret_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "PRET", "PRET")?;
        let now = UtcTimestamp::now().epoch_millis();

        tx.execute(
            "INSERT INTO purchase_returns (id, business_id, grn_id, supplier_id, doc_number, currency_code, credit_total_minor, reason, idempotency_key, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'INR', ?6, ?7, ?8, ?9)",
            params![
                ret_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                grn_id.as_bytes().as_slice(),
                supplier_id_b.as_slice(),
                doc_no,
                line_total,
                reason.trim(),
                idempotency_key,
                now,
            ],
        )?;
        tx.execute(
            "INSERT INTO purchase_return_items (id, return_id, grn_item_id, product_id, quantity_scaled, unit_cost_minor, line_total_minor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                ret_id.as_bytes().as_slice(),
                grn_item_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                quantity_scaled,
                unit_cost_minor.max(0),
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
            Some(unit_cost_minor.max(0)),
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
                pi.currency_code, pi.total_minor, pi.paid_minor
         FROM purchase_invoices pi
         INNER JOIN suppliers s ON s.id = pi.supplier_id
         WHERE pi.business_id = ?1
         ORDER BY pi.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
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
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

// ============================================================================
// Sales Returns (with Restock Flag & Refund)
// ============================================================================

/// Summary view of a sales return & refund.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesReturnSummary {
    /// Return UUIDv7.
    pub id: EntityId,
    /// Return doc number (`SRET-00001`).
    pub doc_number: String,
    /// Product name.
    pub product_name: String,
    /// Quantity returned scaled.
    pub quantity_scaled: i64,
    /// Refund amount minor units.
    pub refund_minor: i64,
    /// Whether item was returned to sellable stock.
    pub restocked: bool,
    /// Reason text.
    pub reason: Option<String>,
    /// Created timestamp (UTC ms).
    pub created_at: i64,
    /// Original fulfilment document number when FIFO-traced.
    pub fulfilment_doc_no: Option<String>,
    /// Original customer name when linked to a sales order.
    pub customer_name: Option<String>,
}

/// Eligible sales fulfilment line with remaining returnable quantity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnableFulfilmentLine {
    /// Fulfilment UUIDv7.
    pub fulfilment_id: EntityId,
    /// Fulfilment document number (e.g. `SHP-00001`).
    pub fulfilment_doc_no: String,
    /// Original sales order document number (e.g. `SO-00001`).
    pub so_doc_no: String,
    /// Customer display name (or `Walk-in Customer`).
    pub customer_name: String,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Fulfilment dispatch timestamp (UTC ms).
    pub fulfilled_at_ms: i64,
    /// Originally fulfilled quantity scaled by 10,000.
    pub fulfilled_scaled: i64,
    /// Previously returned quantity scaled by 10,000.
    pub returned_scaled: i64,
    /// Remaining returnable quantity scaled by 10,000.
    pub remaining_returnable_scaled: i64,
    /// Whether this fulfilment line has traced FIFO cost-layer consumptions.
    pub has_fifo_trace: bool,
}

/// Records a sales return with optional restocking (`CUSTOMER_RETURN` only if `restock == true`)
/// and an immutable refund row. Delegates to `create_sales_return_for_fulfilment` without
/// historical FIFO layer linkage (does not invent historical costs or modify arbitrary layers).
#[allow(clippy::too_many_arguments)]
pub fn create_sales_return(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    refund_minor: i64,
    refund_method: &str,
    restock: bool,
    reason: &str,
) -> Result<String, StorageError> {
    create_sales_return_for_fulfilment(
        db,
        business_id,
        product_id,
        quantity_scaled,
        refund_minor,
        refund_method,
        restock,
        reason,
        None,
        None,
    )
}

/// Records a sales return optionally linked to a specific `sales_fulfilments` record.
/// When `restock == true` and `fulfilment_id` is supplied:
/// - Restores exact consumed FIFO cost layers in LIFO order within that fulfilment so
///   historical FIFO unit costs remain exact across full and partial returns.
/// - Rejects returns exceeding the fulfilment's remaining returnable quantity and rolls back atomically.
/// - Rejects duplicate calls sharing the same `idempotency_key` by returning the original return doc number.
///
/// When `fulfilment_id` is `None` or has no traced consumption rows, stock is restocked without
/// inventing historical FIFO costs or mutating arbitrary layers.
#[allow(clippy::too_many_arguments)]
pub fn create_sales_return_for_fulfilment(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    refund_minor: i64,
    refund_method: &str,
    restock: bool,
    reason: &str,
    fulfilment_id: Option<EntityId>,
    idempotency_key: Option<&str>,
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
    let clean_idem = idempotency_key.map(str::trim).filter(|s| !s.is_empty());

    db.with_write_tx(|tx| {
        if let Some(key) = clean_idem {
            let existing: Option<String> = tx
                .query_row(
                    "SELECT r.document_number
                     FROM inventory_valuation_layer_returns lr
                     INNER JOIN returns r ON r.id = lr.return_id
                     WHERE lr.business_id = ?1 AND lr.idempotency_key = ?2
                     LIMIT 1",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(doc_no) = existing {
                return Ok(doc_no);
            }
        }

        let now = UtcTimestamp::now().epoch_millis();
        let ret_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "SRET", "SRET")?;

        let biz_currency: String = tx
            .query_row(
                "SELECT base_currency_code FROM businesses WHERE id = ?1",
                [business_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| "USD".to_owned());

        // Link to an existing sale record if available, or create a minimal reference shell.
        let sale_id: Vec<u8> = match tx
            .query_row(
                "SELECT id FROM sales WHERE business_id = ?1 ORDER BY created_at DESC LIMIT 1",
                [business_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?
        {
            Some(existing) => existing,
            None => {
                let sid = EntityId::new_v7();
                let sdoc = next_doc_number(tx, business_id, "SALE", "SALE")?;
                tx.execute(
                    "INSERT INTO sales (id, business_id, document_number, status, currency_code, subtotal_minor, discount_minor, tax_minor, total_minor, finalized_at, created_at)
                     VALUES (?1, ?2, ?3, 'FINALIZED', ?4, ?5, 0, 0, ?5, ?6, ?6)",
                    params![sid.as_bytes().as_slice(), business_id.as_bytes().as_slice(), sdoc, biz_currency, refund_minor.max(0), now],
                )?;
                sid.as_bytes().to_vec()
            }
        };
        let sale_item_id: Vec<u8> = match tx
            .query_row(
                "SELECT id FROM sale_items WHERE sale_id = ?1 LIMIT 1",
                [sale_id.as_slice()],
                |r| r.get(0),
            )
            .optional()?
        {
            Some(existing) => existing,
            None => {
                let si_id = EntityId::new_v7();
                let (sku, pname): (String, String) = tx.query_row(
                    "SELECT sku, name FROM products WHERE id = ?1",
                    [product_id.as_bytes().as_slice()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                tx.execute(
                    "INSERT INTO sale_items (id, sale_id, product_id, sku_snapshot, product_name_snapshot, quantity_scaled, unit_price_minor, unit_cost_snapshot_minor, discount_minor, tax_rate_bps, line_tax_minor, line_total_minor)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, 0, 0, 0, ?7)",
                    params![si_id.as_bytes().as_slice(), sale_id.as_slice(), product_id.as_bytes().as_slice(), sku, pname, quantity_scaled, refund_minor.max(0)],
                )?;
                si_id.as_bytes().to_vec()
            }
        };

        tx.execute(
            "INSERT INTO returns (id, business_id, sale_id, document_number, reason, currency_code, total_return_minor, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![ret_id.as_bytes().as_slice(), business_id.as_bytes().as_slice(), sale_id.as_slice(), doc_no, reason.trim(), biz_currency, refund_minor.max(0), now],
        )?;
        tx.execute(
            "INSERT INTO return_items (id, return_id, sale_item_id, product_id, quantity_scaled, refund_minor, restock_flag)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                ret_id.as_bytes().as_slice(),
                sale_item_id.as_slice(),
                product_id.as_bytes().as_slice(),
                quantity_scaled,
                refund_minor.max(0),
                i64::from(restock),
            ],
        )?;
        if refund_minor > 0 {
            tx.execute(
                "INSERT INTO refunds (id, business_id, return_id, method, currency_code, amount_minor, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![EntityId::new_v7().as_bytes().as_slice(), business_id.as_bytes().as_slice(), ret_id.as_bytes().as_slice(), refund_method, biz_currency, refund_minor, now],
            )?;
        }
        if restock {
            let mut restock_unit_cost: Option<i64> = None;

            if let Some(ful_id) = fulfilment_id {
                let mut c_stmt = tx.prepare(
                    "SELECT id, layer_id, qty_consumed_scaled - qty_returned_scaled, unit_cost_minor, currency_code
                     FROM inventory_valuation_layer_consumptions
                     WHERE business_id = ?1 AND fulfilment_id = ?2 AND product_id = ?3
                       AND (qty_consumed_scaled - qty_returned_scaled) > 0
                     ORDER BY consumed_at DESC, id DESC",
                )?;
                type ConsumptionRow = (Vec<u8>, Vec<u8>, i64, i64, String);
                let consumptions: Vec<ConsumptionRow> = c_stmt
                    .query_map(
                        params![
                            business_id.as_bytes().as_slice(),
                            ful_id.as_bytes().as_slice(),
                            product_id.as_bytes().as_slice()
                        ],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                    )?
                    .collect::<Result<Vec<_>, _>>()?;
                drop(c_stmt);

                let total_traced_rows: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM inventory_valuation_layer_consumptions
                     WHERE business_id = ?1 AND fulfilment_id = ?2 AND product_id = ?3",
                    params![
                        business_id.as_bytes().as_slice(),
                        ful_id.as_bytes().as_slice(),
                        product_id.as_bytes().as_slice()
                    ],
                    |r| r.get(0),
                )?;

                if total_traced_rows > 0 && consumptions.is_empty() {
                    return Err(StorageError::Conflict(
                        "All fulfilled units for this shipment have already been returned."
                            .to_owned(),
                    ));
                }

                if !consumptions.is_empty() {
                    let returnable: i64 = consumptions.iter().map(|(_, _, rem, _, _)| *rem).sum();
                    if quantity_scaled > returnable {
                        return Err(StorageError::Conflict(format!(
                            "Return quantity exceeds returnable fulfilled quantity ({returnable} scaled units remaining)."
                        )));
                    }

                    let mut left = quantity_scaled;
                    let mut first_idem = clean_idem;
                    for (cons_id, layer_id, avail, unit_cost_minor, currency_code) in consumptions {
                        if left <= 0 {
                            break;
                        }
                        let take = left.min(avail);
                        left -= take;
                        restock_unit_cost = Some(unit_cost_minor);

                        tx.execute(
                            "UPDATE inventory_valuation_layer_consumptions
                             SET qty_returned_scaled = qty_returned_scaled + ?2
                             WHERE id = ?1",
                            params![cons_id.as_slice(), take],
                        )?;
                        tx.execute(
                            "UPDATE inventory_valuation_layers
                             SET qty_remaining_scaled = qty_remaining_scaled + ?2
                             WHERE id = ?1",
                            params![layer_id.as_slice(), take],
                        )?;
                        tx.execute(
                            "INSERT INTO inventory_valuation_layer_returns (
                                id, business_id, return_id, fulfilment_id, consumption_id, layer_id,
                                product_id, qty_restored_scaled, unit_cost_minor, currency_code,
                                idempotency_key, returned_at
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                            params![
                                EntityId::new_v7().as_bytes().as_slice(),
                                business_id.as_bytes().as_slice(),
                                ret_id.as_bytes().as_slice(),
                                ful_id.as_bytes().as_slice(),
                                cons_id.as_slice(),
                                layer_id.as_slice(),
                                product_id.as_bytes().as_slice(),
                                take,
                                unit_cost_minor,
                                currency_code,
                                first_idem.take(),
                                now,
                            ],
                        )?;
                    }
                }
            }

            append_stock_ledger(
                tx,
                business_id,
                product_id,
                MovementType::CustomerReturn,
                Quantity::from_scaled(quantity_scaled),
                restock_unit_cost,
                "SALES_RETURN",
                ret_id,
                &doc_no,
                now,
            )?;
        }
        Ok(doc_no)
    })
}

/// Lists sales fulfilment lines that still have returnable quantities available.
pub fn list_returnable_fulfilments(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<ReturnableFulfilmentLine>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            f.id,
            f.doc_number,
            so.doc_number,
            COALESCE(c.name, 'Walk-in Customer'),
            fi.product_id,
            p.sku,
            p.name,
            f.dispatch_date_ms,
            fi.quantity_scaled,
            COALESCE((
                SELECT SUM(lr.qty_restored_scaled)
                FROM inventory_valuation_layer_returns lr
                WHERE lr.business_id = f.business_id
                  AND lr.fulfilment_id = f.id
                  AND lr.product_id = fi.product_id
            ), 0) AS returned_scaled,
            COALESCE((
                SELECT COUNT(*)
                FROM inventory_valuation_layer_consumptions lc
                WHERE lc.business_id = f.business_id
                  AND lc.fulfilment_id = f.id
                  AND lc.product_id = fi.product_id
            ), 0) AS trace_count
         FROM sales_fulfilments f
         INNER JOIN sales_fulfilment_items fi ON fi.fulfilment_id = f.id
         INNER JOIN sales_orders so ON so.id = f.so_id
         LEFT JOIN customers c ON c.id = so.customer_id
         INNER JOIN products p ON p.id = fi.product_id
         WHERE f.business_id = ?1
         ORDER BY f.dispatch_date_ms DESC, f.doc_number DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let fulfilled_scaled: i64 = r.get(8)?;
        let returned_scaled: i64 = r.get(9)?;
        let trace_count: i64 = r.get(10)?;
        let remaining = fulfilled_scaled.saturating_sub(returned_scaled).max(0);
        Ok(ReturnableFulfilmentLine {
            fulfilment_id: read_id(r.get(0)?)?,
            fulfilment_doc_no: r.get(1)?,
            so_doc_no: r.get(2)?,
            customer_name: r.get(3)?,
            product_id: read_id(r.get(4)?)?,
            sku: r.get(5)?,
            product_name: r.get(6)?,
            fulfilled_at_ms: r.get(7)?,
            fulfilled_scaled,
            returned_scaled,
            remaining_returnable_scaled: remaining,
            has_fifo_trace: trace_count > 0,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        let line = r?;
        if line.remaining_returnable_scaled > 0 {
            out.push(line);
        }
    }
    Ok(out)
}

/// Lists sales returns for the business, including original fulfilment and customer when traced.
pub fn list_sales_returns(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SalesReturnSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            r.id,
            r.document_number,
            p.name,
            ri.quantity_scaled,
            ri.refund_minor,
            ri.restock_flag,
            r.reason,
            r.created_at,
            (
                SELECT f.doc_number
                FROM inventory_valuation_layer_returns lr
                INNER JOIN sales_fulfilments f ON f.id = lr.fulfilment_id
                WHERE lr.business_id = r.business_id AND lr.return_id = r.id
                LIMIT 1
            ) AS fulfilment_doc_no,
            (
                SELECT COALESCE(c.name, 'Walk-in Customer')
                FROM inventory_valuation_layer_returns lr
                INNER JOIN sales_fulfilments f ON f.id = lr.fulfilment_id
                INNER JOIN sales_orders so ON so.id = f.so_id
                LEFT JOIN customers c ON c.id = so.customer_id
                WHERE lr.business_id = r.business_id AND lr.return_id = r.id
                LIMIT 1
            ) AS customer_name
         FROM returns r
         INNER JOIN return_items ri ON ri.return_id = r.id
         INNER JOIN products p ON p.id = ri.product_id
         WHERE r.business_id = ?1
         ORDER BY r.created_at DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(SalesReturnSummary {
            id: read_id(r.get(0)?)?,
            doc_number: r.get(1)?,
            product_name: r.get(2)?,
            quantity_scaled: r.get(3)?,
            refund_minor: r.get(4)?,
            restocked: r.get::<_, i64>(5)? == 1,
            reason: r.get(6)?,
            created_at: r.get(7)?,
            fulfilment_doc_no: r.get(8)?,
            customer_name: r.get(9)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}
