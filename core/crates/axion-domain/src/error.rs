//! Domain error types for AXION Inventory.

use thiserror::Error;

/// Errors produced by pure domain value objects and invariants.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    /// Monetary arithmetic overflowed `i64`.
    #[error("monetary arithmetic overflow")]
    MoneyOverflow,

    /// Attempted to combine monetary values with different ISO 4217 currencies.
    #[error("currency mismatch: expected {expected}, got {actual}")]
    CurrencyMismatch {
        /// Left-hand ISO 4217 code.
        expected: String,
        /// Right-hand ISO 4217 code.
        actual: String,
    },

    /// Division by zero in monetary or quantity calculation.
    #[error("division by zero")]
    DivisionByZero,

    /// Invalid or unsupported ISO 4217 currency code.
    #[error("invalid currency code: {0}")]
    InvalidCurrencyCode(String),

    /// Quantity arithmetic overflowed `i64`.
    #[error("quantity arithmetic overflow")]
    QuantityOverflow,

    /// Invalid decimal string for quantity or money parsing.
    #[error("invalid decimal format: {0}")]
    InvalidDecimalFormat(String),

    /// Quantity exceeded the supported 4 decimal place fixed-point precision.
    #[error("quantity precision exceeds 4 decimal places: {0}")]
    ExcessiveQuantityPrecision(String),

    /// Invalid UUID string or byte slice.
    #[error("invalid entity identifier: {0}")]
    InvalidEntityId(String),

    /// Unknown stock movement type code.
    #[error("unknown stock movement type: {0}")]
    UnknownMovementType(String),

    /// Structured field validation error for catalog/business rules.
    #[error("{field}: {message}")]
    Validation {
        /// Field name that failed validation.
        field: &'static str,
        /// Actionable human-readable explanation.
        message: String,
    },
}
