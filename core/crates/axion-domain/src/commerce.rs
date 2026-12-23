//! Exact integer commerce calculations, discount/tax policy, and document numbering.
//!
//! Policy:
//! - All monetary calculations use `i128` intermediates and convert safely to `i64` minor units.
//! - Zero floating-point arithmetic anywhere.
//! - Order of calculation (tax-exclusive):
//!   1. `gross = round(unit_price_minor * quantity_scaled / 10_000)`
//!   2. `discount = round(gross * discount_bps / 10_000)`
//!   3. `net = gross - discount`
//!   4. `tax = round(net * tax_rate_bps / 10_000)`
//!   5. `line_total = net + tax`

use crate::money::div_round_i128;
use crate::{Currency, DomainError, QUANTITY_SCALE, RoundingMode};

/// Calculated exact minor-unit totals for a single order/invoice line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineTotals {
    /// Pre-discount, pre-tax extended price.
    pub gross_minor: i64,
    /// Discount amount in minor units.
    pub discount_minor: i64,
    /// Taxable net amount (`gross - discount`).
    pub net_minor: i64,
    /// Tax amount in minor units.
    pub tax_minor: i64,
    /// Final line total (`net + tax`).
    pub total_minor: i64,
}

/// Calculated exact minor-unit totals for a document header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentTotals {
    /// Sum of line gross amounts.
    pub subtotal_minor: i64,
    /// Sum of line discounts.
    pub discount_minor: i64,
    /// Sum of line taxes.
    pub tax_minor: i64,
    /// Additional shipping/freight charges.
    pub shipping_minor: i64,
    /// Final payable total (`subtotal - discount + tax + shipping`).
    pub total_minor: i64,
}

/// Calculates exact line totals using `i128` intermediates and explicit rounding.
pub fn calculate_line_totals(
    quantity_scaled: i64,
    unit_price_minor: i64,
    discount_bps: i64,
    tax_rate_bps: i64,
    _currency: Currency,
    rounding: RoundingMode,
) -> Result<LineTotals, DomainError> {
    if quantity_scaled <= 0 {
        return Err(DomainError::Validation {
            field: "quantity_scaled",
            message: "Line quantity must be greater than zero.".to_owned(),
        });
    }
    if unit_price_minor < 0 {
        return Err(DomainError::Validation {
            field: "unit_price_minor",
            message: "Unit price cannot be negative.".to_owned(),
        });
    }
    if !(0..=10_000).contains(&discount_bps) {
        return Err(DomainError::Validation {
            field: "discount_bps",
            message: "Discount must be between 0% and 100%.".to_owned(),
        });
    }
    if !(0..=10_000).contains(&tax_rate_bps) {
        return Err(DomainError::Validation {
            field: "tax_rate_bps",
            message: "Tax rate must be between 0% and 100%.".to_owned(),
        });
    }

    let gross_128 = div_round_i128(
        i128::from(unit_price_minor) * i128::from(quantity_scaled),
        i128::from(QUANTITY_SCALE),
        rounding,
    )?;
    let discount_128 = div_round_i128(gross_128 * i128::from(discount_bps), 10_000, rounding)?;
    let net_128 = gross_128
        .checked_sub(discount_128)
        .ok_or(DomainError::MoneyOverflow)?;
    let tax_128 = div_round_i128(net_128 * i128::from(tax_rate_bps), 10_000, rounding)?;
    let total_128 = net_128
        .checked_add(tax_128)
        .ok_or(DomainError::MoneyOverflow)?;

    Ok(LineTotals {
        gross_minor: i64::try_from(gross_128).map_err(|_| DomainError::MoneyOverflow)?,
        discount_minor: i64::try_from(discount_128).map_err(|_| DomainError::MoneyOverflow)?,
        net_minor: i64::try_from(net_128).map_err(|_| DomainError::MoneyOverflow)?,
        tax_minor: i64::try_from(tax_128).map_err(|_| DomainError::MoneyOverflow)?,
        total_minor: i64::try_from(total_128).map_err(|_| DomainError::MoneyOverflow)?,
    })
}

/// Aggregates exact document totals from calculated lines plus shipping charges.
pub fn calculate_document_totals(
    lines: &[LineTotals],
    shipping_minor: i64,
) -> Result<DocumentTotals, DomainError> {
    if shipping_minor < 0 {
        return Err(DomainError::Validation {
            field: "shipping_minor",
            message: "Shipping charge cannot be negative.".to_owned(),
        });
    }
    let mut subtotal: i64 = 0;
    let mut discount: i64 = 0;
    let mut tax: i64 = 0;

    for line in lines {
        subtotal = subtotal
            .checked_add(line.gross_minor)
            .ok_or(DomainError::MoneyOverflow)?;
        discount = discount
            .checked_add(line.discount_minor)
            .ok_or(DomainError::MoneyOverflow)?;
        tax = tax
            .checked_add(line.tax_minor)
            .ok_or(DomainError::MoneyOverflow)?;
    }

    let total = subtotal
        .checked_sub(discount)
        .and_then(|v| v.checked_add(tax))
        .and_then(|v| v.checked_add(shipping_minor))
        .ok_or(DomainError::MoneyOverflow)?;

    Ok(DocumentTotals {
        subtotal_minor: subtotal,
        discount_minor: discount,
        tax_minor: tax,
        shipping_minor,
        total_minor: total,
    })
}

/// Formats a unique sequential business document number (e.g., `PO-00001`).
pub fn format_document_number(prefix: &str, seq: i64, padding: u32) -> String {
    let width = usize::try_from(padding.clamp(1, 12)).unwrap_or(5);
    format!("{}-{seq:0width$}", prefix.trim().to_ascii_uppercase())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn calculates_exact_line_and_document_totals_without_floats() {
        // 2.5 units @ ₹100.00 = ₹250.00 gross
        // 10% discount = ₹25.00 -> net = ₹225.00
        // 18% tax on net = ₹40.50 -> total = ₹265.50
        let line = calculate_line_totals(
            25_000,
            10_000,
            1_000,
            1_800,
            Currency::INR,
            RoundingMode::HalfEven,
        )
        .unwrap();
        assert_eq!(line.gross_minor, 25_000);
        assert_eq!(line.discount_minor, 2_500);
        assert_eq!(line.net_minor, 22_500);
        assert_eq!(line.tax_minor, 4_050);
        assert_eq!(line.total_minor, 26_550);

        let doc = calculate_document_totals(&[line], 1_500).unwrap();
        assert_eq!(doc.total_minor, 28_050);
    }

    #[test]
    fn formats_document_numbers_with_padding() {
        assert_eq!(format_document_number("po", 42, 5), "PO-00042");
        assert_eq!(format_document_number("INV", 123456, 5), "INV-123456");
    }
}
