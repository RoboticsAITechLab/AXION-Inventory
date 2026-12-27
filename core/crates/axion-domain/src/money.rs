//! Exact integer monetary representation and checked arithmetic.
//!
//! Monetary amounts are NEVER stored or computed using floating-point types.
//! All values are stored as signed 64-bit integers in the currency's minor unit
//! (e.g., INR ₹100.50 = `10050` paise, USD $19.99 = `1999` cents, JPY ¥500 = `500`,
//! KWD 1.250 = `1250` fils).

use crate::DomainError;
use std::fmt;

/// Explicit rounding policy for division and ratio calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoundingMode {
    /// Round half to nearest even integer (banker's rounding).
    HalfEven,
    /// Round half away from zero.
    HalfAwayFromZero,
}

/// ISO 4217 currency code paired with its minor-unit decimal exponent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Currency {
    code: [u8; 3],
    minor_unit_exponent: u8,
}

impl Currency {
    /// Indian Rupee (INR, 2 decimal places — paise).
    pub const INR: Self = Self {
        code: *b"INR",
        minor_unit_exponent: 2,
    };

    /// United States Dollar (USD, 2 decimal places — cents).
    pub const USD: Self = Self {
        code: *b"USD",
        minor_unit_exponent: 2,
    };

    /// Canadian Dollar (CAD, 2 decimal places — cents).
    pub const CAD: Self = Self {
        code: *b"CAD",
        minor_unit_exponent: 2,
    };

    /// Euro (EUR, 2 decimal places — cents).
    pub const EUR: Self = Self {
        code: *b"EUR",
        minor_unit_exponent: 2,
    };

    /// British Pound Sterling (GBP, 2 decimal places — pence).
    pub const GBP: Self = Self {
        code: *b"GBP",
        minor_unit_exponent: 2,
    };

    /// Japanese Yen (JPY, 0 decimal places).
    pub const JPY: Self = Self {
        code: *b"JPY",
        minor_unit_exponent: 0,
    };

    /// Kuwaiti Dinar (KWD, 3 decimal places — fils).
    pub const KWD: Self = Self {
        code: *b"KWD",
        minor_unit_exponent: 3,
    };

    /// Looks up a currency from an uppercase 3-letter ISO 4217 code.
    pub fn from_code(code: &str) -> Result<Self, DomainError> {
        let upper = code.trim().to_ascii_uppercase();
        if upper.len() != 3 || !upper.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(DomainError::InvalidCurrencyCode(code.to_owned()));
        }
        let exponent = match upper.as_str() {
            "JPY" | "KRW" | "VND" | "CLP" => 0,
            "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
            _ => 2,
        };
        let bytes = upper.as_bytes();
        Ok(Self {
            code: [bytes[0], bytes[1], bytes[2]],
            minor_unit_exponent: exponent,
        })
    }

    /// Returns the 3-letter ISO 4217 currency code.
    pub fn code(&self) -> &str {
        // Guaranteed ASCII uppercase by constructors.
        std::str::from_utf8(&self.code).unwrap_or("UNK")
    }

    /// Returns the number of decimal digits in the minor unit (e.g., 0, 2, or 3).
    pub const fn minor_unit_exponent(&self) -> u8 {
        self.minor_unit_exponent
    }

    /// Returns the standard display symbol for supported primary currencies.
    pub fn symbol(&self) -> &'static str {
        match self.code() {
            "USD" => "$",
            "CAD" => "CA$",
            "EUR" => "€",
            "GBP" => "£",
            "INR" => "₹",
            "AUD" => "A$",
            "NZD" => "NZ$",
            "SGD" => "S$",
            "HKD" => "HK$",
            "MXN" => "MX$",
            "CHF" => "CHF",
            "JPY" | "CNY" => "¥",
            "KRW" => "₩",
            "BRL" => "R$",
            "ZAR" => "R",
            "TRY" => "₺",
            "PLN" => "zł",
            "SEK" | "NOK" | "DKK" => "kr",
            "THB" => "฿",
            "MYR" => "RM",
            "PHP" => "₱",
            "IDR" => "Rp",
            "VND" => "₫",
            _ => "",
        }
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// Signed 64-bit monetary value in minor currency units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    amount_minor: i64,
    currency: Currency,
}

impl Money {
    /// Constructs a `Money` value from minor currency units.
    pub const fn from_minor(amount_minor: i64, currency: Currency) -> Self {
        Self {
            amount_minor,
            currency,
        }
    }

    /// Returns a zero amount in the given currency.
    pub const fn zero(currency: Currency) -> Self {
        Self::from_minor(0, currency)
    }

    /// Returns the underlying signed 64-bit minor unit amount.
    pub const fn amount_minor(&self) -> i64 {
        self.amount_minor
    }

    /// Returns the currency metadata.
    pub const fn currency(&self) -> Currency {
        self.currency
    }

    fn ensure_same_currency(self, other: Self) -> Result<(), DomainError> {
        if self.currency != other.currency {
            return Err(DomainError::CurrencyMismatch {
                expected: self.currency.code().to_owned(),
                actual: other.currency.code().to_owned(),
            });
        }
        Ok(())
    }

    /// Checked addition requiring matching currencies.
    pub fn checked_add(self, rhs: Self) -> Result<Self, DomainError> {
        self.ensure_same_currency(rhs)?;
        let amount = self
            .amount_minor
            .checked_add(rhs.amount_minor)
            .ok_or(DomainError::MoneyOverflow)?;
        Ok(Self::from_minor(amount, self.currency))
    }

    /// Checked subtraction requiring matching currencies.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, DomainError> {
        self.ensure_same_currency(rhs)?;
        let amount = self
            .amount_minor
            .checked_sub(rhs.amount_minor)
            .ok_or(DomainError::MoneyOverflow)?;
        Ok(Self::from_minor(amount, self.currency))
    }

    /// Checked multiplication by an integer scalar.
    pub fn checked_mul_i64(self, factor: i64) -> Result<Self, DomainError> {
        let amount = self
            .amount_minor
            .checked_mul(factor)
            .ok_or(DomainError::MoneyOverflow)?;
        Ok(Self::from_minor(amount, self.currency))
    }

    /// Multiplies by a rational number `numerator / denominator` using `i128`
    /// intermediates and an explicit rounding mode.
    pub fn checked_mul_ratio(
        self,
        numerator: i64,
        denominator: i64,
        rounding: RoundingMode,
    ) -> Result<Self, DomainError> {
        if denominator == 0 {
            return Err(DomainError::DivisionByZero);
        }
        let product = i128::from(self.amount_minor)
            .checked_mul(i128::from(numerator))
            .ok_or(DomainError::MoneyOverflow)?;
        let rounded = div_round_i128(product, i128::from(denominator), rounding)?;
        let amount = i64::try_from(rounded).map_err(|_| DomainError::MoneyOverflow)?;
        Ok(Self::from_minor(amount, self.currency))
    }

    /// Checked division by an integer scalar with an explicit rounding mode.
    pub fn checked_div_i64(
        self,
        divisor: i64,
        rounding: RoundingMode,
    ) -> Result<Self, DomainError> {
        self.checked_mul_ratio(1, divisor, rounding)
    }

    /// Calculates tax or discount from integer basis points (`100 bps = 1.00%`).
    pub fn apply_bps(self, bps: i64, rounding: RoundingMode) -> Result<Self, DomainError> {
        self.checked_mul_ratio(bps, 10_000, rounding)
    }
}

/// Exact integer division with explicit rounding using `i128` intermediates.
pub(crate) fn div_round_i128(
    numerator: i128,
    denominator: i128,
    mode: RoundingMode,
) -> Result<i128, DomainError> {
    if denominator == 0 {
        return Err(DomainError::DivisionByZero);
    }
    let negative = (numerator < 0) ^ (denominator < 0);
    let abs_num = numerator.unsigned_abs();
    let abs_den = denominator.unsigned_abs();

    let mut quotient = abs_num / abs_den;
    let remainder = abs_num % abs_den;

    let doubled_rem = remainder.checked_mul(2).ok_or(DomainError::MoneyOverflow)?;
    let should_round_up = match mode {
        RoundingMode::HalfAwayFromZero => doubled_rem >= abs_den,
        RoundingMode::HalfEven => {
            if doubled_rem > abs_den {
                true
            } else if doubled_rem == abs_den {
                quotient % 2 == 1
            } else {
                false
            }
        }
    };

    if should_round_up {
        quotient = quotient.checked_add(1).ok_or(DomainError::MoneyOverflow)?;
    }

    let signed = i128::try_from(quotient).map_err(|_| DomainError::MoneyOverflow)?;
    Ok(if negative { -signed } else { signed })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn add_and_sub_same_currency() {
        let a = Money::from_minor(10_050, Currency::INR);
        let b = Money::from_minor(2_525, Currency::INR);
        assert_eq!(a.checked_add(b).unwrap().amount_minor(), 12_575);
        assert_eq!(a.checked_sub(b).unwrap().amount_minor(), 7_525);
    }

    #[test]
    fn currency_mismatch_is_rejected() {
        let inr = Money::from_minor(100, Currency::INR);
        let usd = Money::from_minor(100, Currency::USD);
        assert!(matches!(
            inr.checked_add(usd),
            Err(DomainError::CurrencyMismatch { .. })
        ));
    }

    #[test]
    fn overflow_is_caught() {
        let max = Money::from_minor(i64::MAX, Currency::INR);
        let one = Money::from_minor(1, Currency::INR);
        assert_eq!(max.checked_add(one), Err(DomainError::MoneyOverflow));
        assert_eq!(max.checked_mul_i64(2), Err(DomainError::MoneyOverflow));
    }

    #[test]
    fn rounding_modes_handle_half_boundaries() {
        let m = Money::from_minor(5, Currency::INR);
        // 5 / 2 = 2.5 -> HalfEven rounds to 2, HalfAwayFromZero rounds to 3
        assert_eq!(
            m.checked_div_i64(2, RoundingMode::HalfEven)
                .unwrap()
                .amount_minor(),
            2
        );
        assert_eq!(
            m.checked_div_i64(2, RoundingMode::HalfAwayFromZero)
                .unwrap()
                .amount_minor(),
            3
        );
        // 7 / 2 = 3.5 -> HalfEven rounds to 4
        let m7 = Money::from_minor(7, Currency::INR);
        assert_eq!(
            m7.checked_div_i64(2, RoundingMode::HalfEven)
                .unwrap()
                .amount_minor(),
            4
        );
    }

    #[test]
    fn negative_rounding_and_division_by_zero() {
        let neg = Money::from_minor(-5, Currency::USD);
        assert_eq!(
            neg.checked_div_i64(2, RoundingMode::HalfAwayFromZero)
                .unwrap()
                .amount_minor(),
            -3
        );
        assert_eq!(
            neg.checked_div_i64(0, RoundingMode::HalfEven),
            Err(DomainError::DivisionByZero)
        );
    }

    #[test]
    fn supports_zero_and_three_decimal_currencies() {
        assert_eq!(Currency::from_code("JPY").unwrap().minor_unit_exponent(), 0);
        assert_eq!(Currency::from_code("KWD").unwrap().minor_unit_exponent(), 3);
        assert_eq!(Currency::from_code("INR").unwrap().minor_unit_exponent(), 2);
        assert!(Currency::from_code("US").is_err());
    }

    #[test]
    fn applies_tax_bps_precisely() {
        let net = Money::from_minor(10_000, Currency::INR); // ₹100.00
        let tax = net.apply_bps(1_800, RoundingMode::HalfEven).unwrap(); // 18%
        assert_eq!(tax.amount_minor(), 1_800); // ₹18.00
    }
}
