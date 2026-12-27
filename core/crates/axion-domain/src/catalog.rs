//! Product catalogue domain validation, SKU normalization, and barcode policy.
//!
//! Policy highlights:
//! - Barcodes are always stored as strings (`TEXT`), preserving leading zeros.
//! - SKUs are trimmed and uppercased for consistent uniqueness checks.
//! - Prices use signed 64-bit minor currency units (`Money`) and must be non-negative.
//! - Reorder thresholds use fixed-point `Quantity` (`qty * 10,000`) and must be non-negative.

use crate::{Currency, DomainError, Money, Quantity};

/// Maximum permitted length for a product name.
pub const MAX_PRODUCT_NAME_LEN: usize = 160;
/// Maximum permitted length for a product SKU.
pub const MAX_SKU_LEN: usize = 64;
/// Maximum permitted length for a product barcode string.
pub const MAX_BARCODE_LEN: usize = 64;
/// Maximum permitted length for a product description.
pub const MAX_DESCRIPTION_LEN: usize = 2000;
/// Maximum permitted length for a category, brand, or unit name.
pub const MAX_CLASSIFICATION_NAME_LEN: usize = 100;
/// Maximum permitted length for a unit code.
pub const MAX_UNIT_CODE_LEN: usize = 20;
/// Maximum permitted tax rate in basis points (`10_000 = 100.00%`).
pub const MAX_TAX_RATE_BPS: i64 = 10_000;

/// Normalizes and validates a product name.
pub fn validate_product_name(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Validation {
            field: "name",
            message: "Product name is required.".to_owned(),
        });
    }
    if trimmed.chars().count() > MAX_PRODUCT_NAME_LEN {
        return Err(DomainError::Validation {
            field: "name",
            message: format!("Product name must not exceed {MAX_PRODUCT_NAME_LEN} characters."),
        });
    }
    Ok(trimmed.to_owned())
}

/// Normalizes (trim + ASCII uppercase) and validates a manually entered SKU.
///
/// Allowed characters: ASCII letters, digits, `-`, `_`, `.`, `/`.
pub fn normalize_and_validate_sku(raw: &str) -> Result<String, DomainError> {
    let normalized = raw.trim().to_ascii_uppercase();
    if normalized.is_empty() {
        return Err(DomainError::Validation {
            field: "sku",
            message: "SKU is required.".to_owned(),
        });
    }
    if normalized.len() > MAX_SKU_LEN {
        return Err(DomainError::Validation {
            field: "sku",
            message: format!("SKU must not exceed {MAX_SKU_LEN} characters."),
        });
    }
    if !normalized
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
    {
        return Err(DomainError::Validation {
            field: "sku",
            message: "SKU may only contain letters, digits, '-', '_', '.', or '/'.".to_owned(),
        });
    }
    Ok(normalized)
}

/// Validates an optional barcode string while **preserving leading zeros**
/// and exact case/content (only outer whitespace is trimmed).
///
/// Empty/whitespace-only input maps to `Ok(None)`.
pub fn validate_barcode(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(value) = raw else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > MAX_BARCODE_LEN {
        return Err(DomainError::Validation {
            field: "barcode",
            message: format!("Barcode must not exceed {MAX_BARCODE_LEN} characters."),
        });
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b' '))
    {
        return Err(DomainError::Validation {
            field: "barcode",
            message: "Barcode contains unsupported characters.".to_owned(),
        });
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validates an optional product description.
pub fn validate_description(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(value) = raw else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_DESCRIPTION_LEN {
        return Err(DomainError::Validation {
            field: "description",
            message: format!("Description must not exceed {MAX_DESCRIPTION_LEN} characters."),
        });
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validates an optional internal image filename (never an absolute path or traversal).
pub fn validate_image_ref(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(value) = raw else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains(':')
    {
        return Err(DomainError::Validation {
            field: "image_ref",
            message: "Image reference must be a safe internal filename without path separators."
                .to_owned(),
        });
    }
    if trimmed.len() > 128 {
        return Err(DomainError::Validation {
            field: "image_ref",
            message: "Image reference filename is too long.".to_owned(),
        });
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validates a non-negative monetary price against the business currency.
///
/// Explicit pricing policy:
/// - Negative purchase costs (`cost_price_minor < 0`) are rejected.
/// - Negative selling prices (`sale_price_minor < 0`) are rejected.
/// - Zero (`0` minor units) is intentionally permitted for free, sample, or promotional products.
pub fn validate_price(
    field: &'static str,
    price: Money,
    business_currency: Currency,
) -> Result<Money, DomainError> {
    if price.currency() != business_currency {
        return Err(DomainError::CurrencyMismatch {
            expected: business_currency.code().to_owned(),
            actual: price.currency().code().to_owned(),
        });
    }
    if price.amount_minor() < 0 {
        let message = match field {
            "cost_price_minor" => "Purchase cost cannot be negative.".to_owned(),
            "sale_price_minor" => "Selling price cannot be negative.".to_owned(),
            _ => "Price cannot be negative.".to_owned(),
        };
        return Err(DomainError::Validation { field, message });
    }
    Ok(price)
}

/// Validates a tax rate in basis points (`0..=10_000`).
pub fn validate_tax_rate_bps(bps: i64) -> Result<i64, DomainError> {
    if !(0..=MAX_TAX_RATE_BPS).contains(&bps) {
        return Err(DomainError::Validation {
            field: "tax_rate_bps",
            message: "Tax rate must be between 0% and 100%.".to_owned(),
        });
    }
    Ok(bps)
}

/// Validates a non-negative reorder threshold quantity.
pub fn validate_reorder_level(qty: Quantity) -> Result<Quantity, DomainError> {
    if qty.is_negative() {
        return Err(DomainError::Validation {
            field: "reorder_level",
            message: "Reorder threshold cannot be negative.".to_owned(),
        });
    }
    Ok(qty)
}

/// Validates a category or brand name.
pub fn validate_classification_name(field: &'static str, raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Validation {
            field,
            message: "Name is required.".to_owned(),
        });
    }
    if trimmed.chars().count() > MAX_CLASSIFICATION_NAME_LEN {
        return Err(DomainError::Validation {
            field,
            message: format!("Name must not exceed {MAX_CLASSIFICATION_NAME_LEN} characters."),
        });
    }
    Ok(trimmed.to_owned())
}

/// Normalizes and validates a unit code (e.g., `PCS`, `KG`, `L`).
pub fn validate_unit_code(raw: &str) -> Result<String, DomainError> {
    let code = raw.trim().to_ascii_uppercase();
    if code.is_empty() {
        return Err(DomainError::Validation {
            field: "code",
            message: "Unit code is required.".to_owned(),
        });
    }
    if code.len() > MAX_UNIT_CODE_LEN {
        return Err(DomainError::Validation {
            field: "code",
            message: format!("Unit code must not exceed {MAX_UNIT_CODE_LEN} characters."),
        });
    }
    if !code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(DomainError::Validation {
            field: "code",
            message: "Unit code may only contain ASCII letters, digits, or '_'.".to_owned(),
        });
    }
    Ok(code)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_normalizes_sku() {
        assert_eq!(
            normalize_and_validate_sku("  sku-001/a ").unwrap(),
            "SKU-001/A"
        );
        assert!(normalize_and_validate_sku("").is_err());
        assert!(normalize_and_validate_sku("BAD SKU!").is_err());
    }

    #[test]
    fn preserves_leading_zeros_in_barcode() {
        assert_eq!(
            validate_barcode(Some(" 0012345678905 ")).unwrap(),
            Some("0012345678905".to_owned())
        );
        assert_eq!(validate_barcode(Some("   ")).unwrap(), None);
        assert_eq!(validate_barcode(None).unwrap(), None);
    }

    #[test]
    fn rejects_path_traversal_in_image_ref() {
        assert!(validate_image_ref(Some("../secret.png")).is_err());
        assert!(validate_image_ref(Some("C:\\temp\\a.png")).is_err());
        assert_eq!(
            validate_image_ref(Some("abc123.png")).unwrap(),
            Some("abc123.png".to_owned())
        );
    }

    #[test]
    fn validates_price_currency_and_tax() {
        assert!(
            validate_price(
                "sale_price",
                Money::from_minor(-1, Currency::INR),
                Currency::INR
            )
            .is_err()
        );
        assert!(
            validate_price(
                "sale_price",
                Money::from_minor(100, Currency::USD),
                Currency::INR
            )
            .is_err()
        );
        assert!(validate_tax_rate_bps(1800).is_ok());
        assert!(validate_tax_rate_bps(10001).is_err());
        assert!(validate_reorder_level(Quantity::from_scaled(-1)).is_err());
    }
}
