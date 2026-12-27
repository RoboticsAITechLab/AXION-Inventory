//! Customer-Specific Per-SKU Pricing Override Matrix & Deterministic Price Resolution.
//!
//! Precedence (highest to lowest):
//! 1. Explicit authorized transaction price (handled by caller / manual override)
//! 2. Active customer-specific SKU override (`FIXED_PRICE` or `DISCOUNT_PERCENT`)
//! 3. Active customer-group default discount (`customer_groups.default_discount_bps`)
//! 4. Customer default discount (`customer_crm_profiles.default_discount_bps`)
//! 5. Standard product selling price (`products.sale_price_minor`)

use crate::{Database, StorageError};
use axion_domain::{Currency, EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

/// Persisted customer-specific SKU pricing rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerSkuPriceRecord {
    /// Rule UUIDv7.
    pub id: EntityId,
    /// Customer UUIDv7.
    pub customer_id: EntityId,
    /// Customer display name.
    pub customer_name: String,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product SKU.
    pub sku: String,
    /// Product display name.
    pub product_name: String,
    /// `FIXED_PRICE` or `DISCOUNT_PERCENT`.
    pub pricing_type: String,
    /// Override unit price in minor units (when `FIXED_PRICE`).
    pub fixed_price_minor: Option<i64>,
    /// Discount percentage in basis points (when `DISCOUNT_PERCENT`).
    pub discount_bps: i64,
    /// ISO currency code.
    pub currency_code: String,
    /// Optional start timestamp (UTC ms).
    pub effective_from_ms: Option<i64>,
    /// Optional end timestamp (UTC ms).
    pub effective_to_ms: Option<i64>,
    /// Whether the rule is active.
    pub is_active: bool,
    /// Last updated timestamp (UTC ms).
    pub updated_at: i64,
}

/// Output of deterministic customer/product price resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCustomerPrice {
    /// Resolved unit price in minor units.
    pub unit_price_minor: i64,
    /// Resolved discount in basis points (0..=10000).
    pub discount_bps: i64,
    /// Currency code of the resolved price.
    pub currency_code: String,
    /// Rule source: `CUSTOMER_SKU_FIXED`, `CUSTOMER_SKU_DISCOUNT`,
    /// `GROUP_DISCOUNT`, `CUSTOMER_DEFAULT_DISCOUNT`, or `STANDARD_PRICE`.
    pub source: String,
}

/// Creates a new customer-specific SKU pricing override rule.
#[allow(clippy::too_many_arguments)]
pub fn create_customer_sku_price(
    db: &mut Database,
    business_id: EntityId,
    customer_id: EntityId,
    product_id: EntityId,
    pricing_type: &str,
    fixed_price_minor: Option<i64>,
    discount_bps: i64,
    currency_code: &str,
    effective_from_ms: Option<i64>,
    effective_to_ms: Option<i64>,
) -> Result<CustomerSkuPriceRecord, StorageError> {
    let ptype = pricing_type.trim().to_ascii_uppercase();
    if !matches!(ptype.as_str(), "FIXED_PRICE" | "DISCOUNT_PERCENT") {
        return Err(StorageError::Conflict(format!(
            "Invalid pricing type '{pricing_type}'. Expected FIXED_PRICE or DISCOUNT_PERCENT."
        )));
    }
    let currency = Currency::from_code(currency_code)?;
    let (norm_fixed, norm_disc) = if ptype == "FIXED_PRICE" {
        let Some(p) = fixed_price_minor else {
            return Err(StorageError::Conflict(
                "Fixed price is required for FIXED_PRICE rules.".to_owned(),
            ));
        };
        if p < 0 {
            return Err(StorageError::Conflict(
                "Fixed override price cannot be negative.".to_owned(),
            ));
        }
        (Some(p), 0)
    } else {
        if !(0..=10_000).contains(&discount_bps) {
            return Err(StorageError::Conflict(
                "Discount percentage must be between 0 and 100%.".to_owned(),
            ));
        }
        (None, discount_bps)
    };
    if let (Some(from), Some(to)) = (effective_from_ms, effective_to_ms)
        && to < from
    {
        return Err(StorageError::Conflict(
            "Effective-to date cannot be earlier than effective-from date.".to_owned(),
        ));
    }

    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let cust_name: Option<String> = tx
            .query_row(
                "SELECT name FROM customers WHERE id = ?1 AND business_id = ?2",
                params![
                    customer_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        let Some(customer_name) = cust_name else {
            return Err(StorageError::NotFound("Customer not found.".to_owned()));
        };
        let prod_row: Option<(String, String)> = tx
            .query_row(
                "SELECT sku, name FROM products WHERE id = ?1 AND business_id = ?2",
                params![
                    product_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((sku, product_name)) = prod_row else {
            return Err(StorageError::NotFound("Product not found.".to_owned()));
        };

        tx.execute(
            "INSERT INTO customer_sku_prices (
                id, business_id, customer_id, product_id, pricing_type, fixed_price_minor,
                discount_bps, currency_code, effective_from_ms, effective_to_ms,
                is_active, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11, ?11)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                customer_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                ptype,
                norm_fixed,
                norm_disc,
                currency.code(),
                effective_from_ms,
                effective_to_ms,
                now,
            ],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                StorageError::Conflict(
                    "An active pricing rule already exists for this customer and SKU.".to_owned(),
                )
            } else {
                StorageError::Sqlite(e)
            }
        })?;

        Ok(CustomerSkuPriceRecord {
            id,
            customer_id,
            customer_name,
            product_id,
            sku,
            product_name,
            pricing_type: ptype,
            fixed_price_minor: norm_fixed,
            discount_bps: norm_disc,
            currency_code: currency.code().to_owned(),
            effective_from_ms,
            effective_to_ms,
            is_active: true,
            updated_at: now,
        })
    })
}

/// Lists customer-specific SKU pricing rules, optionally filtered by customer.
pub fn list_customer_sku_prices(
    db: &Database,
    business_id: EntityId,
    customer_id: Option<EntityId>,
    include_inactive: bool,
) -> Result<Vec<CustomerSkuPriceRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT r.id, r.customer_id, c.name, r.product_id, p.sku, p.name,
                r.pricing_type, r.fixed_price_minor, r.discount_bps, r.currency_code,
                r.effective_from_ms, r.effective_to_ms, r.is_active, r.updated_at
         FROM customer_sku_prices r
         INNER JOIN customers c ON c.id = r.customer_id
         INNER JOIN products p ON p.id = r.product_id
         WHERE r.business_id = ?1
           AND (?2 IS NULL OR r.customer_id = ?2)
           AND (?3 = 1 OR r.is_active = 1)
         ORDER BY c.name ASC, p.sku ASC",
    )?;
    let rows = stmt
        .query_map(
            params![
                business_id.as_bytes().as_slice(),
                customer_id.map(|c| *c.as_bytes()),
                i64::from(include_inactive),
            ],
            |r| {
                let id_b: [u8; 16] = r.get(0)?;
                let cust_b: [u8; 16] = r.get(1)?;
                let prod_b: [u8; 16] = r.get(3)?;
                Ok(CustomerSkuPriceRecord {
                    id: EntityId::from_bytes(id_b),
                    customer_id: EntityId::from_bytes(cust_b),
                    customer_name: r.get(2)?,
                    product_id: EntityId::from_bytes(prod_b),
                    sku: r.get(4)?,
                    product_name: r.get(5)?,
                    pricing_type: r.get(6)?,
                    fixed_price_minor: r.get(7)?,
                    discount_bps: r.get(8)?,
                    currency_code: r.get(9)?,
                    effective_from_ms: r.get(10)?,
                    effective_to_ms: r.get(11)?,
                    is_active: r.get::<_, i64>(12)? == 1,
                    updated_at: r.get(13)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Activates or deactivates a customer-specific SKU pricing rule.
pub fn set_customer_sku_price_active(
    db: &mut Database,
    business_id: EntityId,
    rule_id: EntityId,
    is_active: bool,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let changed = tx
            .execute(
                "UPDATE customer_sku_prices
                 SET is_active = ?1, updated_at = ?2
                 WHERE id = ?3 AND business_id = ?4",
                params![
                    i64::from(is_active),
                    now,
                    rule_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                ],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    StorageError::Conflict(
                        "Cannot reactivate: another active pricing rule exists for this customer and SKU."
                            .to_owned(),
                    )
                } else {
                    StorageError::Sqlite(e)
                }
            })?;
        if changed == 0 {
            return Err(StorageError::NotFound("Pricing rule not found.".to_owned()));
        }
        Ok(())
    })
}

/// Resolves the authoritative unit price and discount for a customer/product pair.
pub fn resolve_customer_product_price(
    db: &Database,
    business_id: EntityId,
    customer_id: Option<EntityId>,
    product_id: EntityId,
    as_of_ms: Option<i64>,
) -> Result<ResolvedCustomerPrice, StorageError> {
    let conn = db.connection();
    let now = as_of_ms.unwrap_or_else(|| UtcTimestamp::now().epoch_millis());

    let prod_row: Option<(i64, String)> = conn
        .query_row(
            "SELECT sale_price_minor, currency_code FROM products WHERE id = ?1 AND business_id = ?2",
            params![
                product_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((std_price_minor, std_currency)) = prod_row else {
        return Err(StorageError::NotFound("Product not found.".to_owned()));
    };

    if let Some(cid) = customer_id {
        // 1. Active customer-specific SKU override matching effective dates.
        let rule_row: Option<(String, Option<i64>, i64, String)> = conn
            .query_row(
                "SELECT pricing_type, fixed_price_minor, discount_bps, currency_code
                 FROM customer_sku_prices
                 WHERE business_id = ?1 AND customer_id = ?2 AND product_id = ?3
                   AND is_active = 1
                   AND (effective_from_ms IS NULL OR effective_from_ms <= ?4)
                   AND (effective_to_ms IS NULL OR effective_to_ms >= ?4)
                 LIMIT 1",
                params![
                    business_id.as_bytes().as_slice(),
                    cid.as_bytes().as_slice(),
                    product_id.as_bytes().as_slice(),
                    now,
                ],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;

        if let Some((ptype, fixed_opt, disc_bps, rule_curr)) = rule_row {
            if ptype == "FIXED_PRICE"
                && let Some(fixed_minor) = fixed_opt
            {
                return Ok(ResolvedCustomerPrice {
                    unit_price_minor: fixed_minor,
                    discount_bps: 0,
                    currency_code: rule_curr,
                    source: "CUSTOMER_SKU_FIXED".to_owned(),
                });
            }
            return Ok(ResolvedCustomerPrice {
                unit_price_minor: std_price_minor,
                discount_bps: disc_bps,
                currency_code: std_currency,
                source: "CUSTOMER_SKU_DISCOUNT".to_owned(),
            });
        }

        // 2. Customer group default discount / 3. Customer default discount.
        let disc_row: Option<(i64, i64)> = conn
            .query_row(
                "SELECT COALESCE(g.default_discount_bps, 0),
                        COALESCE(cp.default_discount_bps, 0)
                 FROM customer_crm_profiles cp
                 LEFT JOIN customer_groups g ON g.id = cp.group_id AND g.is_active = 1
                 WHERE cp.business_id = ?1 AND cp.customer_id = ?2",
                params![business_id.as_bytes().as_slice(), cid.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        if let Some((grp_disc, cust_disc)) = disc_row {
            if grp_disc > 0 {
                return Ok(ResolvedCustomerPrice {
                    unit_price_minor: std_price_minor,
                    discount_bps: grp_disc,
                    currency_code: std_currency,
                    source: "GROUP_DISCOUNT".to_owned(),
                });
            }
            if cust_disc > 0 {
                return Ok(ResolvedCustomerPrice {
                    unit_price_minor: std_price_minor,
                    discount_bps: cust_disc,
                    currency_code: std_currency,
                    source: "CUSTOMER_DEFAULT_DISCOUNT".to_owned(),
                });
            }
        }
    }

    // 4. Standard product selling price.
    Ok(ResolvedCustomerPrice {
        unit_price_minor: std_price_minor,
        discount_bps: 0,
        currency_code: std_currency,
        source: "STANDARD_PRICE".to_owned(),
    })
}
