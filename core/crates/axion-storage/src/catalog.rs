//! Transactional product catalogue, category, brand, and unit persistence.
//!
//! All operations enforce business-level scoping, domain validation, and
//! transactional `audit_logs` entries inside `BEGIN IMMEDIATE` write transactions.

use crate::{Database, StorageError};
use axion_domain::catalog::{
    normalize_and_validate_sku, validate_barcode, validate_classification_name,
    validate_description, validate_image_ref, validate_price, validate_product_name,
    validate_reorder_level, validate_tax_rate_bps, validate_unit_code,
};
use axion_domain::{Currency, DomainError, EntityId, Money, Quantity, UtcTimestamp};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// Default units seeded for a newly initialized business.
pub const DEFAULT_UNITS: &[(&str, &str, bool)] = &[
    ("PCS", "Piece", false),
    ("KG", "Kilogram", true),
    ("G", "Gram", true),
    ("L", "Litre", true),
    ("ML", "Millilitre", true),
    ("M", "Metre", true),
    ("BOX", "Box", false),
    ("PACK", "Pack", false),
];

/// Product filter status for catalogue queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductStatusFilter {
    /// Only active (non-archived) products.
    Active,
    /// Only archived products (`deleted_at IS NOT NULL OR is_active = 0`).
    Archived,
    /// Both active and archived products.
    All,
}

/// Supported sort columns for product catalogue listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductSortField {
    /// Sort by product name.
    Name,
    /// Sort by SKU.
    Sku,
    /// Sort by selling price.
    SalePrice,
    /// Sort by last updated timestamp.
    UpdatedAt,
}

/// Sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    /// Ascending order.
    Asc,
    /// Descending order.
    Desc,
}

/// Stored business context returned by `ensure_default_business`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessContext {
    /// Active business UUIDv7.
    pub id: EntityId,
    /// Display name.
    pub name: String,
    /// ISO 4217 currency code.
    pub currency_code: String,
}

/// Category record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryRecord {
    /// Category UUIDv7.
    pub id: EntityId,
    /// Owning business UUIDv7.
    pub business_id: EntityId,
    /// Optional parent category UUIDv7.
    pub parent_id: Option<EntityId>,
    /// Display name.
    pub name: String,
    /// Whether the category is active.
    pub is_active: bool,
    /// Optimistic concurrency version.
    pub version: i64,
    /// Archived timestamp (UTC epoch ms), if archived.
    pub deleted_at: Option<i64>,
}

/// Brand record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrandRecord {
    /// Brand UUIDv7.
    pub id: EntityId,
    /// Owning business UUIDv7.
    pub business_id: EntityId,
    /// Display name.
    pub name: String,
    /// Whether the brand is active.
    pub is_active: bool,
    /// Optimistic concurrency version.
    pub version: i64,
    /// Archived timestamp (UTC epoch ms), if archived.
    pub deleted_at: Option<i64>,
}

/// Unit of measurement record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitRecord {
    /// Unit UUIDv7.
    pub id: EntityId,
    /// Owning business UUIDv7.
    pub business_id: EntityId,
    /// Short normalized code (e.g., `PCS`, `KG`).
    pub code: String,
    /// Full human-readable name.
    pub name: String,
    /// Whether fractional quantities are allowed.
    pub allow_fractional: bool,
}

/// Full product record joined with classification labels for UI display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductRecord {
    /// Product UUIDv7.
    pub id: EntityId,
    /// Owning business UUIDv7.
    pub business_id: EntityId,
    /// Optional category ID.
    pub category_id: Option<EntityId>,
    /// Optional category name.
    pub category_name: Option<String>,
    /// Optional brand ID.
    pub brand_id: Option<EntityId>,
    /// Optional brand name.
    pub brand_name: Option<String>,
    /// Unit ID.
    pub unit_id: EntityId,
    /// Unit code (e.g., `PCS`, `KG`).
    pub unit_code: String,
    /// Normalized unique SKU.
    pub sku: String,
    /// Optional barcode preserving leading zeros.
    pub barcode: Option<String>,
    /// Product name.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Optional safe internal image filename.
    pub image_ref: Option<String>,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Purchase cost in minor currency units.
    pub cost_price_minor: i64,
    /// Selling price in minor currency units.
    pub sale_price_minor: i64,
    /// Tax rate in basis points (`100 bps = 1.00%`).
    pub tax_rate_bps: i64,
    /// Reorder threshold (`qty * 10,000`).
    pub reorder_level_scaled: i64,
    /// Active flag.
    pub is_active: bool,
    /// Optimistic version.
    pub version: i64,
    /// Creation timestamp (UTC epoch ms).
    pub created_at: i64,
    /// Last updated timestamp (UTC epoch ms).
    pub updated_at: i64,
    /// Archived timestamp (UTC epoch ms), if archived.
    pub deleted_at: Option<i64>,
}

/// Input payload for creating a product.
#[derive(Debug, Clone)]
pub struct CreateProductInput<'a> {
    /// Active business ID.
    pub business_id: EntityId,
    /// Optional category ID.
    pub category_id: Option<EntityId>,
    /// Optional brand ID.
    pub brand_id: Option<EntityId>,
    /// Required unit ID.
    pub unit_id: EntityId,
    /// Manually entered SKU (will be trimmed + uppercased).
    pub sku: &'a str,
    /// Optional barcode string (leading zeros preserved).
    pub barcode: Option<&'a str>,
    /// Required product name.
    pub name: &'a str,
    /// Optional description.
    pub description: Option<&'a str>,
    /// Optional safe internal image filename.
    pub image_ref: Option<&'a str>,
    /// Currency code matching business default currency.
    pub currency_code: &'a str,
    /// Purchase cost in minor units.
    pub cost_price_minor: i64,
    /// Selling price in minor units.
    pub sale_price_minor: i64,
    /// Tax rate in basis points.
    pub tax_rate_bps: i64,
    /// Reorder threshold scaled by 10,000.
    pub reorder_level_scaled: i64,
}

/// Input payload for updating an existing product.
#[derive(Debug, Clone)]
pub struct UpdateProductInput<'a> {
    /// Active business ID.
    pub business_id: EntityId,
    /// Target product ID.
    pub product_id: EntityId,
    /// Optional category ID.
    pub category_id: Option<EntityId>,
    /// Optional brand ID.
    pub brand_id: Option<EntityId>,
    /// Required unit ID.
    pub unit_id: EntityId,
    /// SKU (trimmed + uppercased).
    pub sku: &'a str,
    /// Optional barcode (leading zeros preserved).
    pub barcode: Option<&'a str>,
    /// Product name.
    pub name: &'a str,
    /// Optional description.
    pub description: Option<&'a str>,
    /// Optional safe internal image filename.
    pub image_ref: Option<&'a str>,
    /// Currency code matching business currency.
    pub currency_code: &'a str,
    /// Purchase cost in minor units.
    pub cost_price_minor: i64,
    /// Selling price in minor units.
    pub sale_price_minor: i64,
    /// Tax rate in basis points.
    pub tax_rate_bps: i64,
    /// Reorder threshold scaled by 10,000.
    pub reorder_level_scaled: i64,
}

/// Query parameters for paginated, filtered product listing.
#[derive(Debug, Clone)]
pub struct ProductQuery<'a> {
    /// Active business ID.
    pub business_id: EntityId,
    /// Optional case-insensitive substring search against name, SKU, or barcode.
    pub search: Option<&'a str>,
    /// Optional category filter.
    pub category_id: Option<EntityId>,
    /// Optional brand filter.
    pub brand_id: Option<EntityId>,
    /// Active / archived / all filter.
    pub status: ProductStatusFilter,
    /// Sort column.
    pub sort_by: ProductSortField,
    /// Sort direction.
    pub sort_dir: SortDirection,
    /// 1-based page number.
    pub page: u32,
    /// Page size (`1..=200`).
    pub page_size: u32,
}

/// Paginated product result set.
#[derive(Debug, Clone)]
pub struct ProductPage {
    /// Items on the requested page.
    pub items: Vec<ProductRecord>,
    /// Total matching rows across all pages.
    pub total_count: i64,
    /// 1-based page number returned.
    pub page: u32,
    /// Page size applied.
    pub page_size: u32,
}

fn write_audit(
    tx: &Transaction<'_>,
    business_id: EntityId,
    action: &str,
    entity_type: &str,
    entity_id: EntityId,
    summary_json: &str,
    now_ms: i64,
) -> Result<(), StorageError> {
    let audit_id = EntityId::new_v7();
    tx.execute(
        "INSERT INTO audit_logs (id, business_id, action, entity_type, entity_id, summary_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            audit_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice(),
            action,
            entity_type,
            entity_id.as_bytes().as_slice(),
            summary_json,
            now_ms,
        ],
    )?;
    Ok(())
}

fn get_business_currency(
    conn: &Connection,
    business_id: EntityId,
) -> Result<Currency, StorageError> {
    let code: String = conn
        .query_row(
            "SELECT default_currency FROM businesses WHERE id = ?1",
            [business_id.as_bytes().as_slice()],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| StorageError::NotFound("Active business was not found.".to_owned()))?;
    Ok(Currency::from_code(&code)?)
}

fn verify_unit_exists(
    conn: &Connection,
    business_id: EntityId,
    unit_id: EntityId,
) -> Result<(), StorageError> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM units WHERE id = ?1 AND business_id = ?2",
            params![
                unit_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Err(StorageError::NotFound(
            "Selected unit of measurement does not belong to the active business.".to_owned(),
        ));
    }
    Ok(())
}

fn verify_category_exists(
    conn: &Connection,
    business_id: EntityId,
    category_id: Option<EntityId>,
) -> Result<(), StorageError> {
    let Some(cid) = category_id else {
        return Ok(());
    };
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM categories WHERE id = ?1 AND business_id = ?2 AND deleted_at IS NULL",
            params![cid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Err(StorageError::NotFound(
            "Selected category does not exist or is archived.".to_owned(),
        ));
    }
    Ok(())
}

fn verify_brand_exists(
    conn: &Connection,
    business_id: EntityId,
    brand_id: Option<EntityId>,
) -> Result<(), StorageError> {
    let Some(bid) = brand_id else {
        return Ok(());
    };
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM brands WHERE id = ?1 AND business_id = ?2 AND deleted_at IS NULL",
            params![bid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Err(StorageError::NotFound(
            "Selected brand does not exist or is archived.".to_owned(),
        ));
    }
    Ok(())
}

fn map_constraint_error(err: rusqlite::Error, context: &str) -> StorageError {
    if let rusqlite::Error::SqliteFailure(inner, Some(ref msg)) = err
        && inner.code == rusqlite::ErrorCode::ConstraintViolation
    {
        if msg.contains("products.business_id, products.sku") {
            return StorageError::Conflict("A product with this SKU already exists.".to_owned());
        }
        if msg.contains("products.business_id, products.barcode")
            || msg.contains("idx_products_barcode_unique")
        {
            return StorageError::Conflict(
                "Another active product already uses this barcode.".to_owned(),
            );
        }
        if msg.contains("categories.business_id, categories.name") {
            return StorageError::Conflict("A category with this name already exists.".to_owned());
        }
        if msg.contains("brands.business_id, brands.name") {
            return StorageError::Conflict("A brand with this name already exists.".to_owned());
        }
        if msg.contains("units.business_id, units.code") {
            return StorageError::Conflict("A unit with this code already exists.".to_owned());
        }
        return StorageError::Conflict(format!("{context}: constraint conflict."));
    }
    StorageError::Sqlite(err)
}

fn read_entity_id(bytes: Vec<u8>) -> Result<EntityId, rusqlite::Error> {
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

fn read_opt_entity_id(bytes: Option<Vec<u8>>) -> Result<Option<EntityId>, rusqlite::Error> {
    match bytes {
        Some(b) => Ok(Some(read_entity_id(b)?)),
        None => Ok(None),
    }
}

/// Ensures at least one local business record and default units exist.
pub fn ensure_default_business(
    db: &mut Database,
    default_name: &str,
    default_currency: &str,
    timezone: &str,
) -> Result<BusinessContext, StorageError> {
    let currency = Currency::from_code(default_currency)?;
    db.with_write_tx(|tx| {
        let existing: Option<(Vec<u8>, String, String)> = tx
            .query_row(
                "SELECT id, name, default_currency FROM businesses ORDER BY created_at ASC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        let business = if let Some((id_bytes, name, curr)) = existing {
            BusinessContext {
                id: read_entity_id(id_bytes)?,
                name,
                currency_code: curr,
            }
        } else {
            let id = EntityId::new_v7();
            let now = UtcTimestamp::now().epoch_millis();
            tx.execute(
                "INSERT INTO businesses (id, name, default_currency, timezone, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![
                    id.as_bytes().as_slice(),
                    default_name.trim(),
                    currency.code(),
                    timezone,
                    now
                ],
            )?;
            tx.execute(
                "INSERT INTO business_settings (business_id, default_tax_rate_bps, rounding_mode, invoice_prefix, version, updated_at)
                 VALUES (?1, 0, 'HALF_EVEN', 'INV', 1, ?2)",
                params![id.as_bytes().as_slice(), now],
            )?;
            BusinessContext {
                id,
                name: default_name.trim().to_owned(),
                currency_code: currency.code().to_owned(),
            }
        };

        let now = UtcTimestamp::now().epoch_millis();
        for (code, name, allow_frac) in DEFAULT_UNITS {
            tx.execute(
                "INSERT OR IGNORE INTO units (id, business_id, code, name, allow_fractional, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    EntityId::new_v7().as_bytes().as_slice(),
                    business.id.as_bytes().as_slice(),
                    code,
                    name,
                    i64::from(*allow_frac),
                    now
                ],
            )?;
        }
        Ok(business)
    })
}

/// Creates a new product category.
pub fn create_category(
    db: &mut Database,
    business_id: EntityId,
    name: &str,
    parent_id: Option<EntityId>,
) -> Result<CategoryRecord, StorageError> {
    let valid_name = validate_classification_name("category.name", name)?;
    db.with_write_tx(|tx| {
        verify_category_exists(tx, business_id, parent_id)?;
        let dup: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM categories
                 WHERE business_id = ?1 AND lower(name) = lower(?2) AND deleted_at IS NULL
                 LIMIT 1",
                params![business_id.as_bytes().as_slice(), valid_name],
                |r| r.get(0),
            )
            .optional()?;
        if dup.is_some() {
            return Err(StorageError::Conflict(format!(
                "A category named '{valid_name}' already exists."
            )));
        }
        let id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO categories (id, business_id, parent_id, name, is_active, version, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, 1, ?5, ?5)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                parent_id.map(|p| *p.as_bytes()),
                valid_name,
                now
            ],
        )
        .map_err(|e| map_constraint_error(e, "create category"))?;
        write_audit(tx, business_id, "CATEGORY_CREATED", "CATEGORY", id, "{}", now)?;
        Ok(CategoryRecord {
            id,
            business_id,
            parent_id,
            name: valid_name,
            is_active: true,
            version: 1,
            deleted_at: None,
        })
    })
}

/// Updates an existing category name.
pub fn update_category(
    db: &mut Database,
    business_id: EntityId,
    category_id: EntityId,
    name: &str,
) -> Result<(), StorageError> {
    let valid_name = validate_classification_name("category.name", name)?;
    db.with_write_tx(|tx| {
        let dup: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM categories
                 WHERE business_id = ?1 AND lower(name) = lower(?2) AND deleted_at IS NULL AND id != ?3
                 LIMIT 1",
                params![
                    business_id.as_bytes().as_slice(),
                    valid_name,
                    category_id.as_bytes().as_slice(),
                ],
                |r| r.get(0),
            )
            .optional()?;
        if dup.is_some() {
            return Err(StorageError::Conflict(format!(
                "Another active category named '{valid_name}' already exists."
            )));
        }
        let now = UtcTimestamp::now().epoch_millis();
        let changed = tx.execute(
            "UPDATE categories SET name = ?1, version = version + 1, updated_at = ?2
             WHERE id = ?3 AND business_id = ?4 AND deleted_at IS NULL",
            params![
                valid_name,
                now,
                category_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(
                "Category not found or archived.".to_owned(),
            ));
        }
        write_audit(
            tx,
            business_id,
            "CATEGORY_UPDATED",
            "CATEGORY",
            category_id,
            "{}",
            now,
        )?;
        Ok(())
    })
}

/// Safely archives a category only if no active products reference it.
pub fn archive_category(
    db: &mut Database,
    business_id: EntityId,
    category_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        let refs: i64 = tx.query_row(
            "SELECT COUNT(*) FROM products WHERE business_id = ?1 AND category_id = ?2 AND deleted_at IS NULL",
            params![business_id.as_bytes().as_slice(), category_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if refs > 0 {
            return Err(StorageError::Conflict(format!(
                "Cannot archive category: {refs} active product(s) still reference it."
            )));
        }
        let now = UtcTimestamp::now().epoch_millis();
        let changed = tx.execute(
            "UPDATE categories SET is_active = 0, deleted_at = ?1, version = version + 1, updated_at = ?1
             WHERE id = ?2 AND business_id = ?3 AND deleted_at IS NULL",
            params![now, category_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Category not found or already archived.".to_owned()));
        }
        write_audit(tx, business_id, "CATEGORY_ARCHIVED", "CATEGORY", category_id, "{}", now)?;
        Ok(())
    })
}

/// Restores a previously archived category if no active category has the same name.
pub fn restore_category(
    db: &mut Database,
    business_id: EntityId,
    category_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        let name: Option<String> = tx
            .query_row(
                "SELECT name FROM categories WHERE id = ?1 AND business_id = ?2 AND deleted_at IS NOT NULL",
                params![category_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        let Some(cat_name) = name else {
            return Err(StorageError::NotFound(
                "Archived category not found or already active.".to_owned(),
            ));
        };
        let conflict: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM categories
                 WHERE business_id = ?1 AND lower(name) = lower(?2) AND deleted_at IS NULL AND id != ?3
                 LIMIT 1",
                params![
                    business_id.as_bytes().as_slice(),
                    cat_name,
                    category_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        if conflict.is_some() {
            return Err(StorageError::Conflict(format!(
                "Cannot restore category '{cat_name}': another active category already uses this name."
            )));
        }
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "UPDATE categories SET is_active = 1, deleted_at = NULL, version = version + 1, updated_at = ?1
             WHERE id = ?2 AND business_id = ?3",
            params![now, category_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )?;
        write_audit(tx, business_id, "CATEGORY_RESTORED", "CATEGORY", category_id, "{}", now)?;
        Ok(())
    })
}

/// Lists categories for the business.
pub fn list_categories(
    db: &Database,
    business_id: EntityId,
    include_archived: bool,
) -> Result<Vec<CategoryRecord>, StorageError> {
    let sql = if include_archived {
        "SELECT id, business_id, parent_id, name, is_active, version, deleted_at
         FROM categories WHERE business_id = ?1 ORDER BY name ASC"
    } else {
        "SELECT id, business_id, parent_id, name, is_active, version, deleted_at
         FROM categories WHERE business_id = ?1 AND deleted_at IS NULL ORDER BY name ASC"
    };
    let mut stmt = db.connection().prepare(sql)?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |row| {
        Ok(CategoryRecord {
            id: read_entity_id(row.get(0)?)?,
            business_id: read_entity_id(row.get(1)?)?,
            parent_id: read_opt_entity_id(row.get(2)?)?,
            name: row.get(3)?,
            is_active: row.get::<_, i64>(4)? == 1,
            version: row.get(5)?,
            deleted_at: row.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Creates a new brand.
pub fn create_brand(
    db: &mut Database,
    business_id: EntityId,
    name: &str,
) -> Result<BrandRecord, StorageError> {
    let valid_name = validate_classification_name("brand.name", name)?;
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO brands (id, business_id, name, is_active, version, created_at, updated_at)
             VALUES (?1, ?2, ?3, 1, 1, ?4, ?4)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                valid_name,
                now
            ],
        )
        .map_err(|e| map_constraint_error(e, "create brand"))?;
        write_audit(tx, business_id, "BRAND_CREATED", "BRAND", id, "{}", now)?;
        Ok(BrandRecord {
            id,
            business_id,
            name: valid_name,
            is_active: true,
            version: 1,
            deleted_at: None,
        })
    })
}

/// Updates an existing brand name.
pub fn update_brand(
    db: &mut Database,
    business_id: EntityId,
    brand_id: EntityId,
    name: &str,
) -> Result<(), StorageError> {
    let valid_name = validate_classification_name("brand.name", name)?;
    db.with_write_tx(|tx| {
        let now = UtcTimestamp::now().epoch_millis();
        let changed = tx
            .execute(
                "UPDATE brands SET name = ?1, version = version + 1, updated_at = ?2
                 WHERE id = ?3 AND business_id = ?4 AND deleted_at IS NULL",
                params![
                    valid_name,
                    now,
                    brand_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                ],
            )
            .map_err(|e| map_constraint_error(e, "update brand"))?;
        if changed == 0 {
            return Err(StorageError::NotFound(
                "Brand not found or archived.".to_owned(),
            ));
        }
        write_audit(
            tx,
            business_id,
            "BRAND_UPDATED",
            "BRAND",
            brand_id,
            "{}",
            now,
        )?;
        Ok(())
    })
}

/// Safely archives a brand only if no active products reference it.
pub fn archive_brand(
    db: &mut Database,
    business_id: EntityId,
    brand_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        let refs: i64 = tx.query_row(
            "SELECT COUNT(*) FROM products WHERE business_id = ?1 AND brand_id = ?2 AND deleted_at IS NULL",
            params![business_id.as_bytes().as_slice(), brand_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if refs > 0 {
            return Err(StorageError::Conflict(format!(
                "Cannot archive brand: {refs} active product(s) still reference it."
            )));
        }
        let now = UtcTimestamp::now().epoch_millis();
        let changed = tx.execute(
            "UPDATE brands SET is_active = 0, deleted_at = ?1, version = version + 1, updated_at = ?1
             WHERE id = ?2 AND business_id = ?3 AND deleted_at IS NULL",
            params![now, brand_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Brand not found or already archived.".to_owned()));
        }
        write_audit(tx, business_id, "BRAND_ARCHIVED", "BRAND", brand_id, "{}", now)?;
        Ok(())
    })
}

/// Lists brands for the business.
pub fn list_brands(
    db: &Database,
    business_id: EntityId,
    include_archived: bool,
) -> Result<Vec<BrandRecord>, StorageError> {
    let sql = if include_archived {
        "SELECT id, business_id, name, is_active, version, deleted_at
         FROM brands WHERE business_id = ?1 ORDER BY name ASC"
    } else {
        "SELECT id, business_id, name, is_active, version, deleted_at
         FROM brands WHERE business_id = ?1 AND deleted_at IS NULL ORDER BY name ASC"
    };
    let mut stmt = db.connection().prepare(sql)?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |row| {
        Ok(BrandRecord {
            id: read_entity_id(row.get(0)?)?,
            business_id: read_entity_id(row.get(1)?)?,
            name: row.get(2)?,
            is_active: row.get::<_, i64>(3)? == 1,
            version: row.get(4)?,
            deleted_at: row.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Creates a custom unit of measurement.
pub fn create_unit(
    db: &mut Database,
    business_id: EntityId,
    code: &str,
    name: &str,
    allow_fractional: bool,
) -> Result<UnitRecord, StorageError> {
    let valid_code = validate_unit_code(code)?;
    let valid_name = validate_classification_name("unit.name", name)?;
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO units (id, business_id, code, name, allow_fractional, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                valid_code,
                valid_name,
                i64::from(allow_fractional),
                now
            ],
        )
        .map_err(|e| map_constraint_error(e, "create unit"))?;
        Ok(UnitRecord {
            id,
            business_id,
            code: valid_code,
            name: valid_name,
            allow_fractional,
        })
    })
}

/// Lists all units configured for the business.
pub fn list_units(db: &Database, business_id: EntityId) -> Result<Vec<UnitRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, business_id, code, name, allow_fractional
         FROM units WHERE business_id = ?1 ORDER BY code ASC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |row| {
        Ok(UnitRecord {
            id: read_entity_id(row.get(0)?)?,
            business_id: read_entity_id(row.get(1)?)?,
            code: row.get(2)?,
            name: row.get(3)?,
            allow_fractional: row.get::<_, i64>(4)? == 1,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Creates a new validated product and logs `PRODUCT_CREATED` atomically.
pub fn create_product(
    db: &mut Database,
    input: &CreateProductInput<'_>,
) -> Result<ProductRecord, StorageError> {
    let name = validate_product_name(input.name)?;
    let sku = normalize_and_validate_sku(input.sku)?;
    let barcode = validate_barcode(input.barcode)?;
    let description = validate_description(input.description)?;
    let image_ref = validate_image_ref(input.image_ref)?;
    let input_currency = Currency::from_code(input.currency_code)?;
    let tax_rate_bps = validate_tax_rate_bps(input.tax_rate_bps)?;
    let reorder = validate_reorder_level(Quantity::from_scaled(input.reorder_level_scaled))?;

    let id = db.with_write_tx(|tx| {
        let business_currency = get_business_currency(tx, input.business_id)?;
        let cost = validate_price(
            "cost_price_minor",
            Money::from_minor(input.cost_price_minor, input_currency),
            business_currency,
        )?;
        let sale = validate_price(
            "sale_price_minor",
            Money::from_minor(input.sale_price_minor, input_currency),
            business_currency,
        )?;
        verify_unit_exists(tx, input.business_id, input.unit_id)?;
        verify_category_exists(tx, input.business_id, input.category_id)?;
        verify_brand_exists(tx, input.business_id, input.brand_id)?;

        let id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO products (
                id, business_id, category_id, brand_id, unit_id,
                sku, barcode, name, description, image_ref,
                currency_code, cost_price_minor, sale_price_minor,
                tax_rate_bps, reorder_level_scaled,
                is_active, version, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 1, 1, ?16, ?16)",
            params![
                id.as_bytes().as_slice(),
                input.business_id.as_bytes().as_slice(),
                input.category_id.map(|c| *c.as_bytes()),
                input.brand_id.map(|b| *b.as_bytes()),
                input.unit_id.as_bytes().as_slice(),
                sku,
                barcode,
                name,
                description,
                image_ref,
                business_currency.code(),
                cost.amount_minor(),
                sale.amount_minor(),
                tax_rate_bps,
                reorder.scaled(),
                now,
            ],
        )
        .map_err(|e| map_constraint_error(e, "create product"))?;

        let summary = format!(r#"{{"sku":"{sku}","sale_price_minor":{}}}"#, sale.amount_minor());
        write_audit(tx, input.business_id, "PRODUCT_CREATED", "PRODUCT", id, &summary, now)?;
        Ok(id)
    })?;

    get_product(db, input.business_id, id)?
        .ok_or_else(|| StorageError::NotFound("Created product could not be read back.".to_owned()))
}

/// Fetches a single product by ID scoped to `business_id`.
pub fn get_product(
    db: &Database,
    business_id: EntityId,
    product_id: EntityId,
) -> Result<Option<ProductRecord>, StorageError> {
    let sql = "SELECT
            p.id, p.business_id, p.category_id, c.name, p.brand_id, b.name,
            p.unit_id, u.code, p.sku, p.barcode, p.name, p.description, p.image_ref,
            p.currency_code, p.cost_price_minor, p.sale_price_minor, p.tax_rate_bps,
            p.reorder_level_scaled, p.is_active, p.version, p.created_at, p.updated_at, p.deleted_at
        FROM products p
        INNER JOIN units u ON u.id = p.unit_id
        LEFT JOIN categories c ON c.id = p.category_id
        LEFT JOIN brands b ON b.id = p.brand_id
        WHERE p.id = ?1 AND p.business_id = ?2";

    db.connection()
        .query_row(
            sql,
            params![
                product_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            map_product_row,
        )
        .optional()
        .map_err(StorageError::Sqlite)
}

fn map_product_row(row: &rusqlite::Row<'_>) -> Result<ProductRecord, rusqlite::Error> {
    Ok(ProductRecord {
        id: read_entity_id(row.get(0)?)?,
        business_id: read_entity_id(row.get(1)?)?,
        category_id: read_opt_entity_id(row.get(2)?)?,
        category_name: row.get(3)?,
        brand_id: read_opt_entity_id(row.get(4)?)?,
        brand_name: row.get(5)?,
        unit_id: read_entity_id(row.get(6)?)?,
        unit_code: row.get(7)?,
        sku: row.get(8)?,
        barcode: row.get(9)?,
        name: row.get(10)?,
        description: row.get(11)?,
        image_ref: row.get(12)?,
        currency_code: row.get(13)?,
        cost_price_minor: row.get(14)?,
        sale_price_minor: row.get(15)?,
        tax_rate_bps: row.get(16)?,
        reorder_level_scaled: row.get(17)?,
        is_active: row.get::<_, i64>(18)? == 1,
        version: row.get(19)?,
        created_at: row.get(20)?,
        updated_at: row.get(21)?,
        deleted_at: row.get(22)?,
    })
}

/// Updates an existing product and records granular audit events for changed fields.
pub fn update_product(
    db: &mut Database,
    input: &UpdateProductInput<'_>,
) -> Result<ProductRecord, StorageError> {
    let name = validate_product_name(input.name)?;
    let sku = normalize_and_validate_sku(input.sku)?;
    let barcode = validate_barcode(input.barcode)?;
    let description = validate_description(input.description)?;
    let image_ref = validate_image_ref(input.image_ref)?;
    let input_currency = Currency::from_code(input.currency_code)?;
    let tax_rate_bps = validate_tax_rate_bps(input.tax_rate_bps)?;
    let reorder = validate_reorder_level(Quantity::from_scaled(input.reorder_level_scaled))?;

    db.with_write_tx(|tx| {
        let business_currency = get_business_currency(tx, input.business_id)?;
        let cost = validate_price(
            "cost_price_minor",
            Money::from_minor(input.cost_price_minor, input_currency),
            business_currency,
        )?;
        let sale = validate_price(
            "sale_price_minor",
            Money::from_minor(input.sale_price_minor, input_currency),
            business_currency,
        )?;
        verify_unit_exists(tx, input.business_id, input.unit_id)?;
        verify_category_exists(tx, input.business_id, input.category_id)?;
        verify_brand_exists(tx, input.business_id, input.brand_id)?;

        type PrevAuditRow = (Option<Vec<u8>>, Option<String>, i64, i64);
        let prev: Option<PrevAuditRow> = tx
            .query_row(
                "SELECT category_id, barcode, cost_price_minor, sale_price_minor
                 FROM products WHERE id = ?1 AND business_id = ?2 AND deleted_at IS NULL",
                params![
                    input.product_id.as_bytes().as_slice(),
                    input.business_id.as_bytes().as_slice()
                ],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((prev_cat, prev_barcode, prev_cost, prev_sale)) = prev else {
            return Err(StorageError::NotFound(
                "Product not found or archived.".to_owned(),
            ));
        };

        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "UPDATE products SET
                category_id = ?1, brand_id = ?2, unit_id = ?3,
                sku = ?4, barcode = ?5, name = ?6, description = ?7, image_ref = ?8,
                cost_price_minor = ?9, sale_price_minor = ?10, tax_rate_bps = ?11,
                reorder_level_scaled = ?12, version = version + 1, updated_at = ?13
             WHERE id = ?14 AND business_id = ?15 AND deleted_at IS NULL",
            params![
                input.category_id.map(|c| *c.as_bytes()),
                input.brand_id.map(|b| *b.as_bytes()),
                input.unit_id.as_bytes().as_slice(),
                sku,
                barcode,
                name,
                description,
                image_ref,
                cost.amount_minor(),
                sale.amount_minor(),
                tax_rate_bps,
                reorder.scaled(),
                now,
                input.product_id.as_bytes().as_slice(),
                input.business_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| map_constraint_error(e, "update product"))?;

        write_audit(
            tx,
            input.business_id,
            "PRODUCT_UPDATED",
            "PRODUCT",
            input.product_id,
            "{}",
            now,
        )?;
        if prev_cost != cost.amount_minor() || prev_sale != sale.amount_minor() {
            let summary = format!(
                r#"{{"old_cost":{prev_cost},"new_cost":{},"old_sale":{prev_sale},"new_sale":{}}}"#,
                cost.amount_minor(),
                sale.amount_minor()
            );
            write_audit(
                tx,
                input.business_id,
                "PRICE_CHANGED",
                "PRODUCT",
                input.product_id,
                &summary,
                now,
            )?;
        }
        if prev_barcode != barcode {
            write_audit(
                tx,
                input.business_id,
                "BARCODE_CHANGED",
                "PRODUCT",
                input.product_id,
                "{}",
                now,
            )?;
        }
        let prev_cat_id = read_opt_entity_id(prev_cat)?;
        if prev_cat_id != input.category_id {
            write_audit(
                tx,
                input.business_id,
                "CATEGORY_CHANGED",
                "PRODUCT",
                input.product_id,
                "{}",
                now,
            )?;
        }
        Ok(())
    })?;

    get_product(db, input.business_id, input.product_id)?
        .ok_or_else(|| StorageError::NotFound("Updated product could not be read back.".to_owned()))
}

/// Archives a product (never destructively deletes historical products).
pub fn archive_product(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        let now = UtcTimestamp::now().epoch_millis();
        let changed = tx.execute(
            "UPDATE products SET is_active = 0, deleted_at = ?1, version = version + 1, updated_at = ?1
             WHERE id = ?2 AND business_id = ?3 AND deleted_at IS NULL",
            params![now, product_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Product not found or already archived.".to_owned()));
        }
        write_audit(tx, business_id, "PRODUCT_ARCHIVED", "PRODUCT", product_id, "{}", now)?;
        Ok(())
    })
}

/// Restores a previously archived product, preserving all original fields and
/// rejecting duplicate active SKU or barcode conflicts.
pub fn restore_product(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
) -> Result<ProductRecord, StorageError> {
    db.with_write_tx(|tx| {
        let row: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT sku, barcode FROM products
                 WHERE id = ?1 AND business_id = ?2 AND (deleted_at IS NOT NULL OR is_active = 0)",
                params![product_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((sku, barcode)) = row else {
            return Err(StorageError::NotFound(
                "Archived product not found or already active.".to_owned(),
            ));
        };

        let sku_conflict: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM products
                 WHERE business_id = ?1 AND sku = ?2 AND deleted_at IS NULL AND is_active = 1 AND id != ?3
                 LIMIT 1",
                params![business_id.as_bytes().as_slice(), sku, product_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        if sku_conflict.is_some() {
            return Err(StorageError::Conflict(format!(
                "Cannot restore product: another active product already uses SKU '{sku}'."
            )));
        }

        if let Some(ref bc) = barcode {
            let bc_conflict: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM products
                     WHERE business_id = ?1 AND barcode = ?2 AND deleted_at IS NULL AND is_active = 1 AND id != ?3
                     LIMIT 1",
                    params![business_id.as_bytes().as_slice(), bc, product_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?;
            if bc_conflict.is_some() {
                return Err(StorageError::Conflict(format!(
                    "Cannot restore product: another active product already uses barcode '{bc}'."
                )));
            }
        }

        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "UPDATE products SET is_active = 1, deleted_at = NULL, version = version + 1, updated_at = ?1
             WHERE id = ?2 AND business_id = ?3",
            params![now, product_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )
        .map_err(|e| map_constraint_error(e, "restore product"))?;

        let summary = format!(r#"{{"sku":"{sku}"}}"#);
        write_audit(tx, business_id, "PRODUCT_RESTORED", "PRODUCT", product_id, &summary, now)?;
        Ok(())
    })?;

    get_product(db, business_id, product_id)?.ok_or_else(|| {
        StorageError::NotFound("Restored product could not be read back.".to_owned())
    })
}

/// Safely deletes an unused product inside a transaction.
///
/// Blocks deletion if ANY stock, sales, purchase, warehouse, valuation, or supplier
/// record references the product. Never cascade-deletes historical records.
pub fn delete_product(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
) -> Result<(), StorageError> {
    const REFERENCE_CHECKS: &[(&str, &str)] = &[
        ("stock_movements", "stock movement history"),
        ("stock_balances", "stock balance records"),
        ("warehouse_stock", "warehouse stock records"),
        ("warehouse_transfers", "warehouse transfer history"),
        ("stock_verification_items", "stock verification counts"),
        ("sale_items", "sales history"),
        ("sales_order_items", "sales orders"),
        ("sales_fulfilment_items", "sales fulfilments"),
        ("sales_invoice_items", "sales invoices"),
        ("return_items", "sales returns"),
        ("sales_return_line_links", "sales return traceability links"),
        ("purchase_items", "purchase history"),
        ("purchase_requisition_items", "purchase requisitions"),
        ("purchase_order_items", "purchase orders"),
        ("goods_receipt_items", "goods receipts (GRN)"),
        ("purchase_return_items", "purchase returns"),
        (
            "inventory_valuation_layers",
            "inventory valuation (FIFO) layers",
        ),
        (
            "inventory_valuation_layer_consumptions",
            "FIFO consumption history",
        ),
        ("inventory_valuation_layer_returns", "FIFO return history"),
        (
            "inventory_valuation_layer_transfers",
            "FIFO transfer history",
        ),
        ("supplier_products", "supplier product catalogue mappings"),
    ];

    db.with_write_tx(|tx| {
        let sku: Option<String> = tx
            .query_row(
                "SELECT sku FROM products WHERE id = ?1 AND business_id = ?2",
                params![product_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        let Some(sku) = sku else {
            return Err(StorageError::NotFound("Product not found.".to_owned()));
        };

        let mut reasons: Vec<&str> = Vec::new();
        for &(table, label) in REFERENCE_CHECKS {
            let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE product_id = ?1)");
            let has_ref: i64 = tx.query_row(&sql, [product_id.as_bytes().as_slice()], |r| r.get(0))?;
            if has_ref == 1 {
                reasons.push(label);
            }
        }

        if !reasons.is_empty() {
            return Err(StorageError::Conflict(format!(
                "Cannot delete product '{sku}' because it is referenced by {}. Archive this product instead to preserve historical business records.",
                reasons.join(", ")
            )));
        }

        let deleted = tx.execute(
            "DELETE FROM products WHERE id = ?1 AND business_id = ?2",
            params![product_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
        )?;
        if deleted == 0 {
            return Err(StorageError::NotFound("Product not found.".to_owned()));
        }

        let now = UtcTimestamp::now().epoch_millis();
        let summary = format!(r#"{{"sku":"{sku}"}}"#);
        write_audit(tx, business_id, "PRODUCT_DELETED", "PRODUCT", product_id, &summary, now)?;
        Ok(())
    })
}

/// Queries products with database-side search, filtering, sorting, and pagination.
pub fn list_products(db: &Database, query: &ProductQuery<'_>) -> Result<ProductPage, StorageError> {
    let page = query.page.max(1);
    let page_size = query.page_size.clamp(1, 200);
    let offset = i64::from(page - 1) * i64::from(page_size);

    let search_pattern = query
        .search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let status_clause = match query.status {
        ProductStatusFilter::Active => "AND p.deleted_at IS NULL AND p.is_active = 1",
        ProductStatusFilter::Archived => "AND (p.deleted_at IS NOT NULL OR p.is_active = 0)",
        ProductStatusFilter::All => "",
    };

    let order_col = match query.sort_by {
        ProductSortField::Name => "p.name",
        ProductSortField::Sku => "p.sku",
        ProductSortField::SalePrice => "p.sale_price_minor",
        ProductSortField::UpdatedAt => "p.updated_at",
    };
    let order_dir = match query.sort_dir {
        SortDirection::Asc => "ASC",
        SortDirection::Desc => "DESC",
    };

    let conditions = format!(
        "p.business_id = ?1 {status_clause}
         AND (?2 IS NULL OR lower(p.name) LIKE ?2 OR lower(p.sku) LIKE ?2 OR lower(COALESCE(p.barcode, '')) LIKE ?2)
         AND (?3 IS NULL OR p.category_id = ?3)
         AND (?4 IS NULL OR p.brand_id = ?4)"
    );

    let cat_bytes = query.category_id.map(|c| *c.as_bytes());
    let brand_bytes = query.brand_id.map(|b| *b.as_bytes());

    let count_sql = format!("SELECT COUNT(*) FROM products p WHERE {conditions}");
    let total_count: i64 = db.connection().query_row(
        &count_sql,
        params![
            query.business_id.as_bytes().as_slice(),
            search_pattern.as_deref(),
            cat_bytes,
            brand_bytes,
        ],
        |r| r.get(0),
    )?;

    let list_sql = format!(
        "SELECT
            p.id, p.business_id, p.category_id, c.name, p.brand_id, b.name,
            p.unit_id, u.code, p.sku, p.barcode, p.name, p.description, p.image_ref,
            p.currency_code, p.cost_price_minor, p.sale_price_minor, p.tax_rate_bps,
            p.reorder_level_scaled, p.is_active, p.version, p.created_at, p.updated_at, p.deleted_at
         FROM products p
         INNER JOIN units u ON u.id = p.unit_id
         LEFT JOIN categories c ON c.id = p.category_id
         LEFT JOIN brands b ON b.id = p.brand_id
         WHERE {conditions}
         ORDER BY {order_col} {order_dir}
         LIMIT ?5 OFFSET ?6"
    );

    let mut stmt = db.connection().prepare(&list_sql)?;
    let rows = stmt.query_map(
        params![
            query.business_id.as_bytes().as_slice(),
            search_pattern.as_deref(),
            cat_bytes,
            brand_bytes,
            i64::from(page_size),
            offset,
        ],
        map_product_row,
    )?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }

    Ok(ProductPage {
        items,
        total_count,
        page,
        page_size,
    })
}

/// Ensures `DomainError` maps cleanly into `StorageError`.
#[allow(dead_code)]
fn _assert_domain_err(e: DomainError) -> StorageError {
    StorageError::Domain(e)
}
