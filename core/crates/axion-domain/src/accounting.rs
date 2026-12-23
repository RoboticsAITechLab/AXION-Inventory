//! Pure double-entry accounting, aging, and inventory valuation primitives.
//!
//! All monetary calculations use integer minor units (`i64`) with checked `i128`
//! intermediates. No floating-point arithmetic is used anywhere in this module.

use crate::{DomainError, QUANTITY_SCALE};

/// Milliseconds in one standard 24-hour calendar day.
pub const MS_PER_DAY: i64 = 86_400_000;

/// Top-level classification for a Chart of Accounts entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountType {
    /// Resources owned by the business (normal debit balance).
    Asset,
    /// Obligations owed to external parties (normal credit balance).
    Liability,
    /// Owner capital and retained earnings (normal credit balance).
    Equity,
    /// Income earned from business operations (normal credit balance).
    Revenue,
    /// Costs incurred in business operations (normal debit balance).
    Expense,
}

impl AccountType {
    /// Returns the canonical uppercase SQL representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Asset => "ASSET",
            Self::Liability => "LIABILITY",
            Self::Equity => "EQUITY",
            Self::Revenue => "REVENUE",
            Self::Expense => "EXPENSE",
        }
    }

    /// Parses an uppercase or mixed-case account type code.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value.trim().to_ascii_uppercase().as_str() {
            "ASSET" => Ok(Self::Asset),
            "LIABILITY" => Ok(Self::Liability),
            "EQUITY" => Ok(Self::Equity),
            "REVENUE" => Ok(Self::Revenue),
            "EXPENSE" => Ok(Self::Expense),
            other => Err(DomainError::Validation {
                field: "account_type",
                message: format!("unsupported account type: {other}"),
            }),
        }
    }

    /// Returns the normal balance side (`"DEBIT"` or `"CREDIT"`).
    pub const fn normal_balance(self) -> &'static str {
        match self {
            Self::Asset | Self::Expense => "DEBIT",
            Self::Liability | Self::Equity | Self::Revenue => "CREDIT",
        }
    }
}

/// Minimal line amount pair used to validate double-entry balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalLineAmount {
    /// Debit amount in minor currency units (must be >= 0).
    pub debit_minor: i64,
    /// Credit amount in minor currency units (must be >= 0).
    pub credit_minor: i64,
}

/// Validates that a journal entry is strictly balanced and ready to post.
///
/// Enforces:
/// - At least two lines.
/// - No negative amounts.
/// - Each line has either a positive debit or a positive credit (never both or neither).
/// - Total debits equal total credits exactly using `i128` accumulation.
///
/// Returns the balanced entry total (in minor currency units).
pub fn validate_balanced_journal(lines: &[JournalLineAmount]) -> Result<i64, DomainError> {
    if lines.len() < 2 {
        return Err(DomainError::Validation {
            field: "lines",
            message: "a journal entry requires at least two lines".to_string(),
        });
    }

    let mut total_debit: i128 = 0;
    let mut total_credit: i128 = 0;

    for (idx, line) in lines.iter().enumerate() {
        if line.debit_minor < 0 || line.credit_minor < 0 {
            return Err(DomainError::Validation {
                field: "lines",
                message: format!("line {} contains a negative amount", idx + 1),
            });
        }
        let has_debit = line.debit_minor > 0;
        let has_credit = line.credit_minor > 0;
        if has_debit == has_credit {
            return Err(DomainError::Validation {
                field: "lines",
                message: format!(
                    "line {} must have either a positive debit or a positive credit",
                    idx + 1
                ),
            });
        }
        total_debit = total_debit
            .checked_add(i128::from(line.debit_minor))
            .ok_or(DomainError::MoneyOverflow)?;
        total_credit = total_credit
            .checked_add(i128::from(line.credit_minor))
            .ok_or(DomainError::MoneyOverflow)?;
    }

    if total_debit != total_credit {
        return Err(DomainError::Validation {
            field: "lines",
            message: format!(
                "journal entry is unbalanced: debits ({total_debit}) != credits ({total_credit})"
            ),
        });
    }

    i64::try_from(total_debit).map_err(|_| DomainError::MoneyOverflow)
}

/// Standard AR/AP aging bucket based on overdue days past invoice due date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgingBucket {
    /// Not yet due.
    Current,
    /// 1 to 30 days overdue.
    Days1To30,
    /// 31 to 60 days overdue.
    Days31To60,
    /// 61 to 90 days overdue.
    Days61To90,
    /// More than 90 days overdue.
    Over90,
}

impl AgingBucket {
    /// Returns the human-readable bucket label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Current => "Current",
            Self::Days1To30 => "1-30 Days",
            Self::Days31To60 => "31-60 Days",
            Self::Days61To90 => "61-90 Days",
            Self::Over90 => "90+ Days",
        }
    }
}

/// Classifies an invoice's aging bucket relative to `as_of_ms`.
pub fn classify_aging_bucket(due_date_ms: Option<i64>, as_of_ms: i64) -> (AgingBucket, i64) {
    let Some(due) = due_date_ms else {
        return (AgingBucket::Current, 0);
    };
    if as_of_ms <= due {
        return (AgingBucket::Current, 0);
    }
    let overdue_days = as_of_ms.saturating_sub(due) / MS_PER_DAY;
    let bucket = match overdue_days {
        0 => AgingBucket::Current,
        1..=30 => AgingBucket::Days1To30,
        31..=60 => AgingBucket::Days31To60,
        61..=90 => AgingBucket::Days61To90,
        _ => AgingBucket::Over90,
    };
    (bucket, overdue_days)
}

/// Remaining cost layer for FIFO or Weighted Average Cost calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValuationLayer {
    /// Remaining quantity scaled by `QUANTITY_SCALE` (10,000).
    pub qty_remaining_scaled: i64,
    /// Unit cost per 1.0000 quantity in minor currency units.
    pub unit_cost_minor: i64,
}

/// Computes exact FIFO Cost of Goods Sold (COGS) and layer consumption plan.
///
/// Uses `i128` intermediates with round-half-away-from-zero when converting
/// scaled quantities (`qty_scaled * unit_cost_minor / QUANTITY_SCALE`).
///
/// Returns `(total_cogs_minor, Vec<(layer_index, consumed_scaled)>)`.
pub fn calculate_fifo_cogs(
    layers: &[ValuationLayer],
    qty_to_issue_scaled: i64,
) -> Result<(i64, Vec<(usize, i64)>), DomainError> {
    if qty_to_issue_scaled <= 0 {
        return Err(DomainError::Validation {
            field: "quantity",
            message: "issue quantity must be positive".to_string(),
        });
    }

    let mut remaining = qty_to_issue_scaled;
    let mut total_cogs: i128 = 0;
    let mut consumptions = Vec::new();
    let scale = i128::from(QUANTITY_SCALE);

    for (idx, layer) in layers.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        if layer.qty_remaining_scaled <= 0 {
            continue;
        }
        let take = remaining.min(layer.qty_remaining_scaled);
        let cost_num = i128::from(take)
            .checked_mul(i128::from(layer.unit_cost_minor))
            .ok_or(DomainError::MoneyOverflow)?;
        let line_cost = (cost_num + (scale / 2)) / scale;
        total_cogs = total_cogs
            .checked_add(line_cost)
            .ok_or(DomainError::MoneyOverflow)?;
        consumptions.push((idx, take));
        remaining -= take;
    }

    if remaining > 0 {
        return Err(DomainError::Validation {
            field: "quantity",
            message: format!("insufficient valuation layers to cover {qty_to_issue_scaled} units"),
        });
    }

    let cogs_i64 = i64::try_from(total_cogs).map_err(|_| DomainError::MoneyOverflow)?;
    Ok((cogs_i64, consumptions))
}

/// Computes the Weighted Average Unit Cost (minor units per 1.0000 quantity)
/// across all positive remaining valuation layers.
pub fn calculate_weighted_average_unit_cost(layers: &[ValuationLayer]) -> Result<i64, DomainError> {
    let mut total_qty: i128 = 0;
    let mut total_value: i128 = 0;

    for layer in layers {
        if layer.qty_remaining_scaled <= 0 {
            continue;
        }
        let qty = i128::from(layer.qty_remaining_scaled);
        total_qty = total_qty
            .checked_add(qty)
            .ok_or(DomainError::MoneyOverflow)?;
        let layer_value = qty
            .checked_mul(i128::from(layer.unit_cost_minor))
            .ok_or(DomainError::MoneyOverflow)?;
        total_value = total_value
            .checked_add(layer_value)
            .ok_or(DomainError::MoneyOverflow)?;
    }

    if total_qty == 0 {
        return Ok(0);
    }

    let wac = (total_value + (total_qty / 2)) / total_qty;
    i64::try_from(wac).map_err(|_| DomainError::MoneyOverflow)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn balanced_journal_succeeds_and_unbalanced_fails() {
        let balanced = [
            JournalLineAmount {
                debit_minor: 15_000,
                credit_minor: 0,
            },
            JournalLineAmount {
                debit_minor: 0,
                credit_minor: 10_000,
            },
            JournalLineAmount {
                debit_minor: 0,
                credit_minor: 5_000,
            },
        ];
        assert_eq!(validate_balanced_journal(&balanced).unwrap(), 15_000);

        let unbalanced = [
            JournalLineAmount {
                debit_minor: 15_000,
                credit_minor: 0,
            },
            JournalLineAmount {
                debit_minor: 0,
                credit_minor: 14_999,
            },
        ];
        assert!(validate_balanced_journal(&unbalanced).is_err());

        let single = [JournalLineAmount {
            debit_minor: 100,
            credit_minor: 0,
        }];
        assert!(validate_balanced_journal(&single).is_err());
    }

    #[test]
    fn aging_buckets_classify_accurately() {
        let as_of = 100 * MS_PER_DAY;
        assert_eq!(
            classify_aging_bucket(Some(as_of + MS_PER_DAY), as_of).0,
            AgingBucket::Current
        );
        assert_eq!(
            classify_aging_bucket(Some(as_of - 15 * MS_PER_DAY), as_of).0,
            AgingBucket::Days1To30
        );
        assert_eq!(
            classify_aging_bucket(Some(as_of - 45 * MS_PER_DAY), as_of).0,
            AgingBucket::Days31To60
        );
        assert_eq!(
            classify_aging_bucket(Some(as_of - 75 * MS_PER_DAY), as_of).0,
            AgingBucket::Days61To90
        );
        assert_eq!(
            classify_aging_bucket(Some(as_of - 120 * MS_PER_DAY), as_of).0,
            AgingBucket::Over90
        );
    }

    #[test]
    fn fifo_and_wac_valuation_match_exact_integer_math() {
        let layers = [
            ValuationLayer {
                qty_remaining_scaled: 10 * QUANTITY_SCALE,
                unit_cost_minor: 1_000, // 10.00
            },
            ValuationLayer {
                qty_remaining_scaled: 10 * QUANTITY_SCALE,
                unit_cost_minor: 2_000, // 20.00
            },
        ];

        let (cogs, plan) = calculate_fifo_cogs(&layers, 12 * QUANTITY_SCALE).unwrap();
        // 10 * 1000 + 2 * 2000 = 14000
        assert_eq!(cogs, 14_000);
        assert_eq!(
            plan,
            vec![(0, 10 * QUANTITY_SCALE), (1, 2 * QUANTITY_SCALE)]
        );

        let wac = calculate_weighted_average_unit_cost(&layers).unwrap();
        assert_eq!(wac, 1_500);
    }
}
