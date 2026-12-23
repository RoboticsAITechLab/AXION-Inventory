//! Fixed-point quantity representation scaled by 10,000 (4 decimal places).
//!
//! Examples:
//! - `1` discrete unit = `10_000`
//! - `0.750` kg = `7_500`
//! - `2.1250` litres = `21_250`

use crate::DomainError;
use std::fmt;

/// Fixed-point quantity scale factor (4 decimal places).
pub const QUANTITY_SCALE: i64 = 10_000;

/// Fixed-point signed 64-bit quantity supporting up to 4 decimal places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Quantity {
    scaled: i64,
}

impl Quantity {
    /// Zero quantity.
    pub const ZERO: Self = Self { scaled: 0 };

    /// One whole unit (`1.0000`).
    pub const ONE: Self = Self {
        scaled: QUANTITY_SCALE,
    };

    /// Constructs a quantity from an already scaled `i64` (`value * 10_000`).
    pub const fn from_scaled(scaled: i64) -> Self {
        Self { scaled }
    }

    /// Constructs a quantity from a whole integer count.
    pub fn from_whole(whole: i64) -> Result<Self, DomainError> {
        let scaled = whole
            .checked_mul(QUANTITY_SCALE)
            .ok_or(DomainError::QuantityOverflow)?;
        Ok(Self { scaled })
    }

    /// Strictly parses a decimal string with at most 4 fractional digits.
    pub fn parse_decimal(input: &str) -> Result<Self, DomainError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(DomainError::InvalidDecimalFormat(input.to_owned()));
        }
        let (negative, rest) = if let Some(s) = trimmed.strip_prefix('-') {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix('+') {
            (false, s)
        } else {
            (false, trimmed)
        };
        if rest.is_empty() {
            return Err(DomainError::InvalidDecimalFormat(input.to_owned()));
        }

        let (int_part, frac_part) = match rest.split_once('.') {
            Some((i, f)) => (i, f),
            None => (rest, ""),
        };

        if int_part.is_empty() && frac_part.is_empty() {
            return Err(DomainError::InvalidDecimalFormat(input.to_owned()));
        }
        if !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(DomainError::InvalidDecimalFormat(input.to_owned()));
        }
        if frac_part.len() > 4 {
            return Err(DomainError::ExcessiveQuantityPrecision(input.to_owned()));
        }

        let whole: i64 = if int_part.is_empty() {
            0
        } else {
            int_part
                .parse()
                .map_err(|_| DomainError::QuantityOverflow)?
        };

        let mut frac_scaled: i64 = 0;
        let mut weight: i64 = 1_000;
        for b in frac_part.bytes() {
            let digit = i64::from(b - b'0');
            frac_scaled = frac_scaled
                .checked_add(digit * weight)
                .ok_or(DomainError::QuantityOverflow)?;
            weight /= 10;
        }

        let base = whole
            .checked_mul(QUANTITY_SCALE)
            .and_then(|w| w.checked_add(frac_scaled))
            .ok_or(DomainError::QuantityOverflow)?;

        let scaled = if negative {
            base.checked_neg().ok_or(DomainError::QuantityOverflow)?
        } else {
            base
        };
        Ok(Self { scaled })
    }

    /// Returns the raw scaled integer (`quantity * 10_000`).
    pub const fn scaled(&self) -> i64 {
        self.scaled
    }

    /// Checked addition.
    pub fn checked_add(self, rhs: Self) -> Result<Self, DomainError> {
        let scaled = self
            .scaled
            .checked_add(rhs.scaled)
            .ok_or(DomainError::QuantityOverflow)?;
        Ok(Self { scaled })
    }

    /// Checked subtraction.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, DomainError> {
        let scaled = self
            .scaled
            .checked_sub(rhs.scaled)
            .ok_or(DomainError::QuantityOverflow)?;
        Ok(Self { scaled })
    }

    /// Checked negation.
    pub fn checked_neg(self) -> Result<Self, DomainError> {
        let scaled = self
            .scaled
            .checked_neg()
            .ok_or(DomainError::QuantityOverflow)?;
        Ok(Self { scaled })
    }

    /// Returns true if quantity is strictly positive.
    pub const fn is_positive(&self) -> bool {
        self.scaled > 0
    }

    /// Returns true if quantity is strictly negative.
    pub const fn is_negative(&self) -> bool {
        self.scaled < 0
    }

    /// Returns true if quantity equals zero.
    pub const fn is_zero(&self) -> bool {
        self.scaled == 0
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let abs = self.scaled.unsigned_abs();
        let whole = abs / (QUANTITY_SCALE as u64);
        let frac = abs % (QUANTITY_SCALE as u64);
        if self.scaled < 0 {
            write!(f, "-{whole}.{frac:04}")
        } else {
            write!(f, "{whole}.{frac:04}")
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_whole_and_fractional_quantities() {
        assert_eq!(Quantity::parse_decimal("5").unwrap().scaled(), 50_000);
        assert_eq!(Quantity::parse_decimal("0.75").unwrap().scaled(), 7_500);
        assert_eq!(Quantity::parse_decimal("2.1250").unwrap().scaled(), 21_250);
        assert_eq!(
            Quantity::parse_decimal("-1.0005").unwrap().scaled(),
            -10_005
        );
    }

    #[test]
    fn rejects_excessive_precision_and_invalid_input() {
        assert!(matches!(
            Quantity::parse_decimal("1.12345"),
            Err(DomainError::ExcessiveQuantityPrecision(_))
        ));
        assert!(matches!(
            Quantity::parse_decimal("abc"),
            Err(DomainError::InvalidDecimalFormat(_))
        ));
        assert!(matches!(
            Quantity::parse_decimal(""),
            Err(DomainError::InvalidDecimalFormat(_))
        ));
    }

    #[test]
    fn checked_arithmetic_and_overflow() {
        let a = Quantity::parse_decimal("1.5000").unwrap();
        let b = Quantity::parse_decimal("0.7500").unwrap();
        assert_eq!(a.checked_add(b).unwrap().to_string(), "2.2500");
        assert_eq!(a.checked_sub(b).unwrap().to_string(), "0.7500");
        assert_eq!(
            Quantity::from_scaled(i64::MAX).checked_add(Quantity::from_scaled(1)),
            Err(DomainError::QuantityOverflow)
        );
        assert_eq!(
            Quantity::from_scaled(i64::MIN).checked_neg(),
            Err(DomainError::QuantityOverflow)
        );
    }
}
