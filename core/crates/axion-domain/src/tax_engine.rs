//! Pure Universal Multi-Component Tax Engine (Phase 3).
//!
//! Uses exact `i128` integer math with explicit rounding — ZERO floating-point
//! arithmetic. Supports:
//! - Tax-exclusive single & multi-component taxes (US Sales Tax, CA GST/HST/PST, IN CGST/SGST/IGST)
//! - Tax-inclusive pricing (EU/UK VAT-inclusive): extracts exact base + component taxes
//!   so `taxable_minor + sum(component.tax_minor) == line_net_minor` with zero rounding drift.
//! - Tax-exempt profiles (`is_exempt = true` → 0 tax across all components).
//! - Any ISO 4217 currency precision (0-, 2-, or 3-decimal minor units).

use crate::money::div_round_i128;
use crate::{Currency, DomainError, RoundingMode};

/// Input definition of a single tax component inside a tax profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxComponentSpec {
    /// Component code (e.g. `"STATE_TAX"`, `"LOCAL_TAX"`, `"GST"`, `"PST"`, `"VAT"`, `"CGST"`, `"SGST"`, `"IGST"`).
    pub code: String,
    /// User-facing label.
    pub label: String,
    /// Rate in basis points (100 bps = 1.00%, 10_000 bps = 100.00%).
    pub rate_bps: i64,
    /// Optional state/province/region jurisdiction.
    pub jurisdiction: Option<String>,
}

/// Calculated tax amount for a single component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedTaxComponent {
    /// Component code.
    pub code: String,
    /// User-facing label.
    pub label: String,
    /// Optional jurisdiction.
    pub jurisdiction: Option<String>,
    /// Applied rate in basis points.
    pub rate_bps: i64,
    /// Taxable base in minor units.
    pub taxable_minor: i64,
    /// Computed tax amount in minor units.
    pub tax_minor: i64,
}

/// Complete line-level tax calculation result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxCalculationResult {
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Whether the input `net_amount_minor` already included tax.
    pub is_inclusive: bool,
    /// Whether the profile was tax-exempt.
    pub is_exempt: bool,
    /// Combined effective rate in basis points.
    pub total_rate_bps: i64,
    /// Net taxable base (excluding tax) in minor units.
    pub taxable_minor: i64,
    /// Total tax across all components in minor units.
    pub total_tax_minor: i64,
    /// Final line total (`taxable_minor + total_tax_minor`) in minor units.
    pub total_minor: i64,
    /// Ordered component-level breakdown.
    pub components: Vec<ComputedTaxComponent>,
}

/// Calculates exact single- or multi-component tax for a discounted line amount.
///
/// - When `is_exempt` is `true`, returns zero tax with empty breakdown.
/// - When `is_inclusive` is `false` (tax-exclusive):
///   `tax_i = round(net_amount_minor * rate_i / 10_000)`
///   `total = net_amount_minor + sum(tax_i)`
/// - When `is_inclusive` is `true` (tax-inclusive):
///   `taxable = round(net_amount_minor * 10_000 / (10_000 + total_rate_bps))`
///   `total_tax = net_amount_minor - taxable`
///   Components are allocated proportionally; any 1-unit rounding remainder is
///   assigned to the final component so `sum(tax_i) == total_tax` and
///   `taxable + total_tax == net_amount_minor` exactly.
pub fn calculate_universal_tax(
    net_amount_minor: i64,
    currency: Currency,
    is_inclusive: bool,
    is_exempt: bool,
    components: &[TaxComponentSpec],
    rounding: RoundingMode,
) -> Result<TaxCalculationResult, DomainError> {
    if net_amount_minor < 0 {
        return Err(DomainError::Validation {
            field: "net_amount_minor",
            message: "Taxable line amount cannot be negative.".to_owned(),
        });
    }

    if is_exempt || components.is_empty() {
        return Ok(TaxCalculationResult {
            currency_code: currency.code().to_owned(),
            is_inclusive,
            is_exempt,
            total_rate_bps: 0,
            taxable_minor: net_amount_minor,
            total_tax_minor: 0,
            total_minor: net_amount_minor,
            components: Vec::new(),
        });
    }

    let mut total_rate_bps: i64 = 0;
    for comp in components {
        if !(0..=10_000).contains(&comp.rate_bps) {
            return Err(DomainError::Validation {
                field: "rate_bps",
                message: format!(
                    "Tax component '{}' rate must be between 0 and 10000 bps.",
                    comp.code
                ),
            });
        }
        total_rate_bps = total_rate_bps
            .checked_add(comp.rate_bps)
            .ok_or(DomainError::MoneyOverflow)?;
    }
    if total_rate_bps > 10_000 {
        return Err(DomainError::Validation {
            field: "rate_bps",
            message: "Combined tax component rates cannot exceed 100% (10000 bps).".to_owned(),
        });
    }

    if total_rate_bps == 0 {
        let out = components
            .iter()
            .map(|c| ComputedTaxComponent {
                code: c.code.clone(),
                label: c.label.clone(),
                jurisdiction: c.jurisdiction.clone(),
                rate_bps: 0,
                taxable_minor: net_amount_minor,
                tax_minor: 0,
            })
            .collect();
        return Ok(TaxCalculationResult {
            currency_code: currency.code().to_owned(),
            is_inclusive,
            is_exempt: false,
            total_rate_bps: 0,
            taxable_minor: net_amount_minor,
            total_tax_minor: 0,
            total_minor: net_amount_minor,
            components: out,
        });
    }

    let net_128 = i128::from(net_amount_minor);
    let mut out_components = Vec::with_capacity(components.len());

    if is_inclusive {
        let denom = 10_000_i128 + i128::from(total_rate_bps);
        let taxable_128 = div_round_i128(net_128 * 10_000_i128, denom, rounding)?;
        let taxable_minor = i64::try_from(taxable_128).map_err(|_| DomainError::MoneyOverflow)?;
        let total_tax_minor = net_amount_minor
            .checked_sub(taxable_minor)
            .ok_or(DomainError::MoneyOverflow)?;

        let mut allocated: i64 = 0;
        let last_idx = components.len() - 1;
        for (idx, comp) in components.iter().enumerate() {
            let comp_tax = if idx == last_idx {
                total_tax_minor
                    .checked_sub(allocated)
                    .ok_or(DomainError::MoneyOverflow)?
            } else {
                let t = div_round_i128(
                    i128::from(total_tax_minor) * i128::from(comp.rate_bps),
                    i128::from(total_rate_bps),
                    rounding,
                )?;
                i64::try_from(t).map_err(|_| DomainError::MoneyOverflow)?
            };
            allocated = allocated
                .checked_add(comp_tax)
                .ok_or(DomainError::MoneyOverflow)?;
            out_components.push(ComputedTaxComponent {
                code: comp.code.clone(),
                label: comp.label.clone(),
                jurisdiction: comp.jurisdiction.clone(),
                rate_bps: comp.rate_bps,
                taxable_minor,
                tax_minor: comp_tax,
            });
        }

        Ok(TaxCalculationResult {
            currency_code: currency.code().to_owned(),
            is_inclusive: true,
            is_exempt: false,
            total_rate_bps,
            taxable_minor,
            total_tax_minor,
            total_minor: net_amount_minor,
            components: out_components,
        })
    } else {
        let mut total_tax_minor: i64 = 0;
        for comp in components {
            let t = div_round_i128(net_128 * i128::from(comp.rate_bps), 10_000_i128, rounding)?;
            let comp_tax = i64::try_from(t).map_err(|_| DomainError::MoneyOverflow)?;
            total_tax_minor = total_tax_minor
                .checked_add(comp_tax)
                .ok_or(DomainError::MoneyOverflow)?;
            out_components.push(ComputedTaxComponent {
                code: comp.code.clone(),
                label: comp.label.clone(),
                jurisdiction: comp.jurisdiction.clone(),
                rate_bps: comp.rate_bps,
                taxable_minor: net_amount_minor,
                tax_minor: comp_tax,
            });
        }
        let total_minor = net_amount_minor
            .checked_add(total_tax_minor)
            .ok_or(DomainError::MoneyOverflow)?;
        Ok(TaxCalculationResult {
            currency_code: currency.code().to_owned(),
            is_inclusive: false,
            is_exempt: false,
            total_rate_bps,
            taxable_minor: net_amount_minor,
            total_tax_minor,
            total_minor,
            components: out_components,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn us_multicomponent_sales_tax_exclusive() {
        let comps = vec![
            TaxComponentSpec {
                code: "STATE_TAX".to_owned(),
                label: "State Sales Tax".to_owned(),
                rate_bps: 625, // 6.25%
                jurisdiction: Some("TX".to_owned()),
            },
            TaxComponentSpec {
                code: "LOCAL_TAX".to_owned(),
                label: "Local Tax".to_owned(),
                rate_bps: 200, // 2.00%
                jurisdiction: Some("Austin".to_owned()),
            },
        ];
        let res = calculate_universal_tax(
            10_000, // $100.00
            Currency::USD,
            false,
            false,
            &comps,
            RoundingMode::HalfEven,
        )
        .unwrap();
        assert_eq!(res.taxable_minor, 10_000);
        assert_eq!(res.total_tax_minor, 825);
        assert_eq!(res.total_minor, 10_825);
        assert_eq!(res.components[0].tax_minor, 625);
        assert_eq!(res.components[1].tax_minor, 200);
    }

    #[test]
    fn eu_vat_inclusive_zero_rounding_drift() {
        let comps = vec![TaxComponentSpec {
            code: "VAT".to_owned(),
            label: "Standard VAT".to_owned(),
            rate_bps: 1_900, // 19%
            jurisdiction: Some("DE".to_owned()),
        }];
        let res = calculate_universal_tax(
            11_900, // €119.00 gross
            Currency::EUR,
            true,
            false,
            &comps,
            RoundingMode::HalfEven,
        )
        .unwrap();
        assert_eq!(res.taxable_minor, 10_000);
        assert_eq!(res.total_tax_minor, 1_900);
        assert_eq!(res.total_minor, 11_900);
        assert_eq!(res.taxable_minor + res.total_tax_minor, res.total_minor);
    }

    #[test]
    fn india_cgst_sgst_inclusive_sums_exact() {
        let comps = vec![
            TaxComponentSpec {
                code: "CGST".to_owned(),
                label: "Central GST".to_owned(),
                rate_bps: 900,
                jurisdiction: None,
            },
            TaxComponentSpec {
                code: "SGST".to_owned(),
                label: "State GST".to_owned(),
                rate_bps: 900,
                jurisdiction: None,
            },
        ];
        // Odd gross amount ensures rounding drift test
        let res = calculate_universal_tax(
            10_001,
            Currency::INR,
            true,
            false,
            &comps,
            RoundingMode::HalfEven,
        )
        .unwrap();
        let sum_comp: i64 = res.components.iter().map(|c| c.tax_minor).sum();
        assert_eq!(sum_comp, res.total_tax_minor);
        assert_eq!(res.taxable_minor + res.total_tax_minor, res.total_minor);
        assert_eq!(res.total_minor, 10_001);
    }

    #[test]
    fn exempt_and_zero_three_decimal_currencies() {
        let ex = calculate_universal_tax(
            5_000,
            Currency::CAD,
            false,
            true,
            &[],
            RoundingMode::HalfEven,
        )
        .unwrap();
        assert!(ex.is_exempt);
        assert_eq!(ex.total_tax_minor, 0);
        assert_eq!(ex.total_minor, 5_000);

        let jpy = calculate_universal_tax(
            1_000,
            Currency::JPY,
            false,
            false,
            &[TaxComponentSpec {
                code: "JCT".to_owned(),
                label: "Consumption Tax".to_owned(),
                rate_bps: 1_000,
                jurisdiction: None,
            }],
            RoundingMode::HalfEven,
        )
        .unwrap();
        assert_eq!(jpy.total_tax_minor, 100);
        assert_eq!(jpy.total_minor, 1_100);

        let kwd = calculate_universal_tax(
            10_000, // KWD 10.000
            Currency::KWD,
            false,
            false,
            &[TaxComponentSpec {
                code: "VAT".to_owned(),
                label: "VAT".to_owned(),
                rate_bps: 500, // 5%
                jurisdiction: None,
            }],
            RoundingMode::HalfEven,
        )
        .unwrap();
        assert_eq!(kwd.total_tax_minor, 500);
        assert_eq!(kwd.total_minor, 10_500);
    }

    #[test]
    fn rejects_invalid_rates_and_negative_amounts() {
        assert!(
            calculate_universal_tax(-1, Currency::USD, false, false, &[], RoundingMode::HalfEven)
                .is_err()
        );
        assert!(
            calculate_universal_tax(
                100,
                Currency::USD,
                false,
                false,
                &[
                    TaxComponentSpec {
                        code: "A".to_owned(),
                        label: "A".to_owned(),
                        rate_bps: 6_000,
                        jurisdiction: None,
                    },
                    TaxComponentSpec {
                        code: "B".to_owned(),
                        label: "B".to_owned(),
                        rate_bps: 5_000,
                        jurisdiction: None,
                    },
                ],
                RoundingMode::HalfEven
            )
            .is_err()
        );
    }
}
