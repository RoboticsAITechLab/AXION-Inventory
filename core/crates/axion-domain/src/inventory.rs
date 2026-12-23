//! Inventory status calculations and movement validation rules.
//!
//! Policy neutrality:
//! - Does NOT implement FIFO or Weighted Average valuation (unresolved decision).
//! - Does NOT enforce or reject negative stock globally (unresolved decision).

use crate::{DomainError, Quantity};

/// Maximum permitted length for a movement reason or reference string.
pub const MAX_REASON_LEN: usize = 500;
/// Maximum permitted length for an idempotency key.
pub const MAX_IDEMPOTENCY_KEY_LEN: usize = 128;

/// Derived stock status based strictly on `on_hand` and the product's `reorder_level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StockStatus {
    /// Available stock is greater than reorder threshold (or > 0 when reorder level is 0).
    InStock,
    /// Available stock is strictly positive but at or below a positive reorder threshold.
    LowStock,
    /// Available stock is zero or negative.
    OutOfStock,
}

impl StockStatus {
    /// Computes stock status deterministically from fixed-point quantities.
    ///
    /// Rules:
    /// - `on_hand <= 0` -> `OutOfStock`
    /// - `reorder_level > 0 && on_hand <= reorder_level` -> `LowStock`
    /// - otherwise -> `InStock`
    pub fn compute(on_hand: Quantity, reorder_level: Quantity) -> Self {
        if on_hand.scaled() <= 0 {
            Self::OutOfStock
        } else if reorder_level.scaled() > 0 && on_hand.scaled() <= reorder_level.scaled() {
            Self::LowStock
        } else {
            Self::InStock
        }
    }

    /// Returns stable code string for persistence/FFI/UI mapping.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InStock => "IN_STOCK",
            Self::LowStock => "LOW_STOCK",
            Self::OutOfStock => "OUT_OF_STOCK",
        }
    }
}

/// Validates that a stock movement quantity is strictly positive (`> 0`).
pub fn validate_positive_quantity(
    field: &'static str,
    qty: Quantity,
) -> Result<Quantity, DomainError> {
    if !qty.is_positive() {
        return Err(DomainError::Validation {
            field,
            message: "Quantity must be greater than zero.".to_owned(),
        });
    }
    Ok(qty)
}

/// Validates that a stock adjustment delta is non-zero (`!= 0`).
pub fn validate_non_zero_delta(delta: Quantity) -> Result<Quantity, DomainError> {
    if delta.is_zero() {
        return Err(DomainError::Validation {
            field: "quantity_delta",
            message: "Adjustment quantity change cannot be zero.".to_owned(),
        });
    }
    Ok(delta)
}

/// Validates a mandatory reason/reference field for manual stock movements.
pub fn validate_required_reason(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Validation {
            field: "reason",
            message: "A reason or reference is required for this stock movement.".to_owned(),
        });
    }
    if trimmed.chars().count() > MAX_REASON_LEN {
        return Err(DomainError::Validation {
            field: "reason",
            message: format!("Reason must not exceed {MAX_REASON_LEN} characters."),
        });
    }
    Ok(trimmed.to_owned())
}

/// Validates an optional reason/note string.
pub fn validate_optional_reason(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(value) = raw else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_REASON_LEN {
        return Err(DomainError::Validation {
            field: "reason",
            message: format!("Notes must not exceed {MAX_REASON_LEN} characters."),
        });
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validates an optional idempotency key for duplicate-submission prevention.
pub fn validate_idempotency_key(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(value) = raw else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > MAX_IDEMPOTENCY_KEY_LEN {
        return Err(DomainError::Validation {
            field: "idempotency_key",
            message: format!("Idempotency key must not exceed {MAX_IDEMPOTENCY_KEY_LEN} bytes."),
        });
    }
    Ok(Some(trimmed.to_owned()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn stock_status_rules_are_deterministic() {
        assert_eq!(
            StockStatus::compute(Quantity::ZERO, Quantity::from_scaled(10_000)),
            StockStatus::OutOfStock
        );
        assert_eq!(
            StockStatus::compute(Quantity::from_scaled(-5_000), Quantity::from_scaled(10_000)),
            StockStatus::OutOfStock
        );
        assert_eq!(
            StockStatus::compute(Quantity::from_scaled(10_000), Quantity::from_scaled(10_000)),
            StockStatus::LowStock
        );
        assert_eq!(
            StockStatus::compute(Quantity::from_scaled(10_001), Quantity::from_scaled(10_000)),
            StockStatus::InStock
        );
        // Zero reorder level means any positive stock is InStock.
        assert_eq!(
            StockStatus::compute(Quantity::from_scaled(1), Quantity::ZERO),
            StockStatus::InStock
        );
    }

    #[test]
    fn validates_quantities_reasons_and_idempotency_keys() {
        assert!(validate_positive_quantity("quantity", Quantity::ZERO).is_err());
        assert!(validate_positive_quantity("quantity", Quantity::from_scaled(-1)).is_err());
        assert!(validate_positive_quantity("quantity", Quantity::ONE).is_ok());

        assert!(validate_non_zero_delta(Quantity::ZERO).is_err());
        assert!(validate_non_zero_delta(Quantity::from_scaled(-10_000)).is_ok());

        assert!(validate_required_reason("   ").is_err());
        assert_eq!(
            validate_required_reason(" Stock count ").unwrap(),
            "Stock count"
        );
        assert!(validate_optional_reason(Some("")).unwrap().is_none());
        assert!(validate_idempotency_key(Some("req-123")).unwrap().is_some());
    }
}
