//! Pure domain core and invariants for AXION Inventory.
//!
//! Contains exact integer monetary arithmetic, fixed-point quantity handling,
//! offline UUIDv7 identifiers, UTC timestamps, and immutable stock ledger types.

pub mod accounting;
pub mod catalog;
pub mod cloud;
pub mod commerce;
pub mod error;
pub mod ids;
pub mod inventory;
pub mod ledger;
pub mod money;
pub mod quantity;
pub mod security;
pub mod tax_engine;

pub use error::DomainError;
pub use ids::{EntityId, UtcTimestamp};
pub use ledger::MovementType;
pub use money::{Currency, Money, RoundingMode};
pub use quantity::{QUANTITY_SCALE, Quantity};
pub use tax_engine::{
    ComputedTaxComponent, TaxCalculationResult, TaxComponentSpec, calculate_universal_tax,
};

/// Semantic identifier of the core engine.
pub const CORE_ENGINE_NAME: &str = "axion-core";

/// Current version of the C ABI boundary exposed by `axion-ffi`.
///
/// Increment whenever an incompatible change is made to exported C symbols
/// or payload envelopes.
pub const ABI_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_version_is_positive() {
        const {
            assert!(ABI_VERSION >= 1);
        }
    }

    #[test]
    fn engine_name_is_non_empty() {
        const {
            assert!(!CORE_ENGINE_NAME.is_empty());
        }
    }
}
