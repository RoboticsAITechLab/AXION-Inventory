//! Storage layer for the Universal Multi-Component Tax Engine (Phase 3).
//!
//! Resolves `tax_profiles` + `tax_components` from SQLite, computes exact
//! component-level tax breakdowns via `axion_domain::calculate_universal_tax`,
//! and persists/reads immutable snapshots in `tax_breakdown_lines` (migration v18).

use crate::{Database, StorageError};
use axion_domain::{
    Currency, EntityId, RoundingMode, TaxCalculationResult, TaxComponentSpec, UtcTimestamp,
    calculate_universal_tax,
};
use rusqlite::{OptionalExtension, params};

/// Persisted immutable tax breakdown row for a document line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxBreakdownLineRecord {
    /// Snapshot row UUID.
    pub id: String,
    /// Document type (`SALES_ORDER`, `SALES_INVOICE`, `PURCHASE_ORDER`, `PURCHASE_INVOICE`).
    pub document_type: String,
    /// Parent document UUID.
    pub document_id: String,
    /// Parent document line UUID.
    pub line_id: String,
    /// Optional source tax profile UUID.
    pub tax_profile_id: Option<String>,
    /// Component code (e.g. `STATE_TAX`, `LOCAL_TAX`, `GST`, `PST`, `VAT`, `CGST`, `SGST`).
    pub component_code: String,
    /// Human-readable label.
    pub component_label: String,
    /// Optional jurisdiction.
    pub jurisdiction: Option<String>,
    /// Rate in basis points.
    pub rate_bps: i64,
    /// Whether the source line was tax-inclusive.
    pub is_inclusive: bool,
    /// Net taxable base in minor units.
    pub taxable_minor: i64,
    /// Computed component tax in minor units.
    pub tax_minor: i64,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Snapshot creation timestamp (UTC epoch ms).
    pub created_at: i64,
}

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

/// Loads a tax profile's flags and ordered component definitions inside an open connection.
fn load_profile_spec(
    conn: &rusqlite::Connection,
    business_id: EntityId,
    tax_profile_id: EntityId,
) -> Result<(bool, bool, Vec<TaxComponentSpec>), StorageError> {
    let profile: Option<(i64, i64)> = conn
        .query_row(
            "SELECT is_inclusive, is_exempt FROM tax_profiles WHERE id = ?1 AND business_id = ?2",
            params![
                tax_profile_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (is_inc, is_ex) = profile.ok_or_else(|| {
        StorageError::NotFound("Tax profile not found for this business.".to_owned())
    })?;

    let mut stmt = conn.prepare(
        "SELECT code, label, rate_bps, jurisdiction
         FROM tax_components
         WHERE tax_profile_id = ?1
         ORDER BY sort_order ASC, code ASC",
    )?;
    let components = stmt
        .query_map([tax_profile_id.as_bytes().as_slice()], |r| {
            Ok(TaxComponentSpec {
                code: r.get(0)?,
                label: r.get(1)?,
                rate_bps: r.get(2)?,
                jurisdiction: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok((is_inc != 0, is_ex != 0, components))
}

/// Read-only tax calculation preview for a given `tax_profile_id` and net line amount.
pub fn calculate_tax_preview(
    db: &Database,
    business_id: EntityId,
    tax_profile_id: EntityId,
    net_amount_minor: i64,
    currency_code: &str,
) -> Result<TaxCalculationResult, StorageError> {
    let currency = Currency::from_code(currency_code)?;
    let (is_inclusive, is_exempt, components) =
        load_profile_spec(db.connection(), business_id, tax_profile_id)?;
    let result = calculate_universal_tax(
        net_amount_minor,
        currency,
        is_inclusive,
        is_exempt,
        &components,
        RoundingMode::HalfEven,
    )?;
    Ok(result)
}

/// Computes multi-component tax for a document line and snapshots every component
/// into `tax_breakdown_lines` atomically inside a write transaction.
#[allow(clippy::too_many_arguments)]
pub fn snapshot_tax_breakdown_for_line(
    db: &mut Database,
    business_id: EntityId,
    document_type: &str,
    document_id: EntityId,
    line_id: EntityId,
    tax_profile_id: EntityId,
    net_amount_minor: i64,
    currency_code: &str,
) -> Result<TaxCalculationResult, StorageError> {
    let doc_type = document_type.trim().to_ascii_uppercase();
    if !matches!(
        doc_type.as_str(),
        "SALES_ORDER" | "SALES_INVOICE" | "PURCHASE_ORDER" | "PURCHASE_INVOICE"
    ) {
        return Err(StorageError::Conflict(format!(
            "Unsupported document_type '{document_type}'."
        )));
    }
    let currency = Currency::from_code(currency_code)?;
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let (is_inclusive, is_exempt, components) =
            load_profile_spec(tx, business_id, tax_profile_id)?;
        let calc = calculate_universal_tax(
            net_amount_minor,
            currency,
            is_inclusive,
            is_exempt,
            &components,
            RoundingMode::HalfEven,
        )?;

        for comp in &calc.components {
            let row_id = EntityId::new_v7();
            tx.execute(
                "INSERT INTO tax_breakdown_lines (
                    id, business_id, document_type, document_id, line_id, tax_profile_id,
                    component_code, component_label, jurisdiction, rate_bps, is_inclusive,
                    taxable_minor, tax_minor, currency_code, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    row_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    doc_type,
                    document_id.as_bytes().as_slice(),
                    line_id.as_bytes().as_slice(),
                    tax_profile_id.as_bytes().as_slice(),
                    comp.code,
                    comp.label,
                    comp.jurisdiction,
                    comp.rate_bps,
                    i64::from(calc.is_inclusive),
                    comp.taxable_minor,
                    comp.tax_minor,
                    calc.currency_code,
                    now,
                ],
            )?;
        }
        Ok(calc)
    })
}

/// Lists immutable tax breakdown snapshots for a given document.
pub fn list_tax_breakdown_for_document(
    db: &Database,
    business_id: EntityId,
    document_type: &str,
    document_id: EntityId,
) -> Result<Vec<TaxBreakdownLineRecord>, StorageError> {
    let doc_type = document_type.trim().to_ascii_uppercase();
    let mut stmt = db.connection().prepare(
        "SELECT id, document_type, document_id, line_id, tax_profile_id,
                component_code, component_label, jurisdiction, rate_bps, is_inclusive,
                taxable_minor, tax_minor, currency_code, created_at
         FROM tax_breakdown_lines
         WHERE business_id = ?1 AND document_type = ?2 AND document_id = ?3
         ORDER BY created_at ASC, component_code ASC",
    )?;
    let rows = stmt
        .query_map(
            params![
                business_id.as_bytes().as_slice(),
                doc_type,
                document_id.as_bytes().as_slice()
            ],
            |r| {
                let id = read_id(r.get(0)?)?;
                let doc_id = read_id(r.get(2)?)?;
                let line_id = read_id(r.get(3)?)?;
                let prof_b: Option<Vec<u8>> = r.get(4)?;
                let prof_id = match prof_b {
                    Some(b) => Some(read_id(b)?.to_string()),
                    None => None,
                };
                Ok(TaxBreakdownLineRecord {
                    id: id.to_string(),
                    document_type: r.get(1)?,
                    document_id: doc_id.to_string(),
                    line_id: line_id.to_string(),
                    tax_profile_id: prof_id,
                    component_code: r.get(5)?,
                    component_label: r.get(6)?,
                    jurisdiction: r.get(7)?,
                    rate_bps: r.get(8)?,
                    is_inclusive: r.get::<_, i64>(9)? != 0,
                    taxable_minor: r.get(10)?,
                    tax_minor: r.get(11)?,
                    currency_code: r.get(12)?,
                    created_at: r.get(13)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}
