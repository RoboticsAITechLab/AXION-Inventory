//! Automatic Sales/Purchase Invoice & Payment → General Ledger Posting
//! and Configurable GST Preparation / Reconciliation Summary.
//!
//! Uses the existing `journal_entries` & `journal_lines` tables with deterministic
//! `idempotency_key` values so repeated calls never create duplicate postings.
//! All monetary values are exact integer minor units (`i64`).

use crate::accounting::{JournalEntrySummary, JournalLineInput, create_and_post_journal};
use crate::{Database, StorageError};
use axion_domain::{EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

/// Outward & inward tax summary computed from real invoice snapshots and GL tax accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstSummaryReport {
    /// Optional start date (UTC ms).
    pub from_ms: Option<i64>,
    /// Optional end date (UTC ms).
    pub to_ms: Option<i64>,
    /// Count of non-cancelled sales invoices in range.
    pub outward_invoice_count: i64,
    /// Total outward taxable value (total - tax) in minor units.
    pub outward_taxable_minor: i64,
    /// Total output tax collected on sales invoices in minor units.
    pub output_tax_minor: i64,
    /// Count of non-cancelled purchase invoices in range.
    pub inward_invoice_count: i64,
    /// Total inward taxable value (total - tax) in minor units.
    pub inward_taxable_minor: i64,
    /// Total input tax credit on purchase invoices in minor units.
    pub input_tax_minor: i64,
    /// Net tax liability (`output_tax - input_tax`, negative indicates net credit).
    pub net_tax_liability_minor: i64,
    /// Current GL balance of Output Tax Payable (`2100`) in minor units.
    pub gl_output_tax_minor: i64,
    /// Current GL balance of Input Tax Receivable (`1400`) in minor units.
    pub gl_input_tax_minor: i64,
    /// Whether invoice totals and GL tax accounts match exactly.
    pub is_reconciled: bool,
    /// Preparation/disclaimer note (never claims statutory portal filing).
    pub basis_note: String,
}

fn find_account_id_str(
    db: &Database,
    business_id: EntityId,
    code: &str,
) -> Result<String, StorageError> {
    let raw: Option<Vec<u8>> = db
        .connection()
        .query_row(
            "SELECT id FROM accounts WHERE business_id = ?1 AND code = ?2 AND is_active = 1",
            params![business_id.as_bytes().as_slice(), code],
            |r| r.get(0),
        )
        .optional()?;
    let bytes = raw.ok_or_else(|| {
        StorageError::NotFound(format!(
            "Required system account '{code}' not found. Seed default accounts first."
        ))
    })?;
    let mut arr = [0u8; 16];
    arr.copy_from_slice(&bytes);
    Ok(EntityId::from_bytes(arr).to_string())
}

fn find_existing_journal(
    db: &Database,
    business_id: EntityId,
    idempotency_key: &str,
) -> Result<Option<JournalEntrySummary>, StorageError> {
    let row = db
        .connection()
        .query_row(
            "SELECT je.id, je.doc_number, je.entry_date_ms, je.status, je.source_type,
                je.source_id, je.description,
                COALESCE((SELECT SUM(debit_minor) FROM journal_lines WHERE entry_id = je.id), 0),
                je.reverses_entry_id
         FROM journal_entries je
         WHERE je.business_id = ?1 AND je.idempotency_key = ?2",
            params![business_id.as_bytes().as_slice(), idempotency_key],
            |r| {
                let id_b: [u8; 16] = r.get(0)?;
                let rev_b: Option<[u8; 16]> = r.get(8)?;
                Ok(JournalEntrySummary {
                    id: EntityId::from_bytes(id_b).to_string(),
                    doc_number: r.get(1)?,
                    entry_date_ms: r.get(2)?,
                    status: r.get(3)?,
                    source_type: r.get(4)?,
                    source_id: r.get(5)?,
                    description: r.get(6)?,
                    total_minor: r.get(7)?,
                    reverses_entry_id: rev_b.map(|b| EntityId::from_bytes(b).to_string()),
                })
            },
        )
        .optional()?;
    Ok(row)
}

/// Reads the `auto_post_gl` setting for a business (defaults to `true` for new installations).
pub fn get_auto_post_gl(db: &Database, business_id: EntityId) -> Result<bool, StorageError> {
    let val: Option<i64> = db
        .connection()
        .query_row(
            "SELECT auto_post_gl FROM accounting_settings WHERE business_id = ?1",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(val.map(|v| v != 0).unwrap_or(true))
}

/// Persists the `auto_post_gl` setting for a business.
pub fn set_auto_post_gl(
    db: &mut Database,
    business_id: EntityId,
    enabled: bool,
) -> Result<bool, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO accounting_settings (business_id, auto_post_gl, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(business_id) DO UPDATE SET
                 auto_post_gl = excluded.auto_post_gl,
                 updated_at = excluded.updated_at",
            params![business_id.as_bytes().as_slice(), i64::from(enabled), now],
        )?;
        Ok(enabled)
    })
}

/// Automatically posts an issued Sales Invoice to the General Ledger (idempotent).
///
/// Mapping:
/// - Dr `1200` Accounts Receivable = `total_minor`
/// - Cr `4000` Sales Revenue       = `total_minor - tax_minor`
/// - Cr `2100` Output Tax Payable  = `tax_minor` (when > 0)
pub fn post_sales_invoice_to_gl(
    db: &mut Database,
    business_id: EntityId,
    invoice_id: EntityId,
) -> Result<JournalEntrySummary, StorageError> {
    let idem_key = format!("auto-sinv-{invoice_id}");
    if let Some(existing) = find_existing_journal(db, business_id, &idem_key)? {
        return Ok(existing);
    }

    let row: Option<(String, String, i64, i64, i64)> = db
        .connection()
        .query_row(
            "SELECT doc_number, status, total_minor, tax_minor, invoice_date_ms
             FROM sales_invoices WHERE id = ?1 AND business_id = ?2",
            params![
                invoice_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((doc_no, status, total_minor, tax_minor, date_ms)) = row else {
        return Err(StorageError::NotFound(
            "Sales invoice not found.".to_owned(),
        ));
    };
    if matches!(status.as_str(), "CANCELLED" | "VOID") {
        return Err(StorageError::Conflict(
            "Cannot post a cancelled or void sales invoice to the GL.".to_owned(),
        ));
    }
    if total_minor <= 0 {
        return Err(StorageError::Conflict(
            "Sales invoice total must be positive for GL posting.".to_owned(),
        ));
    }

    let ar = find_account_id_str(db, business_id, "1200")?;
    let rev = find_account_id_str(db, business_id, "4000")?;
    let mut lines = vec![JournalLineInput {
        account_id: ar,
        debit_minor: total_minor,
        credit_minor: 0,
        memo: Some(format!("AR for {doc_no}")),
    }];
    let net_sales = total_minor.saturating_sub(tax_minor.max(0));
    if net_sales > 0 {
        lines.push(JournalLineInput {
            account_id: rev,
            debit_minor: 0,
            credit_minor: net_sales,
            memo: Some(format!("Revenue for {doc_no}")),
        });
    }
    if tax_minor > 0 {
        let out_tax = find_account_id_str(db, business_id, "2100")?;
        lines.push(JournalLineInput {
            account_id: out_tax,
            debit_minor: 0,
            credit_minor: tax_minor,
            memo: Some(format!("Output tax for {doc_no}")),
        });
    }

    create_and_post_journal(
        db,
        business_id,
        date_ms,
        &format!("Auto-post Sales Invoice {doc_no}"),
        "SALES_INVOICE",
        Some(&invoice_id.to_string()),
        Some(&idem_key),
        &lines,
    )
}

/// Resolves the sales payment ID recorded for an invoice (preferring `idempotency_key`
/// for deterministic retry matching, otherwise selecting the most recent payment).
pub fn find_sales_payment_id(
    db: &Database,
    business_id: EntityId,
    invoice_id: EntityId,
    idempotency_key: Option<&str>,
) -> Result<Option<EntityId>, StorageError> {
    let conn = db.connection();
    let bytes: Option<[u8; 16]> = if let Some(key) =
        idempotency_key.filter(|k| !k.trim().is_empty())
    {
        conn.query_row(
            "SELECT id FROM payments
             WHERE business_id = ?1 AND direction = 'IN' AND reference_type = 'SALE' AND idempotency_key = ?2
             LIMIT 1",
            params![business_id.as_bytes().as_slice(), key],
            |r| r.get(0),
        )
        .optional()?
    } else {
        None
    };
    let resolved = match bytes {
        Some(b) => Some(b),
        None => conn
            .query_row(
                "SELECT id FROM payments
                 WHERE business_id = ?1 AND direction = 'IN' AND reference_type = 'SALE' AND reference_id = ?2
                 ORDER BY created_at DESC, rowid DESC LIMIT 1",
                params![business_id.as_bytes().as_slice(), invoice_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?,
    };
    Ok(resolved.map(EntityId::from_bytes))
}

/// Automatically posts a Customer Payment (`payments.direction = 'IN'`) to the GL (idempotent).
///
/// Mapping:
/// - Dr `1000` Cash / `1010` Bank  = `amount_minor`
/// - Cr `1200` Accounts Receivable = `amount_minor`
pub fn post_sales_payment_to_gl(
    db: &mut Database,
    business_id: EntityId,
    payment_id: EntityId,
) -> Result<JournalEntrySummary, StorageError> {
    let idem_key = format!("auto-spay-in-{payment_id}");
    if let Some(existing) = find_existing_journal(db, business_id, &idem_key)? {
        return Ok(existing);
    }

    let row: Option<(String, i64, i64)> = db
        .connection()
        .query_row(
            "SELECT method, amount_minor, created_at
             FROM payments
             WHERE id = ?1 AND business_id = ?2 AND direction = 'IN' AND reference_type = 'SALE'",
            params![
                payment_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((method, amount_minor, created_at)) = row else {
        return Err(StorageError::NotFound(
            "Sales payment not found.".to_owned(),
        ));
    };

    let cash_or_bank = if method.eq_ignore_ascii_case("CASH") {
        find_account_id_str(db, business_id, "1000")?
    } else {
        find_account_id_str(db, business_id, "1010")?
    };
    let ar = find_account_id_str(db, business_id, "1200")?;

    create_and_post_journal(
        db,
        business_id,
        created_at,
        &format!("Auto-post Customer Payment ({method})"),
        "SALES_PAYMENT",
        Some(&payment_id.to_string()),
        Some(&idem_key),
        &[
            JournalLineInput {
                account_id: cash_or_bank,
                debit_minor: amount_minor,
                credit_minor: 0,
                memo: Some(format!("Received via {method}")),
            },
            JournalLineInput {
                account_id: ar,
                debit_minor: 0,
                credit_minor: amount_minor,
                memo: Some("Settle AR".to_owned()),
            },
        ],
    )
}

/// Automatically posts a Purchase Invoice to the General Ledger (idempotent).
///
/// Mapping:
/// - Dr `1300` Inventory Asset      = `total_minor - tax_minor`
/// - Dr `1400` Input Tax Receivable = `tax_minor` (when > 0)
/// - Cr `2000` Accounts Payable     = `total_minor`
pub fn post_purchase_invoice_to_gl(
    db: &mut Database,
    business_id: EntityId,
    purchase_invoice_id: EntityId,
) -> Result<JournalEntrySummary, StorageError> {
    let idem_key = format!("auto-pinv-{purchase_invoice_id}");
    if let Some(existing) = find_existing_journal(db, business_id, &idem_key)? {
        return Ok(existing);
    }

    let row: Option<(String, String, i64, i64, i64)> = db
        .connection()
        .query_row(
            "SELECT doc_number, status, total_minor, tax_minor, invoice_date_ms
             FROM purchase_invoices WHERE id = ?1 AND business_id = ?2",
            params![
                purchase_invoice_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((doc_no, status, total_minor, tax_minor, date_ms)) = row else {
        return Err(StorageError::NotFound(
            "Purchase invoice not found.".to_owned(),
        ));
    };
    if status == "CANCELLED" {
        return Err(StorageError::Conflict(
            "Cannot post a cancelled purchase invoice to the GL.".to_owned(),
        ));
    }
    if total_minor <= 0 {
        return Err(StorageError::Conflict(
            "Purchase invoice total must be positive for GL posting.".to_owned(),
        ));
    }

    let inv = find_account_id_str(db, business_id, "1300")?;
    let ap = find_account_id_str(db, business_id, "2000")?;
    let mut lines = Vec::new();
    let net_cost = total_minor.saturating_sub(tax_minor.max(0));
    if net_cost > 0 {
        lines.push(JournalLineInput {
            account_id: inv,
            debit_minor: net_cost,
            credit_minor: 0,
            memo: Some(format!("Inventory cost for {doc_no}")),
        });
    }
    if tax_minor > 0 {
        let in_tax = find_account_id_str(db, business_id, "1400")?;
        lines.push(JournalLineInput {
            account_id: in_tax,
            debit_minor: tax_minor,
            credit_minor: 0,
            memo: Some(format!("Input tax for {doc_no}")),
        });
    }
    lines.push(JournalLineInput {
        account_id: ap,
        debit_minor: 0,
        credit_minor: total_minor,
        memo: Some(format!("AP for {doc_no}")),
    });

    create_and_post_journal(
        db,
        business_id,
        date_ms,
        &format!("Auto-post Purchase Invoice {doc_no}"),
        "PURCHASE_INVOICE",
        Some(&purchase_invoice_id.to_string()),
        Some(&idem_key),
        &lines,
    )
}

/// Automatically posts a Supplier Payment to the General Ledger (idempotent).
///
/// Mapping:
/// - Dr `2000` Accounts Payable    = `amount_minor`
/// - Cr `1000` Cash / `1010` Bank  = `amount_minor`
pub fn post_supplier_payment_to_gl(
    db: &mut Database,
    business_id: EntityId,
    supplier_payment_id: EntityId,
) -> Result<JournalEntrySummary, StorageError> {
    let idem_key = format!("auto-sup-pay-{supplier_payment_id}");
    if let Some(existing) = find_existing_journal(db, business_id, &idem_key)? {
        return Ok(existing);
    }

    let row: Option<(String, String, String, i64, i64)> = db
        .connection()
        .query_row(
            "SELECT doc_number, status, method, amount_minor, payment_date_ms
             FROM supplier_payments WHERE id = ?1 AND business_id = ?2",
            params![
                supplier_payment_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((doc_no, status, method, amount_minor, date_ms)) = row else {
        return Err(StorageError::NotFound(
            "Supplier payment not found.".to_owned(),
        ));
    };
    if status != "POSTED" {
        return Err(StorageError::Conflict(
            "Cannot post a reversed supplier payment to the GL.".to_owned(),
        ));
    }

    let ap = find_account_id_str(db, business_id, "2000")?;
    let cash_or_bank = if method.eq_ignore_ascii_case("CASH") {
        find_account_id_str(db, business_id, "1000")?
    } else {
        find_account_id_str(db, business_id, "1010")?
    };

    create_and_post_journal(
        db,
        business_id,
        date_ms,
        &format!("Auto-post Supplier Payment {doc_no}"),
        "SUPPLIER_PAYMENT",
        Some(&supplier_payment_id.to_string()),
        Some(&idem_key),
        &[
            JournalLineInput {
                account_id: ap,
                debit_minor: amount_minor,
                credit_minor: 0,
                memo: Some(format!("Settle AP ({doc_no})")),
            },
            JournalLineInput {
                account_id: cash_or_bank,
                debit_minor: 0,
                credit_minor: amount_minor,
                memo: Some(format!("Paid via {method}")),
            },
        ],
    )
}

/// Computes a GST/tax preparation & GL reconciliation summary from real invoice snapshots.
pub fn get_gst_summary(
    db: &Database,
    business_id: EntityId,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<GstSummaryReport, StorageError> {
    let conn = db.connection();
    let bid = business_id.as_bytes().as_slice();
    let start = from_ms.unwrap_or(0);
    let end = to_ms.unwrap_or_else(|| UtcTimestamp::now().epoch_millis() + 86_400_000 * 365);

    let (out_cnt, out_total, out_tax): (i64, i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_minor), 0), COALESCE(SUM(tax_minor), 0)
         FROM sales_invoices
         WHERE business_id = ?1 AND status NOT IN ('CANCELLED', 'VOID')
           AND invoice_date_ms >= ?2 AND invoice_date_ms <= ?3",
        params![bid, start, end],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let (in_cnt, in_total, in_tax): (i64, i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_minor), 0), COALESCE(SUM(tax_minor), 0)
         FROM purchase_invoices
         WHERE business_id = ?1 AND status != 'CANCELLED'
           AND invoice_date_ms >= ?2 AND invoice_date_ms <= ?3",
        params![bid, start, end],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;

    let gl_output_tax_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(jl.credit_minor - jl.debit_minor), 0)
         FROM journal_lines jl
         INNER JOIN journal_entries je ON je.id = jl.entry_id
         INNER JOIN accounts a ON a.id = jl.account_id
         WHERE je.business_id = ?1 AND je.status = 'POSTED' AND a.code = '2100'
           AND je.entry_date_ms >= ?2 AND je.entry_date_ms <= ?3",
        params![bid, start, end],
        |r| r.get(0),
    )?;
    let gl_input_tax_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(jl.debit_minor - jl.credit_minor), 0)
         FROM journal_lines jl
         INNER JOIN journal_entries je ON je.id = jl.entry_id
         INNER JOIN accounts a ON a.id = jl.account_id
         WHERE je.business_id = ?1 AND je.status = 'POSTED' AND a.code = '1400'
           AND je.entry_date_ms >= ?2 AND je.entry_date_ms <= ?3",
        params![bid, start, end],
        |r| r.get(0),
    )?;

    let outward_taxable_minor = out_total.saturating_sub(out_tax).max(0);
    let inward_taxable_minor = in_total.saturating_sub(in_tax).max(0);
    let net_tax_liability_minor = out_tax.saturating_sub(in_tax);
    let is_reconciled = gl_output_tax_minor == out_tax && gl_input_tax_minor == in_tax;

    Ok(GstSummaryReport {
        from_ms,
        to_ms,
        outward_invoice_count: out_cnt,
        outward_taxable_minor,
        output_tax_minor: out_tax,
        inward_invoice_count: in_cnt,
        inward_taxable_minor,
        input_tax_minor: in_tax,
        net_tax_liability_minor,
        gl_output_tax_minor,
        gl_input_tax_minor,
        is_reconciled,
        basis_note: "Preparation/reconciliation summary derived from stored invoice tax snapshots and GL accounts 2100/1400. Not a direct tax authority portal filing.".to_owned(),
    })
}

/// Resolves a `sales_fulfilments.id` by its document number (`SHP-...`).
pub fn find_fulfilment_id_by_doc_no(
    db: &Database,
    business_id: EntityId,
    doc_number: &str,
) -> Result<Option<EntityId>, StorageError> {
    let bytes: Option<[u8; 16]> = db
        .connection()
        .query_row(
            "SELECT id FROM sales_fulfilments
             WHERE business_id = ?1 AND doc_number = ?2
             LIMIT 1",
            params![business_id.as_bytes().as_slice(), doc_number.trim()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(bytes.map(EntityId::from_bytes))
}

/// Computes the exact integer FIFO cost consumed for a sales fulfilment.
/// Uses `i128` accumulation so large quantities/costs never overflow or touch floats.
pub fn compute_fulfilment_fifo_cogs_minor(
    db: &Database,
    business_id: EntityId,
    fulfilment_id: EntityId,
) -> Result<i64, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT qty_consumed_scaled, unit_cost_minor
         FROM inventory_valuation_layer_consumptions
         WHERE business_id = ?1 AND fulfilment_id = ?2",
    )?;
    let rows = stmt.query_map(
        params![
            business_id.as_bytes().as_slice(),
            fulfilment_id.as_bytes().as_slice()
        ],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
    )?;
    let mut total: i128 = 0;
    for row in rows {
        let (qty_scaled, unit_cost_minor) = row?;
        let line_cost =
            (i128::from(qty_scaled.max(0)) * i128::from(unit_cost_minor.max(0))) / 10_000;
        total = total
            .checked_add(line_cost)
            .ok_or_else(|| StorageError::Conflict("FIFO COGS total overflow.".to_owned()))?;
    }
    i64::try_from(total)
        .map_err(|_| StorageError::Conflict("FIFO COGS total exceeds i64 range.".to_owned()))
}

/// Automatically posts FIFO COGS for a Sales Fulfilment to the General Ledger (idempotent).
///
/// Mapping (derived strictly from `inventory_valuation_layer_consumptions`):
/// - Dr `5000` Cost of Goods Sold = exact consumed FIFO cost
/// - Cr `1300` Inventory Asset    = exact consumed FIFO cost
pub fn post_cogs_for_fulfilment_to_gl(
    db: &mut Database,
    business_id: EntityId,
    fulfilment_id: EntityId,
) -> Result<JournalEntrySummary, StorageError> {
    let idem_key = format!("auto-cogs-ful-{fulfilment_id}");
    if let Some(existing) = find_existing_journal(db, business_id, &idem_key)? {
        return Ok(existing);
    }

    let row: Option<(String, i64)> = db
        .connection()
        .query_row(
            "SELECT doc_number, dispatch_date_ms
             FROM sales_fulfilments WHERE id = ?1 AND business_id = ?2",
            params![
                fulfilment_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((doc_no, dispatch_date_ms)) = row else {
        return Err(StorageError::NotFound(
            "Sales fulfilment not found.".to_owned(),
        ));
    };

    let cogs_minor = compute_fulfilment_fifo_cogs_minor(db, business_id, fulfilment_id)?;
    if cogs_minor <= 0 {
        return Err(StorageError::Conflict(format!(
            "No positive FIFO cost layers consumed for fulfilment '{doc_no}'."
        )));
    }

    let cogs_acct = find_account_id_str(db, business_id, "5000")?;
    let inv_acct = find_account_id_str(db, business_id, "1300")?;

    create_and_post_journal(
        db,
        business_id,
        dispatch_date_ms,
        &format!("Auto-post FIFO COGS for Fulfilment {doc_no}"),
        "SALES_FULFILMENT_COGS",
        Some(&fulfilment_id.to_string()),
        Some(&idem_key),
        &[
            JournalLineInput {
                account_id: cogs_acct,
                debit_minor: cogs_minor,
                credit_minor: 0,
                memo: Some(format!("FIFO COGS for {doc_no}")),
            },
            JournalLineInput {
                account_id: inv_acct,
                debit_minor: 0,
                credit_minor: cogs_minor,
                memo: Some(format!("Inventory issued for {doc_no}")),
            },
        ],
    )
}

/// Resolves a `returns.id` (sales return) by its document number (`SRET-...`).
pub fn find_sales_return_id_by_doc_no(
    db: &Database,
    business_id: EntityId,
    doc_number: &str,
) -> Result<Option<EntityId>, StorageError> {
    let bytes: Option<[u8; 16]> = db
        .connection()
        .query_row(
            "SELECT id FROM returns
             WHERE business_id = ?1 AND document_number = ?2
             LIMIT 1",
            params![business_id.as_bytes().as_slice(), doc_number.trim()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(bytes.map(EntityId::from_bytes))
}

/// Computes the exact integer FIFO cost restored by a sales return.
pub fn compute_sales_return_restored_cost_minor(
    db: &Database,
    business_id: EntityId,
    return_id: EntityId,
) -> Result<i64, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT qty_restored_scaled, unit_cost_minor
         FROM inventory_valuation_layer_returns
         WHERE business_id = ?1 AND return_id = ?2",
    )?;
    let rows = stmt.query_map(
        params![
            business_id.as_bytes().as_slice(),
            return_id.as_bytes().as_slice()
        ],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
    )?;
    let mut total: i128 = 0;
    for row in rows {
        let (qty_scaled, unit_cost_minor) = row?;
        let line_cost =
            (i128::from(qty_scaled.max(0)) * i128::from(unit_cost_minor.max(0))) / 10_000;
        total = total
            .checked_add(line_cost)
            .ok_or_else(|| StorageError::Conflict("Sales return FIFO cost overflow.".to_owned()))?;
    }
    i64::try_from(total)
        .map_err(|_| StorageError::Conflict("Sales return FIFO cost exceeds i64 range.".to_owned()))
}

/// Automatically posts a Sales Return to the General Ledger (idempotent).
///
/// Mapping:
/// - Revenue / Refund leg (when `total_return_minor > 0`):
///   - Dr `4000` Sales Revenue = `total_return_minor`
///   - Cr `1000` Cash (if CASH refund) / `1010` Bank (other refund) / `1200` AR (no refund)
/// - Restock / COGS reversal leg (when FIFO layers were restored):
///   - Dr `1300` Inventory Asset    = `restored_cost_minor`
///   - Cr `5000` Cost of Goods Sold = `restored_cost_minor`
pub fn post_sales_return_to_gl(
    db: &mut Database,
    business_id: EntityId,
    return_id: EntityId,
) -> Result<JournalEntrySummary, StorageError> {
    let idem_key = format!("auto-sret-{return_id}");
    if let Some(existing) = find_existing_journal(db, business_id, &idem_key)? {
        return Ok(existing);
    }

    let row: Option<(String, i64, i64, i64)> = db
        .connection()
        .query_row(
            "SELECT document_number, total_return_minor, tax_minor, created_at
             FROM returns WHERE id = ?1 AND business_id = ?2",
            params![
                return_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((doc_no, total_return_minor, tax_minor, created_at)) = row else {
        return Err(StorageError::NotFound("Sales return not found.".to_owned()));
    };

    let refund_method: Option<String> = db
        .connection()
        .query_row(
            "SELECT method FROM refunds
             WHERE business_id = ?1 AND return_id = ?2
             ORDER BY created_at DESC LIMIT 1",
            params![
                business_id.as_bytes().as_slice(),
                return_id.as_bytes().as_slice()
            ],
            |r| r.get(0),
        )
        .optional()?;

    let restored_cost_minor = compute_sales_return_restored_cost_minor(db, business_id, return_id)?;
    let refund_minor = total_return_minor.max(0);
    let rev_tax_minor = tax_minor.max(0).min(refund_minor);
    let net_revenue_minor = refund_minor.saturating_sub(rev_tax_minor);
    if refund_minor <= 0 && restored_cost_minor <= 0 {
        return Err(StorageError::Conflict(format!(
            "Sales return '{doc_no}' has zero refund and zero restored FIFO cost."
        )));
    }

    let mut lines = Vec::new();
    if refund_minor > 0 {
        let credit_acct = match refund_method.as_deref() {
            Some(m) if m.eq_ignore_ascii_case("CASH") => {
                find_account_id_str(db, business_id, "1000")?
            }
            Some(_) => find_account_id_str(db, business_id, "1010")?,
            None => find_account_id_str(db, business_id, "1200")?,
        };
        let memo_credit = match refund_method.as_deref() {
            Some(m) => format!("Refund via {m} ({doc_no})"),
            None => format!("AR credit for {doc_no}"),
        };
        if net_revenue_minor > 0 {
            let rev_acct = find_account_id_str(db, business_id, "4000")?;
            lines.push(JournalLineInput {
                account_id: rev_acct,
                debit_minor: net_revenue_minor,
                credit_minor: 0,
                memo: Some(format!("Sales return revenue reversal ({doc_no})")),
            });
        }
        if rev_tax_minor > 0 {
            let out_tax_acct = find_account_id_str(db, business_id, "2100")?;
            lines.push(JournalLineInput {
                account_id: out_tax_acct,
                debit_minor: rev_tax_minor,
                credit_minor: 0,
                memo: Some(format!("Output tax reversal ({doc_no})")),
            });
        }
        lines.push(JournalLineInput {
            account_id: credit_acct,
            debit_minor: 0,
            credit_minor: refund_minor,
            memo: Some(memo_credit),
        });
    }
    if restored_cost_minor > 0 {
        let inv_acct = find_account_id_str(db, business_id, "1300")?;
        let cogs_acct = find_account_id_str(db, business_id, "5000")?;
        lines.push(JournalLineInput {
            account_id: inv_acct,
            debit_minor: restored_cost_minor,
            credit_minor: 0,
            memo: Some(format!("Inventory restocked ({doc_no})")),
        });
        lines.push(JournalLineInput {
            account_id: cogs_acct,
            debit_minor: 0,
            credit_minor: restored_cost_minor,
            memo: Some(format!("COGS reversed ({doc_no})")),
        });
    }

    create_and_post_journal(
        db,
        business_id,
        created_at,
        &format!("Auto-post Sales Return {doc_no}"),
        "SALES_RETURN",
        Some(&return_id.to_string()),
        Some(&idem_key),
        &lines,
    )
}

/// Resolves a `purchase_returns.id` by its document number (`PRET-...`).
pub fn find_purchase_return_id_by_doc_no(
    db: &Database,
    business_id: EntityId,
    doc_number: &str,
) -> Result<Option<EntityId>, StorageError> {
    let bytes: Option<[u8; 16]> = db
        .connection()
        .query_row(
            "SELECT id FROM purchase_returns
             WHERE business_id = ?1 AND doc_number = ?2
             LIMIT 1",
            params![business_id.as_bytes().as_slice(), doc_number.trim()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(bytes.map(EntityId::from_bytes))
}

/// Automatically posts a Purchase Return to the General Ledger (idempotent).
///
/// Mapping:
/// - Dr `2000` Accounts Payable = `credit_total_minor`
/// - Cr `1300` Inventory Asset  = `credit_total_minor`
pub fn post_purchase_return_to_gl(
    db: &mut Database,
    business_id: EntityId,
    purchase_return_id: EntityId,
) -> Result<JournalEntrySummary, StorageError> {
    let idem_key = format!("auto-pret-{purchase_return_id}");
    if let Some(existing) = find_existing_journal(db, business_id, &idem_key)? {
        return Ok(existing);
    }

    let row: Option<(String, i64, i64, i64)> = db
        .connection()
        .query_row(
            "SELECT doc_number, credit_total_minor, tax_minor, created_at
             FROM purchase_returns WHERE id = ?1 AND business_id = ?2",
            params![
                purchase_return_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((doc_no, credit_total_minor, tax_minor, created_at)) = row else {
        return Err(StorageError::NotFound(
            "Purchase return not found.".to_owned(),
        ));
    };
    if credit_total_minor <= 0 {
        return Err(StorageError::Conflict(format!(
            "Purchase return '{doc_no}' credit total must be positive for GL posting."
        )));
    }

    let rev_tax_minor = tax_minor.max(0).min(credit_total_minor);
    let net_inv_minor = credit_total_minor.saturating_sub(rev_tax_minor);

    let ap_acct = find_account_id_str(db, business_id, "2000")?;
    let mut lines = vec![JournalLineInput {
        account_id: ap_acct,
        debit_minor: credit_total_minor,
        credit_minor: 0,
        memo: Some(format!("AP credit for {doc_no}")),
    }];
    if net_inv_minor > 0 {
        let inv_acct = find_account_id_str(db, business_id, "1300")?;
        lines.push(JournalLineInput {
            account_id: inv_acct,
            debit_minor: 0,
            credit_minor: net_inv_minor,
            memo: Some(format!("Inventory returned ({doc_no})")),
        });
    }
    if rev_tax_minor > 0 {
        let in_tax_acct = find_account_id_str(db, business_id, "1400")?;
        lines.push(JournalLineInput {
            account_id: in_tax_acct,
            debit_minor: 0,
            credit_minor: rev_tax_minor,
            memo: Some(format!("Input tax reversal ({doc_no})")),
        });
    }

    create_and_post_journal(
        db,
        business_id,
        created_at,
        &format!("Auto-post Purchase Return {doc_no}"),
        "PURCHASE_RETURN",
        Some(&purchase_return_id.to_string()),
        Some(&idem_key),
        &lines,
    )
}
