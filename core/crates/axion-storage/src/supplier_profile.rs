//! Extended Supplier Profile CRUD & Supplier Product Catalogue CRUD (Part 3 completion).
//!
//! Uses existing columns across migrations `0001`, `0004`, and `0012` without adding
//! duplicate tables or columns. `last_price_minor` on `supplier_products` is updated
//! strictly from completed GRNs, never from draft purchase orders.

use crate::commerce::read_id;
use crate::connection::Database;
use crate::error::StorageError;
use axion_domain::{Currency, EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

/// Complete supplier commercial profile record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierProfile {
    /// Supplier UUIDv7.
    pub id: EntityId,
    /// Optional unique supplier code.
    pub supplier_code: Option<String>,
    /// Display name.
    pub name: String,
    /// Legal/registered business name.
    pub legal_name: Option<String>,
    /// Primary contact person.
    pub contact_name: Option<String>,
    /// Phone number.
    pub phone: Option<String>,
    /// Email address.
    pub email: Option<String>,
    /// Website URL.
    pub website: Option<String>,
    /// Tax registration identifier.
    pub tax_identifier: Option<String>,
    /// General address.
    pub address: Option<String>,
    /// Billing address.
    pub billing_address: Option<String>,
    /// Shipping address.
    pub shipping_address: Option<String>,
    /// City.
    pub city: Option<String>,
    /// State / province.
    pub state: Option<String>,
    /// Country / region.
    pub country: Option<String>,
    /// Postal / ZIP code.
    pub postal_code: Option<String>,
    /// Payment terms in days.
    pub payment_terms_days: i64,
    /// Preferred ISO 4217 currency code.
    pub currency_code: Option<String>,
    /// Credit limit in minor units.
    pub credit_limit_minor: i64,
    /// Default lead time in days.
    pub lead_time_days: i64,
    /// Internal supplier notes.
    pub notes: Option<String>,
    /// Active flag.
    pub is_active: bool,
    /// Outstanding payable computed from approved/partially paid purchase invoices.
    pub outstanding_minor: i64,
}

/// Validated input for creating or updating an extended supplier profile.
#[derive(Debug, Clone)]
pub struct SupplierProfileInput {
    /// Optional unique supplier code.
    pub supplier_code: Option<String>,
    /// Required supplier display name.
    pub name: String,
    /// Optional legal name.
    pub legal_name: Option<String>,
    /// Optional contact person.
    pub contact_name: Option<String>,
    /// Optional phone.
    pub phone: Option<String>,
    /// Optional email.
    pub email: Option<String>,
    /// Optional website URL (`http://` or `https://`).
    pub website: Option<String>,
    /// Optional tax identifier.
    pub tax_identifier: Option<String>,
    /// Optional billing address.
    pub billing_address: Option<String>,
    /// Optional shipping address.
    pub shipping_address: Option<String>,
    /// Optional city.
    pub city: Option<String>,
    /// Optional state / province.
    pub state: Option<String>,
    /// Optional country / region.
    pub country: Option<String>,
    /// Optional postal / ZIP code.
    pub postal_code: Option<String>,
    /// Payment terms in days (`>= 0`).
    pub payment_terms_days: i64,
    /// Optional ISO 4217 currency code.
    pub currency_code: Option<String>,
    /// Credit limit in minor units (`>= 0`).
    pub credit_limit_minor: i64,
    /// Default lead time in days (`>= 0`).
    pub lead_time_days: i64,
    /// Optional notes.
    pub notes: Option<String>,
}

/// Supplier-product catalogue mapping record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplierProductRecord {
    /// Mapping UUIDv7.
    pub id: EntityId,
    /// Supplier UUIDv7.
    pub supplier_id: EntityId,
    /// Supplier display name.
    pub supplier_name: String,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// AXION product SKU.
    pub sku: String,
    /// AXION product name.
    pub product_name: String,
    /// Supplier-specific SKU / reference.
    pub supplier_sku: Option<String>,
    /// Minimum order quantity scaled by 10,000.
    pub moq_scaled: i64,
    /// Supplier-specific lead time in days.
    pub lead_time_days: i64,
    /// Last actual purchase price from completed GRNs (minor units).
    pub last_price_minor: i64,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Whether this supplier is the preferred supplier for this product.
    pub is_preferred: bool,
    /// Notes.
    pub notes: Option<String>,
    /// Last updated timestamp (UTC ms).
    pub updated_at_ms: i64,
}

/// Input for creating or updating a supplier-product mapping.
#[derive(Debug, Clone)]
pub struct SupplierProductInput {
    /// Supplier UUIDv7.
    pub supplier_id: EntityId,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Optional supplier SKU.
    pub supplier_sku: Option<String>,
    /// Minimum order quantity scaled by 10,000 (`> 0`).
    pub moq_scaled: i64,
    /// Lead time in days (`>= 0`).
    pub lead_time_days: i64,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Preferred supplier flag (at most one preferred per product).
    pub is_preferred: bool,
    /// Optional notes.
    pub notes: Option<String>,
}

fn clean_opt(s: &Option<String>) -> Option<String> {
    s.as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn validate_supplier_input(input: &SupplierProfileInput) -> Result<(), StorageError> {
    if input.name.trim().is_empty() {
        return Err(StorageError::Conflict(
            "Supplier name is required.".to_owned(),
        ));
    }
    if let Some(email) = clean_opt(&input.email) {
        let parts: Vec<&str> = email.split('@').collect();
        if parts.len() != 2 || parts[0].is_empty() || !parts[1].contains('.') {
            return Err(StorageError::Conflict(
                "Invalid supplier email format.".to_owned(),
            ));
        }
    }
    if let Some(website) = clean_opt(&input.website) {
        let lower = website.to_ascii_lowercase();
        if !lower.starts_with("http://") && !lower.starts_with("https://") {
            return Err(StorageError::Conflict(
                "Supplier website must start with http:// or https://.".to_owned(),
            ));
        }
    }
    if input.credit_limit_minor < 0 {
        return Err(StorageError::Conflict(
            "Credit limit cannot be negative.".to_owned(),
        ));
    }
    if input.lead_time_days < 0 {
        return Err(StorageError::Conflict(
            "Lead time cannot be negative.".to_owned(),
        ));
    }
    if input.payment_terms_days < 0 {
        return Err(StorageError::Conflict(
            "Payment terms cannot be negative.".to_owned(),
        ));
    }
    if let Some(cc) = clean_opt(&input.currency_code) {
        Currency::from_code(&cc)?;
    }
    Ok(())
}

/// Creates a supplier with full extended commercial profile fields.
pub fn create_supplier_profile(
    db: &mut Database,
    business_id: EntityId,
    input: &SupplierProfileInput,
) -> Result<SupplierProfile, StorageError> {
    validate_supplier_input(input)?;
    let code = clean_opt(&input.supplier_code).map(|s| s.to_ascii_uppercase());
    let currency = clean_opt(&input.currency_code).map(|s| s.to_ascii_uppercase());
    let name = input.name.trim().to_owned();
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO suppliers (
                id, business_id, supplier_code, name, legal_name, contact_name, phone, email,
                website, tax_identifier, billing_address, shipping_address, city, state, country,
                postal_code, payment_terms_days, currency_code, credit_limit_minor, lead_time_days,
                notes, is_active, version, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, 1, 1, ?22, ?22)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                code.as_deref(),
                name,
                clean_opt(&input.legal_name),
                clean_opt(&input.contact_name),
                clean_opt(&input.phone),
                clean_opt(&input.email),
                clean_opt(&input.website),
                clean_opt(&input.tax_identifier),
                clean_opt(&input.billing_address),
                clean_opt(&input.shipping_address),
                clean_opt(&input.city),
                clean_opt(&input.state),
                clean_opt(&input.country),
                clean_opt(&input.postal_code),
                input.payment_terms_days,
                currency.as_deref(),
                input.credit_limit_minor,
                input.lead_time_days,
                clean_opt(&input.notes),
                now
            ],
        )?;
        Ok(())
    })?;
    get_supplier_profile(db, business_id, id)
}

/// Fetches the complete commercial profile for a single supplier.
pub fn get_supplier_profile(
    db: &Database,
    business_id: EntityId,
    supplier_id: EntityId,
) -> Result<SupplierProfile, StorageError> {
    db.connection()
        .query_row(
            "SELECT
                s.id, s.supplier_code, s.name, s.legal_name, s.contact_name, s.phone, s.email,
                s.website, s.tax_identifier, s.address, s.billing_address, s.shipping_address,
                s.city, s.state, s.country, s.postal_code, s.payment_terms_days, s.currency_code,
                s.credit_limit_minor, s.lead_time_days, s.notes, s.is_active,
                COALESCE((
                    SELECT SUM(pi.total_minor - pi.paid_minor)
                    FROM purchase_invoices pi
                    WHERE pi.supplier_id = s.id AND pi.business_id = s.business_id
                      AND pi.status IN ('APPROVED', 'PARTIALLY_PAID')
                ), 0)
             FROM suppliers s
             WHERE s.id = ?1 AND s.business_id = ?2 AND s.deleted_at IS NULL",
            params![
                supplier_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| {
                Ok(SupplierProfile {
                    id: read_id(r.get(0)?)?,
                    supplier_code: r.get(1)?,
                    name: r.get(2)?,
                    legal_name: r.get(3)?,
                    contact_name: r.get(4)?,
                    phone: r.get(5)?,
                    email: r.get(6)?,
                    website: r.get(7)?,
                    tax_identifier: r.get(8)?,
                    address: r.get(9)?,
                    billing_address: r.get(10)?,
                    shipping_address: r.get(11)?,
                    city: r.get(12)?,
                    state: r.get(13)?,
                    country: r.get(14)?,
                    postal_code: r.get(15)?,
                    payment_terms_days: r.get(16)?,
                    currency_code: r.get(17)?,
                    credit_limit_minor: r.get(18)?,
                    lead_time_days: r.get(19)?,
                    notes: r.get(20)?,
                    is_active: r.get::<_, i64>(21)? == 1,
                    outstanding_minor: r.get(22)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| StorageError::Conflict("Supplier not found for this business.".to_owned()))
}

/// Updates all extended commercial profile fields for a non-archived supplier.
pub fn update_supplier_profile(
    db: &mut Database,
    business_id: EntityId,
    supplier_id: EntityId,
    input: &SupplierProfileInput,
) -> Result<SupplierProfile, StorageError> {
    validate_supplier_input(input)?;
    let code = clean_opt(&input.supplier_code).map(|s| s.to_ascii_uppercase());
    let currency = clean_opt(&input.currency_code).map(|s| s.to_ascii_uppercase());
    let name = input.name.trim().to_owned();
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let updated = tx.execute(
            "UPDATE suppliers SET
                supplier_code = ?3, name = ?4, legal_name = ?5, contact_name = ?6, phone = ?7,
                email = ?8, website = ?9, tax_identifier = ?10, billing_address = ?11,
                shipping_address = ?12, city = ?13, state = ?14, country = ?15, postal_code = ?16,
                payment_terms_days = ?17, currency_code = ?18, credit_limit_minor = ?19,
                lead_time_days = ?20, notes = ?21, version = version + 1, updated_at = ?22
             WHERE id = ?1 AND business_id = ?2 AND deleted_at IS NULL",
            params![
                supplier_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                code.as_deref(),
                name,
                clean_opt(&input.legal_name),
                clean_opt(&input.contact_name),
                clean_opt(&input.phone),
                clean_opt(&input.email),
                clean_opt(&input.website),
                clean_opt(&input.tax_identifier),
                clean_opt(&input.billing_address),
                clean_opt(&input.shipping_address),
                clean_opt(&input.city),
                clean_opt(&input.state),
                clean_opt(&input.country),
                clean_opt(&input.postal_code),
                input.payment_terms_days,
                currency.as_deref(),
                input.credit_limit_minor,
                input.lead_time_days,
                clean_opt(&input.notes),
                now
            ],
        )?;
        if updated == 0 {
            return Err(StorageError::Conflict(
                "Supplier not found or is archived.".to_owned(),
            ));
        }
        Ok(())
    })?;
    get_supplier_profile(db, business_id, supplier_id)
}

fn validate_supplier_product_input(input: &SupplierProductInput) -> Result<String, StorageError> {
    if input.moq_scaled <= 0 {
        return Err(StorageError::Conflict(
            "Minimum order quantity (MOQ) must be positive.".to_owned(),
        ));
    }
    if input.lead_time_days < 0 {
        return Err(StorageError::Conflict(
            "Lead time cannot be negative.".to_owned(),
        ));
    }
    let currency = Currency::from_code(input.currency_code.trim())?;
    Ok(currency.code().to_owned())
}

/// Creates a supplier-product catalogue mapping.
/// Enforces uniqueness of `(business_id, supplier_id, product_id)` and transactional
/// preferred-supplier exclusivity per product.
pub fn create_supplier_product(
    db: &mut Database,
    business_id: EntityId,
    input: &SupplierProductInput,
) -> Result<SupplierProductRecord, StorageError> {
    let currency_code = validate_supplier_product_input(input)?;
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        // Seed initial last_price_minor strictly from the latest completed GRN (0 if none exists).
        let latest_grn_price: i64 = tx
            .query_row(
                "SELECT l.unit_cost_minor
                 FROM inventory_valuation_layers l
                 INNER JOIN stock_movements m ON m.id = l.movement_id
                 INNER JOIN goods_receipts g ON g.id = m.source_document_id AND m.source_document_type = 'GRN'
                 WHERE l.business_id = ?1 AND g.supplier_id = ?2 AND l.product_id = ?3
                 ORDER BY l.received_at DESC
                 LIMIT 1",
                params![
                    business_id.as_bytes().as_slice(),
                    input.supplier_id.as_bytes().as_slice(),
                    input.product_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);

        if input.is_preferred {
            tx.execute(
                "UPDATE supplier_products SET is_preferred = 0, updated_at = ?3
                 WHERE business_id = ?1 AND product_id = ?2",
                params![
                    business_id.as_bytes().as_slice(),
                    input.product_id.as_bytes().as_slice(),
                    now
                ],
            )?;
        }

        tx.execute(
            "INSERT INTO supplier_products (
                id, business_id, supplier_id, product_id, supplier_sku, moq_scaled,
                lead_time_days, last_price_minor, currency_code, is_preferred, notes, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                input.supplier_id.as_bytes().as_slice(),
                input.product_id.as_bytes().as_slice(),
                clean_opt(&input.supplier_sku),
                input.moq_scaled,
                input.lead_time_days,
                latest_grn_price,
                currency_code,
                i64::from(input.is_preferred),
                clean_opt(&input.notes),
                now
            ],
        )?;
        Ok(())
    })?;

    list_supplier_products(db, business_id, Some(input.supplier_id), None)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| {
            StorageError::Conflict("Created supplier-product mapping not found.".to_owned())
        })
}

/// Updates editable fields on an existing supplier-product mapping.
/// Never overwrites `last_price_minor` (which is maintained exclusively by completed GRNs).
pub fn update_supplier_product(
    db: &mut Database,
    business_id: EntityId,
    mapping_id: EntityId,
    input: &SupplierProductInput,
) -> Result<SupplierProductRecord, StorageError> {
    let currency_code = validate_supplier_product_input(input)?;
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        if input.is_preferred {
            tx.execute(
                "UPDATE supplier_products SET is_preferred = 0, updated_at = ?3
                 WHERE business_id = ?1 AND product_id = ?2 AND id != ?4",
                params![
                    business_id.as_bytes().as_slice(),
                    input.product_id.as_bytes().as_slice(),
                    now,
                    mapping_id.as_bytes().as_slice()
                ],
            )?;
        }
        let updated = tx.execute(
            "UPDATE supplier_products SET
                supplier_sku = ?3, moq_scaled = ?4, lead_time_days = ?5,
                currency_code = ?6, is_preferred = ?7, notes = ?8, updated_at = ?9
             WHERE id = ?1 AND business_id = ?2",
            params![
                mapping_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                clean_opt(&input.supplier_sku),
                input.moq_scaled,
                input.lead_time_days,
                currency_code,
                i64::from(input.is_preferred),
                clean_opt(&input.notes),
                now
            ],
        )?;
        if updated == 0 {
            return Err(StorageError::Conflict(
                "Supplier-product mapping not found.".to_owned(),
            ));
        }
        Ok(())
    })?;

    list_supplier_products(db, business_id, None, None)?
        .into_iter()
        .find(|r| r.id == mapping_id)
        .ok_or_else(|| {
            StorageError::Conflict("Updated supplier-product mapping not found.".to_owned())
        })
}

/// Lists supplier-product catalogue mappings with optional supplier and search filters.
pub fn list_supplier_products(
    db: &Database,
    business_id: EntityId,
    supplier_id: Option<EntityId>,
    search: Option<&str>,
) -> Result<Vec<SupplierProductRecord>, StorageError> {
    let sid_b = supplier_id.map(|s| s.as_bytes().to_vec());
    let pat = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let mut stmt = db.connection().prepare(
        "SELECT
            sp.id, sp.supplier_id, s.name, sp.product_id, p.sku, p.name,
            sp.supplier_sku, sp.moq_scaled, sp.lead_time_days, sp.last_price_minor,
            sp.currency_code, sp.is_preferred, sp.notes, sp.updated_at
         FROM supplier_products sp
         INNER JOIN suppliers s ON s.id = sp.supplier_id
         INNER JOIN products p ON p.id = sp.product_id
         WHERE sp.business_id = ?1
           AND (?2 IS NULL OR sp.supplier_id = ?2)
           AND (?3 IS NULL
                OR lower(s.name) LIKE ?3
                OR lower(p.name) LIKE ?3
                OR lower(p.sku) LIKE ?3
                OR lower(COALESCE(sp.supplier_sku, '')) LIKE ?3)
         ORDER BY p.name ASC, sp.is_preferred DESC, s.name ASC",
    )?;
    let rows = stmt
        .query_map(
            params![
                business_id.as_bytes().as_slice(),
                sid_b.as_deref(),
                pat.as_deref()
            ],
            |r| {
                Ok(SupplierProductRecord {
                    id: read_id(r.get(0)?)?,
                    supplier_id: read_id(r.get(1)?)?,
                    supplier_name: r.get(2)?,
                    product_id: read_id(r.get(3)?)?,
                    sku: r.get(4)?,
                    product_name: r.get(5)?,
                    supplier_sku: r.get(6)?,
                    moq_scaled: r.get(7)?,
                    lead_time_days: r.get(8)?,
                    last_price_minor: r.get(9)?,
                    currency_code: r.get(10)?,
                    is_preferred: r.get::<_, i64>(11)? == 1,
                    notes: r.get(12)?,
                    updated_at_ms: r.get(13)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Deletes a supplier-product catalogue mapping without affecting historical GRN/PO/FIFO records.
pub fn delete_supplier_product(
    db: &mut Database,
    business_id: EntityId,
    mapping_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        tx.execute(
            "DELETE FROM supplier_products WHERE id = ?1 AND business_id = ?2",
            params![
                mapping_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
        )?;
        Ok(())
    })
}
