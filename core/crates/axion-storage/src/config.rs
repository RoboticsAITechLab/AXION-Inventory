//! Part 1 Storage: Business Profile, Multi-Currency Regional Settings,
//! Extensible Regional Tax Configuration (US, CA, EU, IN, Custom), and
//! Cloud-Readiness Configuration (Desktop-Only default).

use crate::{Database, StorageError};
use axion_domain::cloud::{OperatingMode, validate_cloud_endpoint};
use axion_domain::{Currency, EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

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

/// Complete business profile combining v1 `businesses` and v9 `business_profiles`.
#[derive(Debug, Clone)]
pub struct BusinessProfileRecord {
    /// Business UUID.
    pub business_id: String,
    /// Display name.
    pub name: String,
    /// Legal entity name.
    pub legal_name: Option<String>,
    /// Primary tax registration identifier (EIN, BN, VAT ID, GSTIN, etc.).
    pub tax_registration_id: Option<String>,
    /// Street address.
    pub address_line1: Option<String>,
    /// City.
    pub city: Option<String>,
    /// State or province.
    pub state_province: Option<String>,
    /// ZIP or postal code.
    pub postal_code: Option<String>,
    /// ISO 3166-1 alpha-2 country code.
    pub country_code: String,
    /// Business phone.
    pub phone: Option<String>,
    /// Business email.
    pub email: Option<String>,
    /// Website URL.
    pub website: Option<String>,
    /// Optional logo file reference.
    pub logo_ref: Option<String>,
    /// Active ISO 4217 default currency code.
    pub default_currency: String,
    /// Active IANA timezone string.
    pub timezone: String,
}

/// Regional & currency formatting settings.
#[derive(Debug, Clone)]
pub struct RegionalSettingsRecord {
    /// ISO 3166-1 alpha-2 country code.
    pub country_code: String,
    /// ISO 4217 currency code (`USD`, `CAD`, `EUR`, `GBP`, `INR`, ...).
    pub currency_code: String,
    /// Display symbol (`$`, `CA$`, `€`, `£`, `₹`, ...).
    pub currency_symbol: String,
    /// Minor-unit decimal places (0, 2, or 3).
    pub minor_unit_exponent: u8,
    /// IANA timezone (e.g. `"UTC"`, `"America/New_York"`, `"America/Toronto"`, `"Europe/Berlin"`).
    pub timezone: String,
    /// Date display pattern.
    pub date_format: String,
    /// Time display pattern.
    pub time_format: String,
    /// Decimal separator character.
    pub decimal_separator: String,
    /// Thousands grouping separator.
    pub thousands_separator: String,
    /// `IMPERIAL` or `METRIC`.
    pub measurement_system: String,
}

/// Multi-component tax definition row.
#[derive(Debug, Clone)]
pub struct TaxComponentRecord {
    /// Component UUID.
    pub id: String,
    /// Component code (`SALES_TAX`, `GST`, `HST`, `PST`, `QST`, `VAT`, `CGST`, `SGST`, `IGST`).
    pub code: String,
    /// Human-readable label.
    pub label: String,
    /// Tax rate in basis points (100 bps = 1.00%).
    pub rate_bps: i64,
    /// Optional state/province/country jurisdiction.
    pub jurisdiction: Option<String>,
    /// Optional HSN/SAC code (for India secondary market).
    pub hsn_sac_code: Option<String>,
}

/// Tax profile with its ordered components.
#[derive(Debug, Clone)]
pub struct TaxProfileRecord {
    /// Profile UUID.
    pub id: String,
    /// Legacy regional classification (`US`, `CA`, `EU`, `IN`, `CUSTOM`).
    pub region_code: String,
    /// Optional ISO 3166-1 alpha-2 country identity (e.g. `GB`, `DE`, `IN`, `US`, `CA`).
    pub country_code: Option<String>,
    /// Display name.
    pub name: String,
    /// Whether prices include tax (e.g. EU VAT-inclusive).
    pub is_inclusive: bool,
    /// Whether this profile represents tax-exempt sales.
    pub is_exempt: bool,
    /// Whether this is the default profile for new items/orders.
    pub is_default: bool,
    /// Whether active.
    pub is_active: bool,
    /// Component rates composing this profile.
    pub components: Vec<TaxComponentRecord>,
}

/// Input component for creating a tax profile.
#[derive(Debug, Clone)]
pub struct TaxComponentInput {
    /// Component code.
    pub code: String,
    /// Label.
    pub label: String,
    /// Rate in basis points (0–10000).
    pub rate_bps: i64,
    /// Optional jurisdiction.
    pub jurisdiction: Option<String>,
    /// Optional HSN/SAC code.
    pub hsn_sac_code: Option<String>,
}

/// Cloud-readiness configuration record.
#[derive(Debug, Clone)]
pub struct CloudConfigRecord {
    /// Operating mode (`DESKTOP_ONLY` or `CLOUD_READY`).
    pub operating_mode: String,
    /// Optional future HTTPS endpoint URL.
    pub sync_endpoint_url: Option<String>,
    /// Optional future cloud tenant ID.
    pub tenant_id: Option<String>,
    /// Monotonic configuration version.
    pub version: i64,
}

/// Idempotently initializes default international configuration rows for a business
/// and seeds disabled/configurable starter tax profile templates for US, CA, EU, and IN.
#[allow(clippy::type_complexity)]
pub fn ensure_default_international_config(
    db: &mut Database,
    business_id: EntityId,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    let biz = business_id.as_bytes();
    db.with_write_tx(|tx| {
        let (curr, tz): (String, String) = tx.query_row(
            "SELECT default_currency, timezone FROM businesses WHERE id = ?1",
            [biz.as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let parsed_curr = Currency::from_code(&curr).unwrap_or(Currency::USD);
        let default_country = match parsed_curr.code() {
            "CAD" => "CA",
            "EUR" => "DE",
            "GBP" => "GB",
            "INR" => "IN",
            _ => "US",
        };
        let measurement = if default_country == "US" { "IMPERIAL" } else { "METRIC" };

        tx.execute(
            "INSERT OR IGNORE INTO business_profiles (business_id, country_code, updated_at)
             VALUES (?1, ?2, ?3)",
            params![biz.as_slice(), default_country, now],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO regional_settings (
                business_id, country_code, currency_code, currency_symbol, timezone,
                date_format, time_format, decimal_separator, thousands_separator,
                measurement_system, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, 'yyyy-MM-dd', 'HH:mm', '.', ',', ?6, ?7)",
            params![
                biz.as_slice(),
                default_country,
                parsed_curr.code(),
                parsed_curr.symbol(),
                tz,
                measurement,
                now
            ],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO cloud_configuration (business_id, operating_mode, version, updated_at)
             VALUES (?1, 'DESKTOP_ONLY', 1, ?2)",
            params![biz.as_slice(), now],
        )?;

        // Seed starter configurable regional tax templates (0 bps default — never claims compliance)
        let existing_tax_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM tax_profiles WHERE business_id = ?1",
            [biz.as_slice()],
            |r| r.get(0),
        )?;
        if existing_tax_count == 0 {
            let templates: &[(&str, &str, bool, bool, &[(&str, &str)])] = &[
                ("US", "US Sales Tax (Configurable)", false, false, &[("STATE_TAX", "State Sales Tax"), ("LOCAL_TAX", "Local / County Tax")]),
                ("CA", "Canada GST/HST/PST (Configurable)", false, false, &[("GST", "Federal GST"), ("PST", "Provincial PST / QST")]),
                ("EU", "Europe VAT (Tax-Inclusive Template)", true, false, &[("VAT", "Standard VAT")]),
                ("IN", "India GST (CGST/SGST Template)", false, false, &[("CGST", "Central GST"), ("SGST", "State GST")]),
                ("CUSTOM", "Tax Exempt (0%)", false, true, &[]),
            ];
            for (region, name, is_inc, is_ex, comps) in templates {
                let pid = EntityId::new_v7();
                let country_code: Option<&str> = match *region {
                    "US" | "CA" | "IN" => Some(*region),
                    _ => None,
                };
                tx.execute(
                    "INSERT INTO tax_profiles (
                        id, business_id, region_code, country_code, name, is_inclusive, is_exempt, is_default, is_active, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 1, ?8)",
                    params![
                        pid.as_bytes().as_slice(),
                        biz.as_slice(),
                        region,
                        country_code,
                        name,
                        i64::from(*is_inc),
                        i64::from(*is_ex),
                        now
                    ],
                )?;
                for (idx, (code, label)) in comps.iter().enumerate() {
                    let cid = EntityId::new_v7();
                    tx.execute(
                        "INSERT INTO tax_components (id, tax_profile_id, code, label, rate_bps, sort_order)
                         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
                        params![
                            cid.as_bytes().as_slice(),
                            pid.as_bytes().as_slice(),
                            code,
                            label,
                            i64::try_from(idx).unwrap_or(0)
                        ],
                    )?;
                }
            }
        }
        Ok(())
    })
}

/// Reads the full business profile.
pub fn get_business_profile(
    db: &Database,
    business_id: EntityId,
) -> Result<BusinessProfileRecord, StorageError> {
    let biz = business_id.as_bytes();
    let row = db.connection().query_row(
        "SELECT b.name, b.legal_name, COALESCE(bp.tax_registration_id, b.tax_identifier),
                b.default_currency, b.timezone,
                bp.address_line1, bp.city, bp.state_province, bp.postal_code,
                COALESCE(bp.country_code, 'US'), bp.phone, bp.email, bp.website, bp.logo_ref
         FROM businesses b
         LEFT JOIN business_profiles bp ON bp.business_id = b.id
         WHERE b.id = ?1",
        [biz.as_slice()],
        |r| {
            Ok(BusinessProfileRecord {
                business_id: business_id.to_string(),
                name: r.get(0)?,
                legal_name: r.get(1)?,
                tax_registration_id: r.get(2)?,
                default_currency: r.get(3)?,
                timezone: r.get(4)?,
                address_line1: r.get(5)?,
                city: r.get(6)?,
                state_province: r.get(7)?,
                postal_code: r.get(8)?,
                country_code: r.get(9)?,
                phone: r.get(10)?,
                email: r.get(11)?,
                website: r.get(12)?,
                logo_ref: r.get(13)?,
            })
        },
    )?;
    Ok(row)
}

/// Updates the business profile atomically across `businesses` and `business_profiles`.
#[allow(clippy::too_many_arguments)]
pub fn save_business_profile(
    db: &mut Database,
    business_id: EntityId,
    name: &str,
    legal_name: Option<&str>,
    tax_registration_id: Option<&str>,
    address_line1: Option<&str>,
    city: Option<&str>,
    state_province: Option<&str>,
    postal_code: Option<&str>,
    country_code: &str,
    phone: Option<&str>,
    email: Option<&str>,
    website: Option<&str>,
    timezone: &str,
) -> Result<BusinessProfileRecord, StorageError> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(StorageError::Conflict(
            "business name is required".to_string(),
        ));
    }
    let cc = country_code.trim().to_ascii_uppercase();
    if cc.len() != 2 {
        return Err(StorageError::Conflict(
            "country code must be ISO 3166-1 alpha-2 (e.g. US, CA, DE, GB, IN)".to_string(),
        ));
    }
    let tz = timezone.trim();
    if tz.is_empty() {
        return Err(StorageError::Conflict("timezone is required".to_string()));
    }
    let now = UtcTimestamp::now().epoch_millis();
    let biz = business_id.as_bytes();
    db.with_write_tx(|tx| {
        tx.execute(
            "UPDATE businesses SET name = ?2, legal_name = ?3, tax_identifier = ?4, timezone = ?5, updated_at = ?6
             WHERE id = ?1",
            params![biz.as_slice(), clean_name, legal_name, tax_registration_id, tz, now],
        )?;
        tx.execute(
            "INSERT INTO business_profiles (
                business_id, address_line1, city, state_province, postal_code,
                country_code, phone, email, website, tax_registration_id, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(business_id) DO UPDATE SET
                address_line1 = excluded.address_line1,
                city = excluded.city,
                state_province = excluded.state_province,
                postal_code = excluded.postal_code,
                country_code = excluded.country_code,
                phone = excluded.phone,
                email = excluded.email,
                website = excluded.website,
                tax_registration_id = excluded.tax_registration_id,
                updated_at = excluded.updated_at",
            params![
                biz.as_slice(),
                address_line1,
                city,
                state_province,
                postal_code,
                cc,
                phone,
                email,
                website,
                tax_registration_id,
                now
            ],
        )?;
        tx.execute(
            "UPDATE regional_settings SET timezone = ?2, country_code = ?3, updated_at = ?4 WHERE business_id = ?1",
            params![biz.as_slice(), tz, cc, now],
        )?;
        Ok(())
    })?;
    get_business_profile(db, business_id)
}

/// Reads regional & multi-currency configuration.
pub fn get_regional_settings(
    db: &Database,
    business_id: EntityId,
) -> Result<RegionalSettingsRecord, StorageError> {
    let row = db.connection().query_row(
        "SELECT country_code, currency_code, currency_symbol, timezone, date_format,
                time_format, decimal_separator, thousands_separator, measurement_system
         FROM regional_settings WHERE business_id = ?1",
        [business_id.as_bytes().as_slice()],
        |r| {
            let code: String = r.get(1)?;
            let exp = Currency::from_code(&code)
                .map(|c| c.minor_unit_exponent())
                .unwrap_or(2);
            Ok(RegionalSettingsRecord {
                country_code: r.get(0)?,
                currency_code: code,
                currency_symbol: r.get(2)?,
                minor_unit_exponent: exp,
                timezone: r.get(3)?,
                date_format: r.get(4)?,
                time_format: r.get(5)?,
                decimal_separator: r.get(6)?,
                thousands_separator: r.get(7)?,
                measurement_system: r.get(8)?,
            })
        },
    )?;
    Ok(row)
}

/// Updates multi-currency and regional formatting settings, syncing `businesses.default_currency`.
#[allow(clippy::too_many_arguments)]
pub fn save_regional_settings(
    db: &mut Database,
    business_id: EntityId,
    country_code: &str,
    currency_code: &str,
    timezone: &str,
    date_format: &str,
    time_format: &str,
    decimal_separator: &str,
    thousands_separator: &str,
    measurement_system: &str,
) -> Result<RegionalSettingsRecord, StorageError> {
    let curr = Currency::from_code(currency_code)?;
    let cc = country_code.trim().to_ascii_uppercase();
    let meas = measurement_system.trim().to_ascii_uppercase();
    if cc.len() != 2 {
        return Err(StorageError::Conflict(
            "country code must be 2 letters".to_string(),
        ));
    }
    if !matches!(meas.as_str(), "IMPERIAL" | "METRIC") {
        return Err(StorageError::Conflict(
            "measurement system must be IMPERIAL or METRIC".to_string(),
        ));
    }
    let dec = decimal_separator.trim();
    if dec.len() != 1 {
        return Err(StorageError::Conflict(
            "decimal separator must be 1 character".to_string(),
        ));
    }
    let symbol = curr.symbol();
    let display_symbol = if symbol.is_empty() {
        curr.code()
    } else {
        symbol
    };
    let now = UtcTimestamp::now().epoch_millis();
    let biz = business_id.as_bytes();

    db.with_write_tx(|tx| {
        tx.execute(
            "UPDATE businesses SET default_currency = ?2, timezone = ?3, updated_at = ?4 WHERE id = ?1",
            params![biz.as_slice(), curr.code(), timezone.trim(), now],
        )?;
        tx.execute(
            "INSERT INTO regional_settings (
                business_id, country_code, currency_code, currency_symbol, timezone,
                date_format, time_format, decimal_separator, thousands_separator,
                measurement_system, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(business_id) DO UPDATE SET
                country_code = excluded.country_code,
                currency_code = excluded.currency_code,
                currency_symbol = excluded.currency_symbol,
                timezone = excluded.timezone,
                date_format = excluded.date_format,
                time_format = excluded.time_format,
                decimal_separator = excluded.decimal_separator,
                thousands_separator = excluded.thousands_separator,
                measurement_system = excluded.measurement_system,
                updated_at = excluded.updated_at",
            params![
                biz.as_slice(),
                cc,
                curr.code(),
                display_symbol,
                timezone.trim(),
                date_format.trim(),
                time_format.trim(),
                dec,
                thousands_separator,
                meas,
                now
            ],
        )?;
        Ok(())
    })?;
    get_regional_settings(db, business_id)
}

/// Lists all tax profiles and their components for a business.
#[allow(clippy::type_complexity)]
pub fn list_tax_profiles(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<TaxProfileRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, region_code, country_code, name, is_inclusive, is_exempt, is_default, is_active
         FROM tax_profiles WHERE business_id = ?1 ORDER BY is_default DESC, region_code ASC, name ASC",
    )?;
    let profiles: Vec<(
        Vec<u8>,
        String,
        Option<String>,
        String,
        bool,
        bool,
        bool,
        bool,
    )> = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get::<_, i64>(4)? != 0,
                r.get::<_, i64>(5)? != 0,
                r.get::<_, i64>(6)? != 0,
                r.get::<_, i64>(7)? != 0,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut comp_stmt = db.connection().prepare(
        "SELECT id, code, label, rate_bps, jurisdiction, hsn_sac_code
         FROM tax_components WHERE tax_profile_id = ?1 ORDER BY sort_order ASC, code ASC",
    )?;

    let mut out = Vec::new();
    for (id_b, region_code, country_code, name, is_inclusive, is_exempt, is_default, is_active) in
        profiles
    {
        let components = comp_stmt
            .query_map([id_b.as_slice()], |r| {
                Ok(TaxComponentRecord {
                    id: read_id(r.get(0)?)?.to_string(),
                    code: r.get(1)?,
                    label: r.get(2)?,
                    rate_bps: r.get(3)?,
                    jurisdiction: r.get(4)?,
                    hsn_sac_code: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        out.push(TaxProfileRecord {
            id: EntityId::from_slice(&id_b)?.to_string(),
            region_code,
            country_code,
            name,
            is_inclusive,
            is_exempt,
            is_default,
            is_active,
            components,
        });
    }
    Ok(out)
}

/// Creates a custom regional tax profile with one or more tax components.
/// Preserves legacy `region_code` compatibility and delegates to
/// `create_tax_profile_with_country` with `country_code = None`.
#[allow(clippy::too_many_arguments)]
pub fn create_tax_profile(
    db: &mut Database,
    business_id: EntityId,
    region_code: &str,
    name: &str,
    is_inclusive: bool,
    is_exempt: bool,
    is_default: bool,
    components: &[TaxComponentInput],
) -> Result<TaxProfileRecord, StorageError> {
    create_tax_profile_with_country(
        db,
        business_id,
        region_code,
        None,
        name,
        is_inclusive,
        is_exempt,
        is_default,
        components,
    )
}

/// Creates a tax profile with explicit optional ISO 3166-1 alpha-2 `country_code`
/// while preserving legacy `region_code` (`US`, `CA`, `EU`, `IN`, `CUSTOM`).
#[allow(clippy::too_many_arguments)]
pub fn create_tax_profile_with_country(
    db: &mut Database,
    business_id: EntityId,
    region_code: &str,
    country_code: Option<&str>,
    name: &str,
    is_inclusive: bool,
    is_exempt: bool,
    is_default: bool,
    components: &[TaxComponentInput],
) -> Result<TaxProfileRecord, StorageError> {
    let region = region_code.trim().to_ascii_uppercase();
    if !matches!(region.as_str(), "US" | "CA" | "EU" | "IN" | "CUSTOM") {
        return Err(StorageError::Conflict(format!(
            "unsupported tax region: {region}"
        )));
    }
    let resolved_country = match country_code.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let code = raw.to_ascii_uppercase();
            if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
                return Err(StorageError::Conflict(format!(
                    "invalid ISO country_code: {code}"
                )));
            }
            if crate::country_registry::find_country(&code).is_none() {
                return Err(StorageError::Conflict(format!(
                    "unsupported ISO country_code: {code}"
                )));
            }
            Some(code)
        }
        None if matches!(region.as_str(), "US" | "CA" | "IN") => Some(region.clone()),
        None => None,
    };
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(StorageError::Conflict(
            "tax profile name is required".to_string(),
        ));
    }
    for c in components {
        if !(0..=10_000).contains(&c.rate_bps) {
            return Err(StorageError::Conflict(format!(
                "tax component '{}' rate_bps must be between 0 and 10000",
                c.code
            )));
        }
    }
    let now = UtcTimestamp::now().epoch_millis();
    let pid = EntityId::new_v7();
    let mut created_comps = Vec::new();
    db.with_write_tx(|tx| {
        if is_default {
            tx.execute(
                "UPDATE tax_profiles SET is_default = 0 WHERE business_id = ?1",
                [business_id.as_bytes().as_slice()],
            )?;
        }
        tx.execute(
            "INSERT INTO tax_profiles (
                id, business_id, region_code, country_code, name, is_inclusive, is_exempt, is_default, is_active, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9)",
            params![
                pid.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                region,
                resolved_country,
                clean_name,
                i64::from(is_inclusive),
                i64::from(is_exempt),
                i64::from(is_default),
                now
            ],
        )?;
        for (idx, c) in components.iter().enumerate() {
            let cid = EntityId::new_v7();
            tx.execute(
                "INSERT INTO tax_components (
                    id, tax_profile_id, code, label, rate_bps, jurisdiction, hsn_sac_code, sort_order
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    cid.as_bytes().as_slice(),
                    pid.as_bytes().as_slice(),
                    c.code.trim().to_ascii_uppercase(),
                    c.label.trim(),
                    c.rate_bps,
                    c.jurisdiction.as_deref(),
                    c.hsn_sac_code.as_deref(),
                    i64::try_from(idx).unwrap_or(0)
                ],
            )?;
            created_comps.push(TaxComponentRecord {
                id: cid.to_string(),
                code: c.code.trim().to_ascii_uppercase(),
                label: c.label.trim().to_string(),
                rate_bps: c.rate_bps,
                jurisdiction: c.jurisdiction.clone(),
                hsn_sac_code: c.hsn_sac_code.clone(),
            });
        }
        Ok(())
    })?;
    Ok(TaxProfileRecord {
        id: pid.to_string(),
        region_code: region,
        country_code: resolved_country,
        name: clean_name.to_string(),
        is_inclusive,
        is_exempt,
        is_default,
        is_active: true,
        components: created_comps,
    })
}

/// Reads the cloud-readiness configuration (defaults to `DESKTOP_ONLY`).
pub fn get_cloud_configuration(
    db: &Database,
    business_id: EntityId,
) -> Result<CloudConfigRecord, StorageError> {
    let row = db
        .connection()
        .query_row(
            "SELECT operating_mode, sync_endpoint_url, tenant_id, version
             FROM cloud_configuration WHERE business_id = ?1",
            [business_id.as_bytes().as_slice()],
            |r| {
                Ok(CloudConfigRecord {
                    operating_mode: r.get(0)?,
                    sync_endpoint_url: r.get(1)?,
                    tenant_id: r.get(2)?,
                    version: r.get(3)?,
                })
            },
        )
        .optional()?
        .unwrap_or(CloudConfigRecord {
            operating_mode: "DESKTOP_ONLY".to_string(),
            sync_endpoint_url: None,
            tenant_id: None,
            version: 1,
        });
    Ok(row)
}

/// Updates cloud-readiness configuration (enforces HTTPS endpoint when provided).
pub fn save_cloud_configuration(
    db: &mut Database,
    business_id: EntityId,
    operating_mode: &str,
    sync_endpoint_url: Option<&str>,
    tenant_id: Option<&str>,
) -> Result<CloudConfigRecord, StorageError> {
    let mode = OperatingMode::parse(operating_mode)?;
    let endpoint = validate_cloud_endpoint(sync_endpoint_url)?;
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO cloud_configuration (business_id, operating_mode, sync_endpoint_url, tenant_id, version, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5)
             ON CONFLICT(business_id) DO UPDATE SET
                operating_mode = excluded.operating_mode,
                sync_endpoint_url = excluded.sync_endpoint_url,
                tenant_id = excluded.tenant_id,
                version = cloud_configuration.version + 1,
                updated_at = excluded.updated_at",
            params![
                business_id.as_bytes().as_slice(),
                mode.as_str(),
                endpoint,
                tenant_id.map(str::trim).filter(|s| !s.is_empty()),
                now
            ],
        )?;
        Ok(())
    })?;
    get_cloud_configuration(db, business_id)
}
