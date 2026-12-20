//! Versioned C ABI exports for AXION Inventory (`axion_core.dll`).
//!
//! Engineering invariants:
//! - Every exported `extern "C"` function must prevent Rust panics from unwinding
//!   across the FFI boundary via `std::panic::catch_unwind`.
//! - Any `unsafe` attribute or block must be minimal and explicitly justified.

use std::panic::catch_unwind;

/// Returns the version of the `axion_core` C ABI contract.
///
/// Returns `0` only if an unexpected panic is caught at the FFI boundary.
///
/// # Safety
/// This symbol has no pointer arguments and performs no memory dereferences.
/// `#[unsafe(no_mangle)]` is required by Rust Edition 2024 to export a stable C symbol.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn axion_abi_version() -> u32 {
    catch_unwind(|| axion_domain::ABI_VERSION).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_abi_version_matches_domain() {
        assert_eq!(axion_abi_version(), axion_domain::ABI_VERSION);
    }
}
