//! Pure domain foundation crate for AXION Inventory.
//!
//! Phase 0 defines only core identity and ABI contract constants.
//! No business features or persistence logic belong in this phase.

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
