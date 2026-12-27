//! Supplier Payments, Multi-Invoice Allocations, Safe Reversals & Accounts Payable.
//!
//! All monetary arithmetic uses exact integer minor units (`i64`) inside atomic
//! `BEGIN IMMEDIATE` write transactions.

use crate::commerce::next_doc_number;
use crate::{Database, StorageError};
use axion_domain::{Currency, EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, Transaction, params};

const VALID_METHODS: &[&str] = &["CASH", "BANK_TRANSFER", "CARD", "UPI", "CHEQUE", "OTHER"];

/// Input allocation pairing a purchase invoice with a positive payment amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierAllocationInput {
    /// Target purchase invoice UUIDv7.
    pub purchase_invoice_id: EntityId,
    /// Amount in minor units to allocate to this invoice.
    pub amount_minor: i64,
}

/// Summary row for a posted or reversed supplier payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierPaymentSummary {
    /// Payment UUIDv7.
    pub id: EntityId,
    /// Document number (`SPAY-00001`).
    pub doc_number: String,
    /// Supplier UUIDv7.
    pub supplier_id: EntityId,
    /// Supplier display name.
    pub supplier_name: String,
    /// Effective payment timestamp (UTC ms).
    pub payment_date_ms: i64,
    /// Payment method.
    pub method: String,
    /// Currency ISO code.
    pub currency_code: String,
    /// Total payment amount in minor units.
    pub amount_minor: i64,
    /// Currently allocated amount in minor units.
    pub allocated_minor: i64,
    /// Unallocated available amount in minor units.
    pub unallocated_minor: i64,
    /// Optional external reference number.
    pub reference_no: Option<String>,
    /// Optional notes.
    pub notes: Option<String>,
    /// `POSTED` or `REVERSED`.
    pub status: String,
    /// Reversal timestamp (UTC ms) if reversed.
    pub reversed_at_ms: Option<i64>,
    /// Reversal reason if reversed.
    pub reversal_reason: Option<String>,
    /// Creation timestamp (UTC ms).
    pub created_at: i64,
}

/// Allocation linking a supplier payment to a purchase invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierPaymentAllocationSummary {
    /// Allocation UUIDv7.
    pub id: EntityId,
    /// Payment UUIDv7.
    pub payment_id: EntityId,
    /// Payment document number.
    pub payment_doc_number: String,
    /// Purchase invoice UUIDv7.
    pub purchase_invoice_id: EntityId,
    /// Internal invoice document number.
    pub invoice_doc_number: String,
    /// Supplier invoice reference number.
    pub supplier_invoice_no: String,
    /// Allocated amount in minor units.
    pub amount_minor: i64,
    /// `ACTIVE` or `REVERSED`.
    pub status: String,
    /// Creation timestamp (UTC ms).
    pub created_at: i64,
    /// Reversal timestamp (UTC ms) if reversed.
    pub reversed_at_ms: Option<i64>,
}

/// Supplier-level Accounts Payable summary row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierPayableSummary {
    /// Supplier UUIDv7.
    pub supplier_id: EntityId,
    /// Optional supplier code.
    pub supplier_code: Option<String>,
    /// Supplier display name.
    pub supplier_name: String,
    /// Number of non-cancelled purchase invoices.
    pub invoice_count: i64,
    /// Number of invoices with remaining balance > 0.
    pub open_invoice_count: i64,
    /// Total invoiced across non-cancelled invoices (minor units).
    pub total_invoiced_minor: i64,
    /// Total paid across non-cancelled invoices (minor units).
    pub total_paid_minor: i64,
    /// Total outstanding across non-cancelled invoices (minor units).
    pub outstanding_minor: i64,
    /// Sum of unallocated posted supplier payments (minor units).
    pub unallocated_payments_minor: i64,
    /// Net payable (`max(0, outstanding - unallocated_payments)`).
    pub net_payable_minor: i64,
}

fn validate_method(method: &str) -> Result<String, StorageError> {
    let norm = method.trim().to_ascii_uppercase();
    if VALID_METHODS.contains(&norm.as_str()) {
        Ok(norm)
    } else {
        Err(StorageError::Conflict(format!(
            "Unsupported payment method '{method}'. Expected one of: {}.",
            VALID_METHODS.join(", ")
        )))
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_allocations_tx(
    tx: &Transaction<'_>,
    business_id: EntityId,
    payment_id: EntityId,
    supplier_id: EntityId,
    currency_code: &str,
    available_minor: i64,
    allocations: &[SupplierAllocationInput],
    now: i64,
) -> Result<i64, StorageError> {
    let mut total_alloc: i64 = 0;
    for alloc in allocations {
        if alloc.amount_minor <= 0 {
            return Err(StorageError::Conflict(
                "Allocation amount must be positive.".to_owned(),
            ));
        }
        total_alloc = total_alloc
            .checked_add(alloc.amount_minor)
            .ok_or_else(|| StorageError::Conflict("Allocation sum overflow.".to_owned()))?;
    }
    if total_alloc > available_minor {
        return Err(StorageError::Conflict(format!(
            "Total allocations ({total_alloc}) exceed available payment balance ({available_minor})."
        )));
    }

    for alloc in allocations {
        let inv_row: Option<(Vec<u8>, String, String, i64, i64)> = tx
            .query_row(
                "SELECT supplier_id, status, currency_code, total_minor, paid_minor
                 FROM purchase_invoices
                 WHERE id = ?1 AND business_id = ?2",
                params![
                    alloc.purchase_invoice_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;

        let Some((inv_sup_bytes, inv_status, inv_currency, inv_total, inv_paid)) = inv_row else {
            return Err(StorageError::NotFound(
                "Purchase invoice not found.".to_owned(),
            ));
        };
        if inv_sup_bytes != supplier_id.as_bytes() {
            return Err(StorageError::Conflict(
                "Payment supplier does not match invoice supplier.".to_owned(),
            ));
        }
        if inv_status == "CANCELLED" {
            return Err(StorageError::Conflict(
                "Cannot allocate payment to a cancelled purchase invoice.".to_owned(),
            ));
        }
        if inv_currency != currency_code {
            return Err(StorageError::Conflict(format!(
                "Invoice currency ({inv_currency}) does not match payment currency ({currency_code})."
            )));
        }
        let inv_due = inv_total.saturating_sub(inv_paid);
        if alloc.amount_minor > inv_due {
            return Err(StorageError::Conflict(format!(
                "Allocation ({}) exceeds invoice remaining balance ({inv_due}).",
                alloc.amount_minor
            )));
        }

        let new_paid = inv_paid
            .checked_add(alloc.amount_minor)
            .ok_or_else(|| StorageError::Conflict("Invoice paid amount overflow.".to_owned()))?;
        let new_status = if new_paid >= inv_total {
            "PAID"
        } else {
            "PARTIALLY_PAID"
        };

        tx.execute(
            "INSERT INTO supplier_payment_allocations (
                id, payment_id, purchase_invoice_id, amount_minor, status, created_at
             ) VALUES (?1, ?2, ?3, ?4, 'ACTIVE', ?5)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                payment_id.as_bytes().as_slice(),
                alloc.purchase_invoice_id.as_bytes().as_slice(),
                alloc.amount_minor,
                now,
            ],
        )?;
        tx.execute(
            "UPDATE purchase_invoices SET paid_minor = ?1, status = ?2 WHERE id = ?3",
            params![
                new_paid,
                new_status,
                alloc.purchase_invoice_id.as_bytes().as_slice(),
            ],
        )?;
    }

    Ok(total_alloc)
}

/// Records a supplier payment and optionally allocates it across one or more
/// purchase invoices in a single atomic transaction.
#[allow(clippy::too_many_arguments)]
pub fn record_supplier_payment(
    db: &mut Database,
    business_id: EntityId,
    supplier_id: EntityId,
    payment_date_ms: Option<i64>,
    method: &str,
    currency_code: &str,
    amount_minor: i64,
    reference_no: Option<&str>,
    notes: Option<&str>,
    idempotency_key: Option<&str>,
    allocations: &[SupplierAllocationInput],
) -> Result<(EntityId, String), StorageError> {
    if amount_minor <= 0 {
        return Err(StorageError::Conflict(
            "Payment amount must be greater than zero.".to_owned(),
        ));
    }
    let norm_method = validate_method(method)?;
    let currency = Currency::from_code(currency_code)?;
    let now = UtcTimestamp::now().epoch_millis();
    let eff_date = payment_date_ms.unwrap_or(now);
    let clean_ref = reference_no.map(str::trim).filter(|s| !s.is_empty());
    let clean_notes = notes.map(str::trim).filter(|s| !s.is_empty());
    let clean_idem = idempotency_key.map(str::trim).filter(|s| !s.is_empty());

    db.with_write_tx(|tx| {
        if let Some(key) = clean_idem {
            let existing: Option<(Vec<u8>, String)> = tx
                .query_row(
                    "SELECT id, doc_number FROM supplier_payments
                     WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((id_bytes, doc_no)) = existing {
                let mut arr = [0u8; 16];
                arr.copy_from_slice(&id_bytes);
                return Ok((EntityId::from_bytes(arr), doc_no));
            }
        }

        let sup_exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM suppliers WHERE id = ?1 AND business_id = ?2",
                params![
                    supplier_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        if sup_exists.is_none() {
            return Err(StorageError::NotFound("Supplier not found.".to_owned()));
        }

        let payment_id = EntityId::new_v7();
        let doc_no = next_doc_number(tx, business_id, "SPAY", "SPAY")?;
        tx.execute(
            "INSERT INTO supplier_payments (
                id, business_id, supplier_id, doc_number, payment_date_ms, method,
                currency_code, amount_minor, allocated_minor, reference_no, notes,
                status, idempotency_key, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, 'POSTED', ?11, ?12)",
            params![
                payment_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                supplier_id.as_bytes().as_slice(),
                doc_no,
                eff_date,
                norm_method,
                currency.code(),
                amount_minor,
                clean_ref,
                clean_notes,
                clean_idem,
                now,
            ],
        )?;

        if !allocations.is_empty() {
            let applied = apply_allocations_tx(
                tx,
                business_id,
                payment_id,
                supplier_id,
                currency.code(),
                amount_minor,
                allocations,
                now,
            )?;
            tx.execute(
                "UPDATE supplier_payments SET allocated_minor = ?1 WHERE id = ?2",
                params![applied, payment_id.as_bytes().as_slice()],
            )?;
        }

        Ok((payment_id, doc_no))
    })
}

/// Allocates remaining unallocated balance of an existing posted payment
/// across one or more eligible supplier invoices.
pub fn allocate_supplier_payment(
    db: &mut Database,
    business_id: EntityId,
    payment_id: EntityId,
    allocations: &[SupplierAllocationInput],
) -> Result<i64, StorageError> {
    if allocations.is_empty() {
        return Err(StorageError::Conflict(
            "At least one invoice allocation is required.".to_owned(),
        ));
    }
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let row: Option<(Vec<u8>, String, String, i64, i64)> = tx
            .query_row(
                "SELECT supplier_id, status, currency_code, amount_minor, allocated_minor
                 FROM supplier_payments
                 WHERE id = ?1 AND business_id = ?2",
                params![
                    payment_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((sup_bytes, status, currency, amount_minor, allocated_minor)) = row else {
            return Err(StorageError::NotFound(
                "Supplier payment not found.".to_owned(),
            ));
        };
        if status != "POSTED" {
            return Err(StorageError::Conflict(
                "Cannot allocate a reversed supplier payment.".to_owned(),
            ));
        }
        let mut sup_arr = [0u8; 16];
        sup_arr.copy_from_slice(&sup_bytes);
        let supplier_id = EntityId::from_bytes(sup_arr);
        let available = amount_minor.saturating_sub(allocated_minor);
        let applied = apply_allocations_tx(
            tx,
            business_id,
            payment_id,
            supplier_id,
            &currency,
            available,
            allocations,
            now,
        )?;
        let new_allocated = allocated_minor.saturating_add(applied);
        tx.execute(
            "UPDATE supplier_payments SET allocated_minor = ?1 WHERE id = ?2",
            params![new_allocated, payment_id.as_bytes().as_slice()],
        )?;
        Ok(new_allocated)
    })
}

/// Safely reverses a posted supplier payment, reversing all active allocations
/// and restoring purchase invoice outstanding balances atomically.
pub fn reverse_supplier_payment(
    db: &mut Database,
    business_id: EntityId,
    payment_id: EntityId,
    reason: &str,
) -> Result<String, StorageError> {
    let clean_reason = reason.trim();
    if clean_reason.is_empty() {
        return Err(StorageError::Conflict(
            "Reversal reason is required.".to_owned(),
        ));
    }
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let row: Option<(String, String)> = tx
            .query_row(
                "SELECT status, doc_number FROM supplier_payments
                 WHERE id = ?1 AND business_id = ?2",
                params![
                    payment_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((status, doc_no)) = row else {
            return Err(StorageError::NotFound(
                "Supplier payment not found.".to_owned(),
            ));
        };
        if status == "REVERSED" {
            return Err(StorageError::Conflict(
                "Supplier payment is already reversed.".to_owned(),
            ));
        }

        let mut stmt = tx.prepare(
            "SELECT id, purchase_invoice_id, amount_minor
             FROM supplier_payment_allocations
             WHERE payment_id = ?1 AND status = 'ACTIVE'",
        )?;
        let active_allocs: Vec<(Vec<u8>, Vec<u8>, i64)> = stmt
            .query_map([payment_id.as_bytes().as_slice()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        for (alloc_id, inv_id, amount_minor) in active_allocs {
            let (inv_total, inv_paid): (i64, i64) = tx.query_row(
                "SELECT total_minor, paid_minor FROM purchase_invoices WHERE id = ?1",
                [inv_id.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let new_paid = inv_paid.saturating_sub(amount_minor).max(0);
            let new_status = if new_paid == 0 {
                "APPROVED"
            } else if new_paid >= inv_total {
                "PAID"
            } else {
                "PARTIALLY_PAID"
            };
            tx.execute(
                "UPDATE purchase_invoices SET paid_minor = ?1, status = ?2 WHERE id = ?3",
                params![new_paid, new_status, inv_id.as_slice()],
            )?;
            tx.execute(
                "UPDATE supplier_payment_allocations
                 SET status = 'REVERSED', reversed_at_ms = ?1
                 WHERE id = ?2",
                params![now, alloc_id.as_slice()],
            )?;
        }

        tx.execute(
            "UPDATE supplier_payments
             SET status = 'REVERSED', allocated_minor = 0, reversed_at_ms = ?1, reversal_reason = ?2
             WHERE id = ?3",
            params![now, clean_reason, payment_id.as_bytes().as_slice()],
        )?;
        Ok(doc_no)
    })
}

/// Lists supplier payments, optionally filtered by supplier.
pub fn list_supplier_payments(
    db: &Database,
    business_id: EntityId,
    supplier_id: Option<EntityId>,
) -> Result<Vec<SupplierPaymentSummary>, StorageError> {
    let conn = db.connection();
    let sql = if supplier_id.is_some() {
        "SELECT p.id, p.doc_number, p.supplier_id, s.name, p.payment_date_ms, p.method,
                p.currency_code, p.amount_minor, p.allocated_minor, p.reference_no, p.notes,
                p.status, p.reversed_at_ms, p.reversal_reason, p.created_at
         FROM supplier_payments p
         INNER JOIN suppliers s ON s.id = p.supplier_id
         WHERE p.business_id = ?1 AND p.supplier_id = ?2
         ORDER BY p.payment_date_ms DESC, p.created_at DESC"
    } else {
        "SELECT p.id, p.doc_number, p.supplier_id, s.name, p.payment_date_ms, p.method,
                p.currency_code, p.amount_minor, p.allocated_minor, p.reference_no, p.notes,
                p.status, p.reversed_at_ms, p.reversal_reason, p.created_at
         FROM supplier_payments p
         INNER JOIN suppliers s ON s.id = p.supplier_id
         WHERE p.business_id = ?1
         ORDER BY p.payment_date_ms DESC, p.created_at DESC"
    };
    let mut stmt = conn.prepare(sql)?;
    let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<SupplierPaymentSummary> {
        let id_b: [u8; 16] = r.get(0)?;
        let sup_b: [u8; 16] = r.get(2)?;
        let amount_minor: i64 = r.get(7)?;
        let allocated_minor: i64 = r.get(8)?;
        Ok(SupplierPaymentSummary {
            id: EntityId::from_bytes(id_b),
            doc_number: r.get(1)?,
            supplier_id: EntityId::from_bytes(sup_b),
            supplier_name: r.get(3)?,
            payment_date_ms: r.get(4)?,
            method: r.get(5)?,
            currency_code: r.get(6)?,
            amount_minor,
            allocated_minor,
            unallocated_minor: amount_minor.saturating_sub(allocated_minor),
            reference_no: r.get(9)?,
            notes: r.get(10)?,
            status: r.get(11)?,
            reversed_at_ms: r.get(12)?,
            reversal_reason: r.get(13)?,
            created_at: r.get(14)?,
        })
    };
    let rows = if let Some(sid) = supplier_id {
        stmt.query_map(
            params![business_id.as_bytes().as_slice(), sid.as_bytes().as_slice()],
            map_row,
        )?
        .collect::<Result<Vec<_>, _>>()?
    } else {
        stmt.query_map([business_id.as_bytes().as_slice()], map_row)?
            .collect::<Result<Vec<_>, _>>()?
    };
    Ok(rows)
}

/// Lists payment allocations, optionally filtered by payment or invoice.
pub fn list_supplier_payment_allocations(
    db: &Database,
    business_id: EntityId,
    payment_id: Option<EntityId>,
    invoice_id: Option<EntityId>,
) -> Result<Vec<SupplierPaymentAllocationSummary>, StorageError> {
    let conn = db.connection();
    let mut stmt = conn.prepare(
        "SELECT a.id, a.payment_id, p.doc_number, a.purchase_invoice_id,
                i.doc_number, i.supplier_invoice_no, a.amount_minor, a.status,
                a.created_at, a.reversed_at_ms
         FROM supplier_payment_allocations a
         INNER JOIN supplier_payments p ON p.id = a.payment_id
         INNER JOIN purchase_invoices i ON i.id = a.purchase_invoice_id
         WHERE p.business_id = ?1
           AND (?2 IS NULL OR a.payment_id = ?2)
           AND (?3 IS NULL OR a.purchase_invoice_id = ?3)
         ORDER BY a.created_at DESC",
    )?;
    let rows = stmt
        .query_map(
            params![
                business_id.as_bytes().as_slice(),
                payment_id.map(|p| *p.as_bytes()),
                invoice_id.map(|i| *i.as_bytes()),
            ],
            |r| {
                let id_b: [u8; 16] = r.get(0)?;
                let pay_b: [u8; 16] = r.get(1)?;
                let inv_b: [u8; 16] = r.get(3)?;
                Ok(SupplierPaymentAllocationSummary {
                    id: EntityId::from_bytes(id_b),
                    payment_id: EntityId::from_bytes(pay_b),
                    payment_doc_number: r.get(2)?,
                    purchase_invoice_id: EntityId::from_bytes(inv_b),
                    invoice_doc_number: r.get(4)?,
                    supplier_invoice_no: r.get(5)?,
                    amount_minor: r.get(6)?,
                    status: r.get(7)?,
                    created_at: r.get(8)?,
                    reversed_at_ms: r.get(9)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Computes Accounts Payable summary per supplier directly from SQLite records.
pub fn list_supplier_payables(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SupplierPayableSummary>, StorageError> {
    let conn = db.connection();
    let mut stmt = conn.prepare(
        "SELECT s.id, s.supplier_code, s.name,
                COUNT(DISTINCT CASE WHEN i.status != 'CANCELLED' THEN i.id END),
                COUNT(DISTINCT CASE WHEN i.status != 'CANCELLED' AND i.total_minor > i.paid_minor THEN i.id END),
                COALESCE((SELECT SUM(pi.total_minor) FROM purchase_invoices pi
                          WHERE pi.supplier_id = s.id AND pi.business_id = s.business_id AND pi.status != 'CANCELLED'), 0),
                COALESCE((SELECT SUM(pi.paid_minor) FROM purchase_invoices pi
                          WHERE pi.supplier_id = s.id AND pi.business_id = s.business_id AND pi.status != 'CANCELLED'), 0),
                COALESCE((SELECT SUM(sp.amount_minor - sp.allocated_minor) FROM supplier_payments sp
                          WHERE sp.supplier_id = s.id AND sp.business_id = s.business_id AND sp.status = 'POSTED'), 0)
         FROM suppliers s
         LEFT JOIN purchase_invoices i ON i.supplier_id = s.id AND i.business_id = s.business_id
         WHERE s.business_id = ?1
         GROUP BY s.id
         ORDER BY s.name ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let sup_b: [u8; 16] = r.get(0)?;
            let total_invoiced: i64 = r.get(5)?;
            let total_paid: i64 = r.get(6)?;
            let unalloc: i64 = r.get(7)?;
            let outstanding = total_invoiced.saturating_sub(total_paid).max(0);
            let net_payable = outstanding.saturating_sub(unalloc).max(0);
            Ok(SupplierPayableSummary {
                supplier_id: EntityId::from_bytes(sup_b),
                supplier_code: r.get(1)?,
                supplier_name: r.get(2)?,
                invoice_count: r.get(3)?,
                open_invoice_count: r.get(4)?,
                total_invoiced_minor: total_invoiced,
                total_paid_minor: total_paid,
                outstanding_minor: outstanding,
                unallocated_payments_minor: unalloc,
                net_payable_minor: net_payable,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}
