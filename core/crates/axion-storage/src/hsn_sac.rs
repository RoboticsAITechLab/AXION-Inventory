//! Optional HSN/SAC Product Tax Classification CRUD & Grouped Outward Tax Summary.
//!
//! Uses `product_tax_classifications` (migration v16). Never fabricates codes:
//! unclassified products are explicitly grouped under `"UNCLASSIFIED"`.

use crate::{Database, StorageError};
use axion_domain::{EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

/// Product paired with its optional HSN/SAC classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductHsnSacRecord {
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product SKU.
    pub sku: String,
    /// Product display name.
    pub product_name: String,
    /// Optional user-assigned HSN/SAC code.
    pub hsn_sac_code: Option<String>,
    /// Optional classification description.
    pub description: Option<String>,
}

/// Aggregated outward tax row grouped by HSN/SAC code (or `"UNCLASSIFIED"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HsnSacSummaryRow {
    /// HSN/SAC code, or `"UNCLASSIFIED"` if the product has no code assigned.
    pub hsn_sac_code: String,
    /// Optional classification description.
    pub description: Option<String>,
    /// Number of invoice line items in this group.
    pub line_count: i64,
    /// Total quantity scaled by 10,000.
    pub total_qty_scaled: i64,
    /// Total taxable value (`line_total - line_tax`) in minor units.
    pub taxable_minor: i64,
    /// Total tax amount in minor units.
    pub tax_minor: i64,
    /// Total invoice line value (`line_total`) in minor units.
    pub total_minor: i64,
}

fn validate_hsn_sac_code(raw: &str) -> Result<String, StorageError> {
    let norm = raw.trim().to_ascii_uppercase();
    if norm.len() < 2 || norm.len() > 12 {
        return Err(StorageError::Conflict(
            "HSN/SAC code must be between 2 and 12 characters.".to_owned(),
        ));
    }
    if !norm.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(StorageError::Conflict(
            "HSN/SAC code may contain only letters and digits.".to_owned(),
        ));
    }
    Ok(norm)
}

/// Assigns, updates, or clears (when `code` is `None`/empty) a product's HSN/SAC code.
pub fn set_product_hsn_sac(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
    hsn_sac_code: Option<&str>,
    description: Option<&str>,
) -> Result<Option<String>, StorageError> {
    let trimmed_opt = hsn_sac_code.map(str::trim).filter(|s| !s.is_empty());
    let validated = trimmed_opt.map(validate_hsn_sac_code).transpose()?;
    let desc = description.map(str::trim).filter(|s| !s.is_empty());
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM products WHERE id = ?1 AND business_id = ?2",
                params![
                    product_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(StorageError::NotFound("Product not found.".to_owned()));
        }

        if let Some(ref code) = validated {
            tx.execute(
                "INSERT INTO product_tax_classifications (
                    product_id, business_id, hsn_sac_code, description, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(product_id) DO UPDATE SET
                    hsn_sac_code = excluded.hsn_sac_code,
                    description = excluded.description,
                    updated_at = excluded.updated_at",
                params![
                    product_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    code,
                    desc,
                    now,
                ],
            )?;
        } else {
            tx.execute(
                "DELETE FROM product_tax_classifications
                 WHERE product_id = ?1 AND business_id = ?2",
                params![
                    product_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
            )?;
        }
        Ok(validated)
    })
}

/// Lists all active products joined with their optional HSN/SAC classification.
pub fn list_product_hsn_sac(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<ProductHsnSacRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT p.id, p.sku, p.name, c.hsn_sac_code, c.description
         FROM products p
         LEFT JOIN product_tax_classifications c ON c.product_id = p.id
         WHERE p.business_id = ?1 AND p.deleted_at IS NULL
         ORDER BY p.sku ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let id_b: [u8; 16] = r.get(0)?;
            Ok(ProductHsnSacRecord {
                product_id: EntityId::from_bytes(id_b),
                sku: r.get(1)?,
                product_name: r.get(2)?,
                hsn_sac_code: r.get(3)?,
                description: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Aggregates outward sales invoice line snapshots by HSN/SAC code.
/// Unclassified products are explicitly grouped under `"UNCLASSIFIED"`.
pub fn get_hsn_sac_outward_summary(
    db: &Database,
    business_id: EntityId,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<Vec<HsnSacSummaryRow>, StorageError> {
    let start = from_ms.unwrap_or(0);
    let end = to_ms.unwrap_or_else(|| UtcTimestamp::now().epoch_millis() + 86_400_000 * 365);
    let mut stmt = db.connection().prepare(
        "SELECT COALESCE(c.hsn_sac_code, 'UNCLASSIFIED') AS code,
                MAX(c.description) AS desc_text,
                COUNT(*) AS line_cnt,
                COALESCE(SUM(sii.quantity_scaled), 0) AS qty_scaled,
                COALESCE(SUM(sii.line_total_minor - sii.line_tax_minor), 0) AS taxable_minor,
                COALESCE(SUM(sii.line_tax_minor), 0) AS tax_minor,
                COALESCE(SUM(sii.line_total_minor), 0) AS total_minor
         FROM sales_invoice_items sii
         INNER JOIN sales_invoices si ON si.id = sii.invoice_id
         LEFT JOIN product_tax_classifications c ON c.product_id = sii.product_id
         WHERE si.business_id = ?1
           AND si.status NOT IN ('CANCELLED', 'VOID')
           AND si.invoice_date_ms >= ?2
           AND si.invoice_date_ms <= ?3
         GROUP BY COALESCE(c.hsn_sac_code, 'UNCLASSIFIED')
         ORDER BY CASE WHEN code = 'UNCLASSIFIED' THEN 1 ELSE 0 END, code ASC",
    )?;
    let rows = stmt
        .query_map(
            params![business_id.as_bytes().as_slice(), start, end],
            |r| {
                Ok(HsnSacSummaryRow {
                    hsn_sac_code: r.get(0)?,
                    description: r.get(1)?,
                    line_count: r.get(2)?,
                    total_qty_scaled: r.get(3)?,
                    taxable_minor: r.get(4)?,
                    tax_minor: r.get(5)?,
                    total_minor: r.get(6)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}
