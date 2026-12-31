//! Multi-line Sales Returns with decoupled non-restocked tracking and exact FIFO layer restoration.

use crate::commerce::{append_stock_ledger, next_doc_number, read_id};
use crate::connection::Database;
use crate::error::StorageError;
use axion_domain::{EntityId, MovementType, Quantity, UtcTimestamp};
use rusqlite::{OptionalExtension, Transaction, params};
use std::collections::HashSet;

/// Summary view of a sales return & refund (one row per return document).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesReturnSummary {
    /// Return UUIDv7.
    pub id: EntityId,
    /// Return doc number (`SRET-00001`).
    pub doc_number: String,
    /// Product summary (single product name or `N items`).
    pub product_name: String,
    /// Total quantity returned scaled across all lines.
    pub quantity_scaled: i64,
    /// Total refund amount in minor units.
    pub refund_minor: i64,
    /// Whether all lines were restocked (`true` if every line was restocked).
    pub restocked: bool,
    /// Reason text.
    pub reason: Option<String>,
    /// Created timestamp (UTC ms).
    pub created_at: i64,
    /// Original fulfilment document number when linked.
    pub fulfilment_doc_no: Option<String>,
    /// Original customer name when linked to a sales order.
    pub customer_name: Option<String>,
}

/// One line item in a multi-line sales return request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnLineInput {
    /// Product UUIDv7 from the selected fulfilment.
    pub product_id: EntityId,
    /// Returned quantity scaled by 10,000.
    pub quantity_scaled: i64,
    /// Line refund amount in minor currency units.
    pub refund_minor: i64,
    /// Whether to restock this specific line and restore its original FIFO layer(s).
    pub restock: bool,
}

/// Detailed line item view of a completed sales return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesReturnDetailLine {
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Returned quantity scaled by 10,000.
    pub quantity_scaled: i64,
    /// Refund amount in minor currency units.
    pub refund_minor: i64,
    /// Whether this line was restocked.
    pub restocked: bool,
    /// Linked fulfilment document number when traced.
    pub fulfilment_doc_no: Option<String>,
    /// Total quantity restored to original FIFO cost layers (0 if non-restocked or unlinked).
    pub fifo_restored_scaled: i64,
}

/// Full detail view of a completed sales return document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalesReturnDetail {
    /// Return UUIDv7.
    pub id: EntityId,
    /// Return document number (`SRET-00001`).
    pub doc_number: String,
    /// Original fulfilment document number when linked.
    pub fulfilment_doc_no: Option<String>,
    /// Customer name when linked.
    pub customer_name: Option<String>,
    /// Return reason.
    pub reason: Option<String>,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Total refund amount in minor units.
    pub total_refund_minor: i64,
    /// Refund method if a refund row was created.
    pub refund_method: Option<String>,
    /// Created timestamp (UTC ms).
    pub created_at: i64,
    /// Individual returned lines.
    pub lines: Vec<SalesReturnDetailLine>,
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
    /// Original sales order UUIDv7.
    pub so_id: EntityId,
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
    /// Previously returned quantity scaled by 10,000 (restocked + non-restocked).
    pub returned_scaled: i64,
    /// Remaining returnable quantity scaled by 10,000.
    pub remaining_returnable_scaled: i64,
    /// Whether this fulfilment line has traced FIFO cost-layer consumptions.
    pub has_fifo_trace: bool,
}

/// Records a legacy unlinked single-line sales return (does not mutate arbitrary FIFO layers).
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

/// Records a single-line sales return optionally linked to a specific `sales_fulfilments` record.
/// When `fulfilment_id` is `Some(...)`, delegates directly to `create_multiline_sales_return`.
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
    if let Some(fid) = fulfilment_id {
        return create_multiline_sales_return(
            db,
            business_id,
            fid,
            &[ReturnLineInput {
                product_id,
                quantity_scaled,
                refund_minor,
                restock,
            }],
            refund_method,
            reason,
            idempotency_key,
        );
    }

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

        let (sale_id, sale_item_id) = ensure_return_sale_shell(
            tx,
            business_id,
            product_id,
            quantity_scaled,
            refund_minor,
            &biz_currency,
            now,
        )?;

        tx.execute(
            "INSERT INTO returns (id, business_id, sale_id, document_number, reason, currency_code, total_return_minor, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                ret_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                sale_id.as_slice(),
                doc_no,
                reason.trim(),
                biz_currency,
                refund_minor.max(0),
                now
            ],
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
                params![
                    EntityId::new_v7().as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    ret_id.as_bytes().as_slice(),
                    refund_method,
                    biz_currency,
                    refund_minor,
                    now
                ],
            )?;
        }
        if restock {
            append_stock_ledger(
                tx,
                business_id,
                product_id,
                MovementType::CustomerReturn,
                Quantity::from_scaled(quantity_scaled),
                None,
                "SALES_RETURN",
                ret_id,
                &doc_no,
                now,
            )?;
        }
        Ok(doc_no)
    })
}

fn ensure_return_sale_shell(
    tx: &Transaction<'_>,
    business_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    refund_minor: i64,
    biz_currency: &str,
    now: i64,
) -> Result<(Vec<u8>, Vec<u8>), StorageError> {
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
                params![
                    sid.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    sdoc,
                    biz_currency,
                    refund_minor.max(0),
                    now
                ],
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
                params![
                    si_id.as_bytes().as_slice(),
                    sale_id.as_slice(),
                    product_id.as_bytes().as_slice(),
                    sku,
                    pname,
                    quantity_scaled,
                    refund_minor.max(0)
                ],
            )?;
            si_id.as_bytes().to_vec()
        }
    };
    Ok((sale_id, sale_item_id))
}

/// Processes a multi-line sales return against an eligible fulfilment in ONE atomic transaction.
///
/// - Tracks EVERY accepted line (restocked AND non-restocked) in `sales_return_line_links`,
///   ensuring non-restocked returns permanently reduce remaining returnable quantities.
/// - Restores exact original FIFO cost layers (and warehouse balance) only for lines with
///   `restock == true`.
/// - Enforces document-level idempotency via `sales_return_idempotency`.
/// - Rolls back the entire return if any single line fails validation.
pub fn create_multiline_sales_return(
    db: &mut Database,
    business_id: EntityId,
    fulfilment_id: EntityId,
    lines: &[ReturnLineInput],
    refund_method: &str,
    reason: &str,
    idempotency_key: Option<&str>,
) -> Result<String, StorageError> {
    create_multiline_sales_return_with_invoice(
        db,
        business_id,
        fulfilment_id,
        lines,
        refund_method,
        reason,
        idempotency_key,
        None,
    )
}

/// Records a multi-line sales return linked to a specific `sales_fulfilments` record
/// and optionally an explicit `original_invoice_id`.
///
/// Safety rule: when multiple non-cancelled sales invoices exist for the same Sales Order
/// and `original_invoice_id` is `None`, the return is **rejected** rather than silently
/// selecting the latest invoice.
#[allow(clippy::too_many_arguments)]
pub fn create_multiline_sales_return_with_invoice(
    db: &mut Database,
    business_id: EntityId,
    fulfilment_id: EntityId,
    lines: &[ReturnLineInput],
    refund_method: &str,
    reason: &str,
    idempotency_key: Option<&str>,
    original_invoice_id: Option<EntityId>,
) -> Result<String, StorageError> {
    if lines.is_empty() {
        return Err(StorageError::Conflict(
            "At least one return line is required.".to_owned(),
        ));
    }
    if reason.trim().is_empty() {
        return Err(StorageError::Conflict(
            "Return reason is required.".to_owned(),
        ));
    }
    let mut seen_products = HashSet::new();
    let mut total_refund_minor: i64 = 0;
    for l in lines {
        if l.quantity_scaled <= 0 {
            return Err(StorageError::Conflict(
                "Every return line quantity must be positive.".to_owned(),
            ));
        }
        if l.refund_minor < 0 {
            return Err(StorageError::Conflict(
                "Refund amount cannot be negative.".to_owned(),
            ));
        }
        if !seen_products.insert(l.product_id) {
            return Err(StorageError::Conflict(
                "Duplicate product line in the same return request.".to_owned(),
            ));
        }
        total_refund_minor = total_refund_minor
            .checked_add(l.refund_minor)
            .ok_or_else(|| StorageError::Conflict("Refund total overflow.".to_owned()))?;
    }

    let clean_idem = idempotency_key.map(str::trim).filter(|s| !s.is_empty());

    db.with_write_tx(|tx| {
        if let Some(key) = clean_idem {
            let existing: Option<String> = tx
                .query_row(
                    "SELECT doc_number FROM sales_return_idempotency WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(doc_no) = existing {
                return Ok(doc_no);
            }
        }

        let ful_wh_id: Option<Vec<u8>> = tx
            .query_row(
                "SELECT warehouse_id FROM sales_fulfilments WHERE id = ?1 AND business_id = ?2",
                params![fulfilment_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| StorageError::Conflict("Sales fulfilment not found.".to_owned()))?;

        // Validate EVERY line against fulfilled - already_returned (restocked + non-restocked).
        for l in lines {
            let fulfilled_qty: i64 = tx.query_row(
                "SELECT COALESCE(SUM(quantity_scaled), 0)
                 FROM sales_fulfilment_items
                 WHERE fulfilment_id = ?1 AND product_id = ?2",
                params![
                    fulfilment_id.as_bytes().as_slice(),
                    l.product_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )?;
            if fulfilled_qty <= 0 {
                return Err(StorageError::Conflict(
                    "Selected product was not part of the specified fulfilment.".to_owned(),
                ));
            }
            let already_returned: i64 = tx.query_row(
                "SELECT COALESCE(SUM(quantity_scaled), 0)
                 FROM sales_return_line_links
                 WHERE business_id = ?1 AND fulfilment_id = ?2 AND product_id = ?3",
                params![
                    business_id.as_bytes().as_slice(),
                    fulfilment_id.as_bytes().as_slice(),
                    l.product_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )?;
            let remaining = fulfilled_qty.saturating_sub(already_returned);
            if l.quantity_scaled > remaining {
                return Err(StorageError::Conflict(format!(
                    "Return quantity exceeds remaining returnable quantity ({remaining} scaled units remaining)."
                )));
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

        let (sale_id, sale_item_id) = ensure_return_sale_shell(
            tx,
            business_id,
            lines[0].product_id,
            lines[0].quantity_scaled,
            total_refund_minor,
            &biz_currency,
            now,
        )?;

        // Resolve exact original sales invoice — NEVER silently pick the latest invoice!
        let linked_inv: Option<(Vec<u8>, i64, i64)> = if let Some(explicit_id) = original_invoice_id {
            let row: Option<(Vec<u8>, i64, i64)> = tx
                .query_row(
                    "SELECT si.id, si.total_minor, si.tax_minor
                     FROM sales_fulfilments sf
                     INNER JOIN sales_invoices si ON si.id = ?3 AND si.so_id = sf.so_id AND si.business_id = sf.business_id
                     WHERE sf.id = ?1 AND sf.business_id = ?2 AND si.status NOT IN ('CANCELLED', 'VOID')",
                    params![
                        fulfilment_id.as_bytes().as_slice(),
                        business_id.as_bytes().as_slice(),
                        explicit_id.as_bytes().as_slice()
                    ],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if row.is_none() {
                return Err(StorageError::Conflict(
                    "Specified original sales invoice was not found, is cancelled, or does not belong to this fulfilment's sales order."
                        .to_owned(),
                ));
            }
            row
        } else {
            let mut inv_stmt = tx.prepare(
                "SELECT si.id, si.total_minor, si.tax_minor
                 FROM sales_fulfilments sf
                 INNER JOIN sales_invoices si ON si.so_id = sf.so_id AND si.business_id = sf.business_id
                 WHERE sf.id = ?1 AND sf.business_id = ?2 AND si.status NOT IN ('CANCELLED', 'VOID')
                 LIMIT 2",
            )?;
            let candidates: Vec<(Vec<u8>, i64, i64)> = inv_stmt
                .query_map(
                    params![
                        fulfilment_id.as_bytes().as_slice(),
                        business_id.as_bytes().as_slice()
                    ],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?
                .collect::<Result<Vec<_>, _>>()?;
            if candidates.len() > 1 {
                return Err(StorageError::Conflict(
                    "Multiple sales invoices exist for this sales order. Specify the exact original_invoice_id to prevent reversing tax from the wrong invoice."
                        .to_owned(),
                ));
            }
            candidates.into_iter().next()
        };

        let (original_invoice_id_b, tax_minor, taxable_minor): (Option<Vec<u8>>, i64, i64) =
            if let Some((inv_b, inv_total, inv_tax)) = linked_inv {
                if inv_tax > 0 && inv_total > 0 && total_refund_minor > 0 {
                    let (already_refunded, already_tax): (i64, i64) = tx.query_row(
                        "SELECT COALESCE(SUM(total_return_minor), 0), COALESCE(SUM(tax_minor), 0)
                         FROM returns
                         WHERE business_id = ?1 AND original_invoice_id = ?2",
                        params![business_id.as_bytes().as_slice(), inv_b.as_slice()],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )?;
                    let rem_tax = inv_tax.saturating_sub(already_tax).max(0);
                    let rem_total = inv_total.saturating_sub(already_refunded).max(0);
                    let rev_tax = if total_refund_minor >= rem_total && rem_total > 0 {
                        rem_tax
                    } else {
                        let num = i128::from(total_refund_minor) * i128::from(inv_tax)
                            + i128::from(inv_total) / 2;
                        i64::try_from(num / i128::from(inv_total))
                            .unwrap_or(0)
                            .clamp(0, rem_tax)
                            .min(total_refund_minor)
                    };
                    (Some(inv_b), rev_tax, total_refund_minor.saturating_sub(rev_tax))
                } else {
                    (Some(inv_b), 0, total_refund_minor)
                }
            } else {
                (None, 0, total_refund_minor)
            };

        tx.execute(
            "INSERT INTO returns (id, business_id, sale_id, document_number, reason, currency_code, total_return_minor, original_invoice_id, tax_minor, taxable_minor, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                ret_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                sale_id.as_slice(),
                doc_no,
                reason.trim(),
                biz_currency,
                total_refund_minor,
                original_invoice_id_b.as_deref(),
                tax_minor,
                taxable_minor,
                now
            ],
        )?;

        if let Some(ref inv_b) = original_invoice_id_b
            && tax_minor > 0
        {
            let mut comp_stmt = tx.prepare(
                "SELECT component_code, component_label, rate_bps, tax_minor
                 FROM tax_breakdown_lines
                 WHERE business_id = ?1 AND document_type = 'SALES_INVOICE' AND document_id = ?2
                 ORDER BY rowid ASC",
            )?;
            let comps: Vec<(String, String, i64, i64)> = comp_stmt
                .query_map(
                    params![business_id.as_bytes().as_slice(), inv_b.as_slice()],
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
                         ) VALUES (?1, ?2, 'SALES_RETURN', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                        params![
                            EntityId::new_v7().as_bytes().as_slice(),
                            business_id.as_bytes().as_slice(),
                            ret_id.as_bytes().as_slice(),
                            inv_b.as_slice(),
                            code,
                            label,
                            rate_bps,
                            share,
                            biz_currency,
                            now,
                        ],
                    )?;
                }
            }
        }

        let mut first_layer_idem = clean_idem;
        for l in lines {
            let return_item_id = EntityId::new_v7();
            tx.execute(
                "INSERT INTO return_items (id, return_id, sale_item_id, product_id, quantity_scaled, refund_minor, restock_flag)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    return_item_id.as_bytes().as_slice(),
                    ret_id.as_bytes().as_slice(),
                    sale_item_id.as_slice(),
                    l.product_id.as_bytes().as_slice(),
                    l.quantity_scaled,
                    l.refund_minor,
                    i64::from(l.restock),
                ],
            )?;
            // ALWAYS record business return link (restocked OR non-restocked).
            tx.execute(
                "INSERT INTO sales_return_line_links (
                    id, business_id, return_id, return_item_id, fulfilment_id, product_id,
                    quantity_scaled, refund_minor, restock_flag, idempotency_key, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    EntityId::new_v7().as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    ret_id.as_bytes().as_slice(),
                    return_item_id.as_bytes().as_slice(),
                    fulfilment_id.as_bytes().as_slice(),
                    l.product_id.as_bytes().as_slice(),
                    l.quantity_scaled,
                    l.refund_minor,
                    i64::from(l.restock),
                    clean_idem,
                    now,
                ],
            )?;

            if l.restock {
                let mut restock_unit_cost: Option<i64> = None;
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
                            fulfilment_id.as_bytes().as_slice(),
                            l.product_id.as_bytes().as_slice()
                        ],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                    )?
                    .collect::<Result<Vec<_>, _>>()?;
                drop(c_stmt);

                if !consumptions.is_empty() {
                    let returnable_fifo: i64 =
                        consumptions.iter().map(|(_, _, rem, _, _)| *rem).sum();
                    if l.quantity_scaled > returnable_fifo {
                        return Err(StorageError::Conflict(format!(
                            "Return quantity exceeds restorable FIFO consumption ({returnable_fifo} scaled units remaining)."
                        )));
                    }
                    let mut left = l.quantity_scaled;
                    for (cons_id, layer_id, avail, unit_cost_minor, currency_code) in consumptions
                    {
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
                             SET qty_remaining_scaled = qty_remaining_scaled + ?2,
                                 status = CASE WHEN warehouse_id IS NULL THEN 'UNALLOCATED' ELSE 'OPEN' END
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
                                fulfilment_id.as_bytes().as_slice(),
                                cons_id.as_slice(),
                                layer_id.as_slice(),
                                l.product_id.as_bytes().as_slice(),
                                take,
                                unit_cost_minor,
                                currency_code,
                                first_layer_idem.take(),
                                now,
                            ],
                        )?;
                    }
                }

                append_stock_ledger(
                    tx,
                    business_id,
                    l.product_id,
                    MovementType::CustomerReturn,
                    Quantity::from_scaled(l.quantity_scaled),
                    restock_unit_cost,
                    "SALES_RETURN",
                    ret_id,
                    &doc_no,
                    now,
                )?;

                if let Some(ref wh_b) = ful_wh_id {
                    tx.execute(
                        "INSERT INTO warehouse_stock (warehouse_id, product_id, business_id, quantity_scaled, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5)
                         ON CONFLICT(warehouse_id, product_id) DO UPDATE SET
                             quantity_scaled = warehouse_stock.quantity_scaled + excluded.quantity_scaled,
                             updated_at = excluded.updated_at",
                        params![
                            wh_b.as_slice(),
                            l.product_id.as_bytes().as_slice(),
                            business_id.as_bytes().as_slice(),
                            l.quantity_scaled,
                            now
                        ],
                    )?;
                }
            }
        }

        if total_refund_minor > 0 {
            tx.execute(
                "INSERT INTO refunds (id, business_id, return_id, method, currency_code, amount_minor, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    EntityId::new_v7().as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    ret_id.as_bytes().as_slice(),
                    refund_method,
                    biz_currency,
                    total_refund_minor,
                    now
                ],
            )?;
        }

        if let Some(key) = clean_idem {
            tx.execute(
                "INSERT INTO sales_return_idempotency (business_id, idempotency_key, return_id, doc_number, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    business_id.as_bytes().as_slice(),
                    key,
                    ret_id.as_bytes().as_slice(),
                    doc_no,
                    now
                ],
            )?;
        }

        Ok(doc_no)
    })
}

/// Lists sales fulfilment lines that still have returnable quantities available.
/// Counts ALL accepted return lines (both restocked and non-restocked) from `sales_return_line_links`.
pub fn list_returnable_fulfilments(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<ReturnableFulfilmentLine>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            f.id,
            f.doc_number,
            so.doc_number,
            so.id,
            COALESCE(c.name, 'Walk-in Customer'),
            fi.product_id,
            p.sku,
            p.name,
            f.dispatch_date_ms,
            fi.quantity_scaled,
            COALESCE((
                SELECT SUM(srl.quantity_scaled)
                FROM sales_return_line_links srl
                WHERE srl.business_id = f.business_id
                  AND srl.fulfilment_id = f.id
                  AND srl.product_id = fi.product_id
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
        let fulfilled_scaled: i64 = r.get(9)?;
        let returned_scaled: i64 = r.get(10)?;
        let trace_count: i64 = r.get(11)?;
        let remaining = fulfilled_scaled.saturating_sub(returned_scaled).max(0);
        Ok(ReturnableFulfilmentLine {
            fulfilment_id: read_id(r.get(0)?)?,
            fulfilment_doc_no: r.get(1)?,
            so_doc_no: r.get(2)?,
            so_id: read_id(r.get(3)?)?,
            customer_name: r.get(4)?,
            product_id: read_id(r.get(5)?)?,
            sku: r.get(6)?,
            product_name: r.get(7)?,
            fulfilled_at_ms: r.get(8)?,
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

/// Lists sales return documents for the business (one row per return document).
pub fn list_sales_returns(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<SalesReturnSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            r.id,
            r.document_number,
            CASE WHEN COUNT(ri.id) > 1 THEN COUNT(ri.id) || ' items' ELSE MIN(p.name) END AS product_summary,
            COALESCE(SUM(ri.quantity_scaled), 0) AS total_qty_scaled,
            r.total_return_minor,
            MIN(ri.restock_flag) AS all_restocked,
            r.reason,
            r.created_at,
            (
                SELECT f.doc_number
                FROM sales_return_line_links srl
                INNER JOIN sales_fulfilments f ON f.id = srl.fulfilment_id
                WHERE srl.business_id = r.business_id AND srl.return_id = r.id
                LIMIT 1
            ) AS fulfilment_doc_no,
            (
                SELECT COALESCE(c.name, 'Walk-in Customer')
                FROM sales_return_line_links srl
                INNER JOIN sales_fulfilments f ON f.id = srl.fulfilment_id
                INNER JOIN sales_orders so ON so.id = f.so_id
                LEFT JOIN customers c ON c.id = so.customer_id
                WHERE srl.business_id = r.business_id AND srl.return_id = r.id
                LIMIT 1
            ) AS customer_name
         FROM returns r
         INNER JOIN return_items ri ON ri.return_id = r.id
         INNER JOIN products p ON p.id = ri.product_id
         WHERE r.business_id = ?1
         GROUP BY r.id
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

/// Fetches the complete header and per-line details of a single sales return document.
pub fn get_sales_return_detail(
    db: &Database,
    business_id: EntityId,
    return_id: EntityId,
) -> Result<SalesReturnDetail, StorageError> {
    let (doc_number, reason, currency_code, total_refund_minor, created_at): (
        String,
        Option<String>,
        String,
        i64,
        i64,
    ) = db.connection().query_row(
        "SELECT document_number, reason, currency_code, total_return_minor, created_at
         FROM returns WHERE id = ?1 AND business_id = ?2",
        params![
            return_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice()
        ],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    let refund_method: Option<String> = db
        .connection()
        .query_row(
            "SELECT method FROM refunds WHERE return_id = ?1 AND business_id = ?2 LIMIT 1",
            params![
                return_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| r.get(0),
        )
        .optional()?;
    let fulfilment_doc_no: Option<String> = db
        .connection()
        .query_row(
            "SELECT f.doc_number
             FROM sales_return_line_links srl
             INNER JOIN sales_fulfilments f ON f.id = srl.fulfilment_id
             WHERE srl.return_id = ?1 AND srl.business_id = ?2 LIMIT 1",
            params![
                return_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| r.get(0),
        )
        .optional()?;
    let customer_name: Option<String> = db
        .connection()
        .query_row(
            "SELECT COALESCE(c.name, 'Walk-in Customer')
             FROM sales_return_line_links srl
             INNER JOIN sales_fulfilments f ON f.id = srl.fulfilment_id
             INNER JOIN sales_orders so ON so.id = f.so_id
             LEFT JOIN customers c ON c.id = so.customer_id
             WHERE srl.return_id = ?1 AND srl.business_id = ?2 LIMIT 1",
            params![
                return_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| r.get(0),
        )
        .optional()?;

    let mut stmt = db.connection().prepare(
        "SELECT
            ri.product_id,
            p.sku,
            p.name,
            ri.quantity_scaled,
            ri.refund_minor,
            ri.restock_flag,
            (
                SELECT f.doc_number
                FROM sales_return_line_links srl
                INNER JOIN sales_fulfilments f ON f.id = srl.fulfilment_id
                WHERE srl.return_item_id = ri.id
                LIMIT 1
            ),
            COALESCE((
                SELECT SUM(lr.qty_restored_scaled)
                FROM inventory_valuation_layer_returns lr
                WHERE lr.return_id = ri.return_id AND lr.product_id = ri.product_id
            ), 0)
         FROM return_items ri
         INNER JOIN products p ON p.id = ri.product_id
         WHERE ri.return_id = ?1
         ORDER BY p.name ASC",
    )?;
    let lines = stmt
        .query_map([return_id.as_bytes().as_slice()], |r| {
            Ok(SalesReturnDetailLine {
                product_id: read_id(r.get(0)?)?,
                sku: r.get(1)?,
                product_name: r.get(2)?,
                quantity_scaled: r.get(3)?,
                refund_minor: r.get(4)?,
                restocked: r.get::<_, i64>(5)? == 1,
                fulfilment_doc_no: r.get(6)?,
                fifo_restored_scaled: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SalesReturnDetail {
        id: return_id,
        doc_number,
        fulfilment_doc_no,
        customer_name,
        reason,
        currency_code,
        total_refund_minor,
        refund_method,
        created_at,
        lines,
    })
}
