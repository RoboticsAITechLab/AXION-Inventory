//! Phase 6 storage engine: Double-Entry Accounting, Chart of Accounts,
//! General Ledger, Financial Periods, Financial Statements, AR/AP Aging,
//! Cash & Bank, Bank Reconciliation, Expenses, Valuation & BI Analytics.
//!
//! All financial writes execute inside `BEGIN IMMEDIATE` SQLite transactions.
//! Posted journal entries are immutable at the SQLite trigger level.

use crate::{Database, StorageError};
use axion_domain::accounting::{
    AccountType, AgingBucket, JournalLineAmount, ValuationLayer,
    calculate_weighted_average_unit_cost, classify_aging_bucket, validate_balanced_journal,
};
use axion_domain::commerce::format_document_number;
use axion_domain::{EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, Transaction, params};

fn read_id(bytes: Vec<u8>) -> Result<EntityId, rusqlite::Error> {
    EntityId::from_slice(&bytes).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Blob,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })
}

fn next_doc_number(
    tx: &Transaction<'_>,
    business_id: EntityId,
    doc_type: &str,
    default_prefix: &str,
) -> Result<String, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    tx.execute(
        "INSERT OR IGNORE INTO document_sequences (business_id, doc_type, prefix, next_number, padding, updated_at)
         VALUES (?1, ?2, ?3, 1, 5, ?4)",
        params![business_id.as_bytes().as_slice(), doc_type, default_prefix, now],
    )?;
    let (prefix, seq, padding): (String, i64, u32) = tx.query_row(
        "SELECT prefix, next_number, padding FROM document_sequences WHERE business_id = ?1 AND doc_type = ?2",
        params![business_id.as_bytes().as_slice(), doc_type],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    tx.execute(
        "UPDATE document_sequences SET next_number = next_number + 1, updated_at = ?3
         WHERE business_id = ?1 AND doc_type = ?2",
        params![business_id.as_bytes().as_slice(), doc_type, now],
    )?;
    Ok(format_document_number(&prefix, seq, padding))
}

fn check_period_allows_posting(
    tx: &Transaction<'_>,
    business_id: EntityId,
    entry_date_ms: i64,
) -> Result<Option<EntityId>, StorageError> {
    let row: Option<(Vec<u8>, String, String)> = tx
        .query_row(
            "SELECT id, name, status FROM accounting_periods
             WHERE business_id = ?1 AND start_date_ms <= ?2 AND end_date_ms >= ?2
             ORDER BY start_date_ms DESC LIMIT 1",
            params![business_id.as_bytes().as_slice(), entry_date_ms],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;

    match row {
        Some((id_bytes, name, status)) => {
            if status == "CLOSED" || status == "LOCKED" {
                return Err(StorageError::Conflict(format!(
                    "accounting period '{name}' is {status}; posting is blocked"
                )));
            }
            let pid = EntityId::from_slice(&id_bytes)?;
            Ok(Some(pid))
        }
        None => Ok(None),
    }
}

/// Chart of Accounts record.
#[derive(Debug, Clone)]
pub struct AccountRecord {
    /// Account UUID.
    pub id: String,
    /// Short account code (e.g. `"1000"`).
    pub code: String,
    /// Display name.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Account type (`ASSET`, `LIABILITY`, `EQUITY`, `REVENUE`, `EXPENSE`).
    pub account_type: String,
    /// Normal balance side (`DEBIT` or `CREDIT`).
    pub normal_balance: String,
    /// Optional parent account UUID.
    pub parent_id: Option<String>,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Opening balance in minor currency units.
    pub opening_balance_minor: i64,
    /// Whether this is a system-seeded default account.
    pub is_system: bool,
    /// Whether this account is active.
    pub is_active: bool,
}

/// Accounting / Financial period record.
#[derive(Debug, Clone)]
pub struct AccountingPeriodRecord {
    /// Period UUID.
    pub id: String,
    /// Human-readable name (e.g. `"FY 2026-27"`).
    pub name: String,
    /// Inclusive start UTC epoch milliseconds.
    pub start_date_ms: i64,
    /// Inclusive end UTC epoch milliseconds.
    pub end_date_ms: i64,
    /// Status (`OPEN`, `CLOSED`, `LOCKED`).
    pub status: String,
}

/// Input line for creating and posting a journal entry.
#[derive(Debug, Clone)]
pub struct JournalLineInput {
    /// Target account UUID string.
    pub account_id: String,
    /// Debit amount in minor units.
    pub debit_minor: i64,
    /// Credit amount in minor units.
    pub credit_minor: i64,
    /// Optional line memo.
    pub memo: Option<String>,
}

/// Summary header for a journal entry.
#[derive(Debug, Clone)]
pub struct JournalEntrySummary {
    /// Entry UUID.
    pub id: String,
    /// Document number (e.g. `"JE-00001"`).
    pub doc_number: String,
    /// Entry date UTC epoch ms.
    pub entry_date_ms: i64,
    /// Status (`DRAFT` or `POSTED`).
    pub status: String,
    /// Source document type (e.g. `"MANUAL"`, `"EXPENSE"`, `"TRANSFER"`, `"REVERSAL"`).
    pub source_type: String,
    /// Optional source document reference.
    pub source_id: Option<String>,
    /// Description.
    pub description: String,
    /// Balanced total debit/credit in minor units.
    pub total_minor: i64,
    /// Optional reversal target UUID.
    pub reverses_entry_id: Option<String>,
}

/// Detailed journal line returned to callers.
#[derive(Debug, Clone)]
pub struct JournalLineDetail {
    /// Line UUID.
    pub id: String,
    /// Account UUID.
    pub account_id: String,
    /// Account code.
    pub account_code: String,
    /// Account name.
    pub account_name: String,
    /// Debit amount in minor units.
    pub debit_minor: i64,
    /// Credit amount in minor units.
    pub credit_minor: i64,
    /// Optional memo.
    pub memo: Option<String>,
}

/// General Ledger row with running balance.
#[derive(Debug, Clone)]
pub struct GeneralLedgerRow {
    /// Journal entry UUID.
    pub entry_id: String,
    /// Journal document number.
    pub doc_number: String,
    /// Entry date UTC epoch ms.
    pub entry_date_ms: i64,
    /// Source document type.
    pub source_type: String,
    /// Description or memo.
    pub description: String,
    /// Debit in minor units.
    pub debit_minor: i64,
    /// Credit in minor units.
    pub credit_minor: i64,
    /// Running balance after this line (in normal-balance sign).
    pub running_balance_minor: i64,
}

/// General Ledger response for a single account.
#[derive(Debug, Clone)]
pub struct GeneralLedgerReport {
    /// Account UUID.
    pub account_id: String,
    /// Account code.
    pub account_code: String,
    /// Account name.
    pub account_name: String,
    /// Account type.
    pub account_type: String,
    /// Opening balance before the requested range.
    pub opening_balance_minor: i64,
    /// Closing balance at the end of the requested range.
    pub closing_balance_minor: i64,
    /// Posted ledger rows.
    pub rows: Vec<GeneralLedgerRow>,
}

/// One row of a Trial Balance.
#[derive(Debug, Clone)]
pub struct TrialBalanceRow {
    /// Account UUID.
    pub account_id: String,
    /// Account code.
    pub account_code: String,
    /// Account name.
    pub account_name: String,
    /// Account type.
    pub account_type: String,
    /// Net debit balance (>= 0).
    pub debit_minor: i64,
    /// Net credit balance (>= 0).
    pub credit_minor: i64,
}

/// Trial Balance report.
#[derive(Debug, Clone)]
pub struct TrialBalanceReport {
    /// Account rows with non-zero balances.
    pub rows: Vec<TrialBalanceRow>,
    /// Total debits across all accounts.
    pub total_debit_minor: i64,
    /// Total credits across all accounts.
    pub total_credit_minor: i64,
    /// Whether debits equal credits exactly.
    pub is_balanced: bool,
}

/// Line item in Profit & Loss or Balance Sheet.
#[derive(Debug, Clone)]
pub struct StatementLine {
    /// Account code.
    pub account_code: String,
    /// Account name.
    pub account_name: String,
    /// Amount in minor currency units.
    pub amount_minor: i64,
}

/// Profit and Loss Statement.
#[derive(Debug, Clone)]
pub struct ProfitAndLossReport {
    /// Revenue accounts.
    pub revenue_lines: Vec<StatementLine>,
    /// Expense accounts (including COGS).
    pub expense_lines: Vec<StatementLine>,
    /// Total revenue.
    pub total_revenue_minor: i64,
    /// Total expenses.
    pub total_expense_minor: i64,
    /// Net profit (or negative loss).
    pub net_profit_minor: i64,
}

/// Balance Sheet Statement.
#[derive(Debug, Clone)]
pub struct BalanceSheetReport {
    /// Asset accounts.
    pub asset_lines: Vec<StatementLine>,
    /// Liability accounts.
    pub liability_lines: Vec<StatementLine>,
    /// Equity accounts (plus current-period net earnings).
    pub equity_lines: Vec<StatementLine>,
    /// Total assets.
    pub total_assets_minor: i64,
    /// Total liabilities.
    pub total_liabilities_minor: i64,
    /// Total equity (including net earnings).
    pub total_equity_minor: i64,
    /// Whether Assets == Liabilities + Equity exactly.
    pub is_balanced: bool,
}

/// Cash flow summary across Cash and Bank accounts.
#[derive(Debug, Clone)]
pub struct CashFlowReport {
    /// Total cash/bank inflows (debits) in range.
    pub total_inflow_minor: i64,
    /// Total cash/bank outflows (credits) in range.
    pub total_outflow_minor: i64,
    /// Net cash movement (inflows - outflows).
    pub net_cash_movement_minor: i64,
}

/// One invoice row in an AR or AP aging report.
#[derive(Debug, Clone)]
pub struct AgingInvoiceRow {
    /// Invoice document number.
    pub doc_number: String,
    /// Customer or supplier name.
    pub party_name: String,
    /// Due date UTC epoch ms (if specified).
    pub due_date_ms: Option<i64>,
    /// Days overdue.
    pub overdue_days: i64,
    /// Bucket label (`Current`, `1-30 Days`, `31-60 Days`, `61-90 Days`, `90+ Days`).
    pub bucket: String,
    /// Outstanding balance in minor units.
    pub outstanding_minor: i64,
}

/// Aggregated AR or AP aging report.
#[derive(Debug, Clone)]
pub struct AgingReport {
    /// Current (not overdue) total.
    pub current_minor: i64,
    /// 1–30 days overdue total.
    pub days_1_30_minor: i64,
    /// 31–60 days overdue total.
    pub days_31_60_minor: i64,
    /// 61–90 days overdue total.
    pub days_61_90_minor: i64,
    /// Over 90 days overdue total.
    pub over_90_minor: i64,
    /// Total outstanding balance.
    pub total_outstanding_minor: i64,
    /// Underlying invoice rows.
    pub rows: Vec<AgingInvoiceRow>,
}

/// Cash or Bank account view.
#[derive(Debug, Clone)]
pub struct BankAccountView {
    /// Bank account row UUID.
    pub id: String,
    /// Linked GL account UUID.
    pub account_id: String,
    /// Linked GL account code.
    pub account_code: String,
    /// `CASH` or `BANK`.
    pub account_kind: String,
    /// Display name.
    pub display_name: String,
    /// Optional bank institution name.
    pub bank_name: Option<String>,
    /// Optional masked account number.
    pub account_mask: Option<String>,
    /// Current posted GL balance in minor units.
    pub current_balance_minor: i64,
}

/// Imported bank statement line for reconciliation.
#[derive(Debug, Clone)]
pub struct BankStatementLineView {
    /// Statement line UUID.
    pub id: String,
    /// Transaction date UTC epoch ms.
    pub tx_date_ms: i64,
    /// Statement description.
    pub description: String,
    /// Signed amount in minor units (+ deposit, - withdrawal).
    pub amount_minor: i64,
    /// Optional external bank reference for duplicate detection.
    pub external_ref: Option<String>,
    /// Match status (`UNMATCHED`, `MATCHED`, `IGNORED`).
    pub match_status: String,
    /// Optional matched journal entry UUID.
    pub matched_journal_entry_id: Option<String>,
}

/// Input line for importing bank statement transactions.
#[derive(Debug, Clone)]
pub struct BankStatementLineInput {
    /// Transaction date UTC epoch ms.
    pub tx_date_ms: i64,
    /// Statement description.
    pub description: String,
    /// Signed amount in minor units.
    pub amount_minor: i64,
    /// Optional external reference for deduplication.
    pub external_ref: Option<String>,
}

/// Expense record returned to callers.
#[derive(Debug, Clone)]
pub struct ExpenseRecord {
    /// Expense UUID.
    pub id: String,
    /// Document number (`EXP-00001`).
    pub doc_number: String,
    /// Description.
    pub description: String,
    /// Expense GL account name.
    pub expense_account_name: String,
    /// Payment account name.
    pub payment_account_name: String,
    /// Base amount in minor units.
    pub amount_minor: i64,
    /// Tax amount in minor units.
    pub tax_minor: i64,
    /// Total amount in minor units.
    pub total_minor: i64,
    /// Expense date UTC epoch ms.
    pub expense_date_ms: i64,
    /// Status (`DRAFT`, `POSTED`, `CANCELLED`).
    pub status: String,
    /// Linked posted journal entry UUID.
    pub journal_entry_id: Option<String>,
}

/// Valuation snapshot per product from FIFO layers.
#[derive(Debug, Clone)]
pub struct ProductValuationRow {
    /// Product UUID.
    pub product_id: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub name: String,
    /// Total remaining layer quantity scaled by 10,000.
    pub qty_remaining_scaled: i64,
    /// Total FIFO inventory value in minor units.
    pub fifo_value_minor: i64,
    /// Weighted Average unit cost in minor units per 1.0000 unit.
    pub wac_unit_cost_minor: i64,
}

/// Individual FIFO valuation cost layer detail for drill-down inspection.
#[derive(Debug, Clone)]
pub struct ValuationLayerDetailRow {
    /// Valuation layer UUID.
    pub layer_id: String,
    /// Product UUID.
    pub product_id: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub name: String,
    /// Source receipt / GRN reference from linked stock movement (or `Unlinked`).
    pub source_ref: String,
    /// Source document type (e.g. `GRN` or `UNLINKED`).
    pub source_type: String,
    /// Receipt timestamp (UTC epoch milliseconds).
    pub received_at_ms: i64,
    /// Original received quantity scaled by 10,000.
    pub qty_received_scaled: i64,
    /// Remaining unconsumed quantity scaled by 10,000.
    pub qty_remaining_scaled: i64,
    /// Original unit cost in minor currency units.
    pub unit_cost_minor: i64,
    /// Exact remaining layer value in minor currency units (half-up rounded).
    pub remaining_value_minor: i64,
    /// ISO 4217 currency code stored on the layer.
    pub currency_code: String,
    /// Actual owning warehouse label (e.g. `MAIN — Main Warehouse`, or `Legacy Unallocated`).
    pub warehouse_scope: String,
}

/// Warehouse-level valuation breakdown computed directly from warehouse-owned FIFO layers.
#[derive(Debug, Clone)]
pub struct WarehouseValuationRow {
    /// Warehouse UUID.
    pub warehouse_id: String,
    /// Warehouse code.
    pub warehouse_code: String,
    /// Warehouse name.
    pub warehouse_name: String,
    /// Total on-hand quantity across products in this warehouse (scaled by 10,000).
    pub total_qty_scaled: i64,
    /// True FIFO valuation from warehouse-owned cost layers.
    pub wac_value_minor: i64,
    /// Count of distinct products with positive stock in this warehouse.
    pub product_count: i64,
    /// Count of products lacking warehouse-owned FIFO valuation layers.
    pub unvalued_product_count: i64,
    /// Explicit basis note (`Warehouse FIFO (layer-owned)`, `Partial Warehouse FIFO`, or `Unavailable`).
    pub valuation_basis: String,
}

/// Real SQLite-backed Executive BI Dashboard metrics.
#[derive(Debug, Clone)]
pub struct BiDashboardSummary {
    /// Total invoiced sales (non-cancelled) in minor units.
    pub total_sales_invoiced_minor: i64,
    /// Total customer receipts outstanding (AR) in minor units.
    pub total_ar_outstanding_minor: i64,
    /// Total supplier bills outstanding (AP) in minor units.
    pub total_ap_outstanding_minor: i64,
    /// Total posted expenses in minor units.
    pub total_expenses_minor: i64,
    /// Total net profit from posted GL journals in minor units.
    pub net_profit_minor: i64,
    /// Total posted cash & bank balance in minor units.
    pub total_cash_bank_minor: i64,
    /// Count of posted journal entries.
    pub posted_journal_count: i64,
    /// Count of open accounting periods.
    pub open_period_count: i64,
    /// Count of unmatched bank statement lines.
    pub unmatched_bank_lines: i64,
}

const DEFAULT_ACCOUNTS: &[(&str, &str, &str, &str)] = &[
    ("1000", "Cash on Hand", "ASSET", "Primary cash drawer"),
    (
        "1010",
        "Primary Bank Account",
        "ASSET",
        "Operating bank account",
    ),
    (
        "1200",
        "Accounts Receivable",
        "ASSET",
        "Amounts owed by customers",
    ),
    ("1300", "Inventory Asset", "ASSET", "Stock held for resale"),
    (
        "1400",
        "Input Tax Receivable",
        "ASSET",
        "Configurable input tax credit",
    ),
    (
        "2000",
        "Accounts Payable",
        "LIABILITY",
        "Amounts owed to suppliers",
    ),
    (
        "2100",
        "Output Tax Payable",
        "LIABILITY",
        "Configurable output tax liability",
    ),
    (
        "3000",
        "Owner Equity",
        "EQUITY",
        "Owner capital contribution",
    ),
    (
        "3100",
        "Retained Earnings",
        "EQUITY",
        "Accumulated earnings",
    ),
    (
        "4000",
        "Sales Revenue",
        "REVENUE",
        "Product and service sales",
    ),
    (
        "4100",
        "Sales Returns & Allowances",
        "REVENUE",
        "Contra revenue for customer returns",
    ),
    (
        "5000",
        "Cost of Goods Sold",
        "EXPENSE",
        "Direct cost of inventory sold",
    ),
    (
        "5100",
        "Operating Expenses",
        "EXPENSE",
        "General business expenses",
    ),
    (
        "5200",
        "Rent & Utilities",
        "EXPENSE",
        "Facility rent, electricity, internet",
    ),
    ("5300", "Salaries & Wages", "EXPENSE", "Staff compensation"),
    (
        "5400",
        "Office & Misc Expenses",
        "EXPENSE",
        "Supplies and miscellaneous costs",
    ),
];

/// Idempotently seeds the standard Chart of Accounts, Cash/Bank links,
/// default expense categories, and configurable tax mappings for a business.
pub fn seed_default_accounts(
    db: &mut Database,
    business_id: EntityId,
    currency_code: &str,
) -> Result<usize, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    let biz = business_id.as_bytes();
    db.with_write_tx(|tx| {
        let mut inserted = 0usize;
        for (code, name, acct_type_str, desc) in DEFAULT_ACCOUNTS {
            let acct_type = AccountType::parse(acct_type_str)?;
            let id = EntityId::new_v7();
            let changed = tx.execute(
                "INSERT OR IGNORE INTO accounts (
                    id, business_id, code, name, description, account_type, normal_balance,
                    currency_code, opening_balance_minor, is_system, is_active, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 1, 1, ?9, ?9)",
                params![
                    id.as_bytes().as_slice(),
                    biz.as_slice(),
                    code,
                    name,
                    desc,
                    acct_type.as_str(),
                    acct_type.normal_balance(),
                    currency_code,
                    now
                ],
            )?;
            inserted += changed;
        }

        // Link default Cash (1000) and Bank (1010)
        for (code, kind, display_name) in [
            ("1000", "CASH", "Cash Drawer"),
            ("1010", "BANK", "Primary Bank"),
        ] {
            let acct_id: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT id FROM accounts WHERE business_id = ?1 AND code = ?2",
                    params![biz.as_slice(), code],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(aid) = acct_id {
                let bid = EntityId::new_v7();
                tx.execute(
                    "INSERT OR IGNORE INTO bank_accounts (
                        id, business_id, account_id, account_kind, display_name, is_active, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)",
                    params![bid.as_bytes().as_slice(), biz.as_slice(), aid, kind, display_name, now],
                )?;
            }
        }

        // Default tax mappings (rates configurable, initialized to 0 bps to avoid hardcoded tax claims)
        let input_tax: Option<Vec<u8>> = tx
            .query_row(
                "SELECT id FROM accounts WHERE business_id = ?1 AND code = '1400'",
                [biz.as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        let output_tax: Option<Vec<u8>> = tx
            .query_row(
                "SELECT id FROM accounts WHERE business_id = ?1 AND code = '2100'",
                [biz.as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        if let (Some(in_id), Some(out_id)) = (input_tax, output_tax) {
            for tax_code in [
                "SALES_TAX",
                "VAT",
                "HST",
                "PST",
                "QST",
                "GST",
                "CGST",
                "SGST",
                "IGST",
            ] {
                let tid = EntityId::new_v7();
                tx.execute(
                    "INSERT OR IGNORE INTO tax_account_mappings (
                        id, business_id, tax_code, rate_bps, input_account_id, output_account_id, is_active, created_at
                    ) VALUES (?1, ?2, ?3, 0, ?4, ?5, 1, ?6)",
                    params![tid.as_bytes().as_slice(), biz.as_slice(), tax_code, in_id, out_id, now],
                )?;
            }
        }

        // Seed an open current calendar-year accounting period if none exists
        let period_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM accounting_periods WHERE business_id = ?1",
            [biz.as_slice()],
            |r| r.get(0),
        )?;
        if period_count == 0 {
            let pid = EntityId::new_v7();
            // Wide open initial period covering 2020-01-01 to 2030-12-31
            let start_ms: i64 = 1_577_836_800_000;
            let end_ms: i64 = 1_924_991_999_999;
            tx.execute(
                "INSERT INTO accounting_periods (
                    id, business_id, name, start_date_ms, end_date_ms, status, created_at, updated_at
                ) VALUES (?1, ?2, 'Default Open Period', ?3, ?4, 'OPEN', ?5, ?5)",
                params![pid.as_bytes().as_slice(), biz.as_slice(), start_ms, end_ms, now],
            )?;
        }

        Ok(inserted)
    })
}

/// Lists all non-deleted accounts for a business ordered by code.
pub fn list_accounts(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<AccountRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, code, name, description, account_type, normal_balance, parent_id,
                currency_code, opening_balance_minor, is_system, is_active
         FROM accounts
         WHERE business_id = ?1 AND deleted_at IS NULL
         ORDER BY code ASC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let id = read_id(r.get(0)?)?.to_string();
        let parent_bytes: Option<Vec<u8>> = r.get(6)?;
        let parent_id = match parent_bytes {
            Some(b) => Some(read_id(b)?.to_string()),
            None => None,
        };
        Ok(AccountRecord {
            id,
            code: r.get(1)?,
            name: r.get(2)?,
            description: r.get(3)?,
            account_type: r.get(4)?,
            normal_balance: r.get(5)?,
            parent_id,
            currency_code: r.get(7)?,
            opening_balance_minor: r.get(8)?,
            is_system: r.get::<_, i64>(9)? != 0,
            is_active: r.get::<_, i64>(10)? != 0,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Creates a new account in the Chart of Accounts.
#[allow(clippy::too_many_arguments)]
pub fn create_account(
    db: &mut Database,
    business_id: EntityId,
    code: &str,
    name: &str,
    account_type_str: &str,
    description: Option<&str>,
    currency_code: &str,
    opening_balance_minor: i64,
) -> Result<AccountRecord, StorageError> {
    let code = code.trim();
    let name = name.trim();
    if code.is_empty() || name.is_empty() {
        return Err(StorageError::Conflict(
            "account code and name are required".to_string(),
        ));
    }
    let acct_type = AccountType::parse(account_type_str)?;
    let now = UtcTimestamp::now().epoch_millis();
    let id = EntityId::new_v7();

    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO accounts (
                id, business_id, code, name, description, account_type, normal_balance,
                currency_code, opening_balance_minor, is_system, is_active, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, 1, ?10, ?10)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                code,
                name,
                description,
                acct_type.as_str(),
                acct_type.normal_balance(),
                currency_code,
                opening_balance_minor,
                now
            ],
        )?;
        Ok(AccountRecord {
            id: id.to_string(),
            code: code.to_string(),
            name: name.to_string(),
            description: description.map(ToOwned::to_owned),
            account_type: acct_type.as_str().to_string(),
            normal_balance: acct_type.normal_balance().to_string(),
            parent_id: None,
            currency_code: currency_code.to_string(),
            opening_balance_minor,
            is_system: false,
            is_active: true,
        })
    })
}

/// Archives an account safely. Blocks archiving if referenced by any posted journal line.
pub fn archive_account(
    db: &mut Database,
    business_id: EntityId,
    account_id: EntityId,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let used: i64 = tx.query_row(
            "SELECT COUNT(*) FROM journal_lines jl
             JOIN journal_entries je ON je.id = jl.entry_id
             WHERE jl.account_id = ?1 AND je.business_id = ?2 AND je.status = 'POSTED'",
            params![
                account_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| r.get(0),
        )?;
        if used > 0 {
            return Err(StorageError::Conflict(
                "account is referenced by posted journal entries and cannot be archived"
                    .to_string(),
            ));
        }
        let changed = tx.execute(
            "UPDATE accounts SET is_active = 0, deleted_at = ?3, updated_at = ?3
             WHERE id = ?1 AND business_id = ?2 AND deleted_at IS NULL",
            params![
                account_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                now
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("account not found".to_string()));
        }
        Ok(())
    })
}

/// Lists accounting periods ordered by start date descending.
pub fn list_accounting_periods(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<AccountingPeriodRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, name, start_date_ms, end_date_ms, status
         FROM accounting_periods WHERE business_id = ?1 ORDER BY start_date_ms DESC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(AccountingPeriodRecord {
            id: read_id(r.get(0)?)?.to_string(),
            name: r.get(1)?,
            start_date_ms: r.get(2)?,
            end_date_ms: r.get(3)?,
            status: r.get(4)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Creates an open accounting period.
pub fn create_accounting_period(
    db: &mut Database,
    business_id: EntityId,
    name: &str,
    start_date_ms: i64,
    end_date_ms: i64,
) -> Result<AccountingPeriodRecord, StorageError> {
    if end_date_ms < start_date_ms {
        return Err(StorageError::Conflict(
            "period end date must be on or after start date".to_string(),
        ));
    }
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO accounting_periods (
                id, business_id, name, start_date_ms, end_date_ms, status, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, 'OPEN', ?6, ?6)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                name.trim(),
                start_date_ms,
                end_date_ms,
                now
            ],
        )?;
        Ok(AccountingPeriodRecord {
            id: id.to_string(),
            name: name.trim().to_string(),
            start_date_ms,
            end_date_ms,
            status: "OPEN".to_string(),
        })
    })
}

/// Updates an accounting period status (`OPEN`, `CLOSED`, `LOCKED`).
pub fn set_accounting_period_status(
    db: &mut Database,
    business_id: EntityId,
    period_id: EntityId,
    status: &str,
) -> Result<(), StorageError> {
    let status = status.trim().to_ascii_uppercase();
    if !matches!(status.as_str(), "OPEN" | "CLOSED" | "LOCKED") {
        return Err(StorageError::Conflict(format!(
            "invalid period status: {status}"
        )));
    }
    let now = UtcTimestamp::now().epoch_millis();
    let closed_at: Option<i64> = if status == "OPEN" { None } else { Some(now) };
    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "UPDATE accounting_periods SET status = ?3, closed_at = ?4, updated_at = ?5
             WHERE id = ?1 AND business_id = ?2",
            params![
                period_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                status,
                closed_at,
                now
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(
                "accounting period not found".to_string(),
            ));
        }
        Ok(())
    })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn post_journal_in_tx(
    tx: &Transaction<'_>,
    business_id: EntityId,
    entry_date_ms: i64,
    description: &str,
    source_type: &str,
    source_id: Option<&str>,
    reverses_entry_id: Option<EntityId>,
    idempotency_key: Option<&str>,
    lines: &[JournalLineInput],
) -> Result<JournalEntrySummary, StorageError> {
    // Check idempotency first
    if let Some(key) = idempotency_key
        && !key.trim().is_empty()
    {
        let existing: Option<(Vec<u8>, String, i64, String, String, Option<String>, String)> = tx
            .query_row(
                "SELECT id, doc_number, entry_date_ms, status, source_type, source_id, description
                 FROM journal_entries WHERE business_id = ?1 AND idempotency_key = ?2",
                params![business_id.as_bytes().as_slice(), key.trim()],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .optional()?;
        if let Some((id_b, doc_no, dt, st, src_t, src_i, desc)) = existing {
            let eid = EntityId::from_slice(&id_b)?;
            let total: i64 = tx.query_row(
                "SELECT COALESCE(SUM(debit_minor), 0) FROM journal_lines WHERE entry_id = ?1",
                [id_b.as_slice()],
                |r| r.get(0),
            )?;
            return Ok(JournalEntrySummary {
                id: eid.to_string(),
                doc_number: doc_no,
                entry_date_ms: dt,
                status: st,
                source_type: src_t,
                source_id: src_i,
                description: desc,
                total_minor: total,
                reverses_entry_id: reverses_entry_id.map(|x| x.to_string()),
            });
        }
    }

    let desc = description.trim();
    if desc.is_empty() {
        return Err(StorageError::Conflict(
            "journal description is required".to_string(),
        ));
    }

    let amounts: Vec<JournalLineAmount> = lines
        .iter()
        .map(|l| JournalLineAmount {
            debit_minor: l.debit_minor,
            credit_minor: l.credit_minor,
        })
        .collect();
    let total_minor = validate_balanced_journal(&amounts)?;
    let period_id = check_period_allows_posting(tx, business_id, entry_date_ms)?;
    let doc_number = next_doc_number(tx, business_id, "JOURNAL", "JE")?;
    let entry_id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();

    // Insert as DRAFT so trigger allows adding lines, then transition to POSTED atomically.
    tx.execute(
        "INSERT INTO journal_entries (
            id, business_id, period_id, doc_number, entry_date_ms, status,
            source_type, source_id, reverses_entry_id, idempotency_key, description, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, 'DRAFT', ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            entry_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice(),
            period_id.map(|p| p.as_bytes().to_vec()),
            doc_number,
            entry_date_ms,
            source_type,
            source_id,
            reverses_entry_id.map(|r| r.as_bytes().to_vec()),
            idempotency_key.map(str::trim).filter(|s| !s.is_empty()),
            desc,
            now
        ],
    )?;

    for line in lines {
        let acct_id = EntityId::parse_str(&line.account_id)?;
        let line_id = EntityId::new_v7();
        tx.execute(
            "INSERT INTO journal_lines (id, entry_id, account_id, debit_minor, credit_minor, memo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                line_id.as_bytes().as_slice(),
                entry_id.as_bytes().as_slice(),
                acct_id.as_bytes().as_slice(),
                line.debit_minor,
                line.credit_minor,
                line.memo.as_deref()
            ],
        )?;
    }

    tx.execute(
        "UPDATE journal_entries SET status = 'POSTED', posted_at = ?2 WHERE id = ?1",
        params![entry_id.as_bytes().as_slice(), now],
    )?;

    Ok(JournalEntrySummary {
        id: entry_id.to_string(),
        doc_number,
        entry_date_ms,
        status: "POSTED".to_string(),
        source_type: source_type.to_string(),
        source_id: source_id.map(ToOwned::to_owned),
        description: desc.to_string(),
        total_minor,
        reverses_entry_id: reverses_entry_id.map(|x| x.to_string()),
    })
}

/// Validates and atomically posts a balanced double-entry journal entry.
#[allow(clippy::too_many_arguments)]
pub fn create_and_post_journal(
    db: &mut Database,
    business_id: EntityId,
    entry_date_ms: i64,
    description: &str,
    source_type: &str,
    source_id: Option<&str>,
    idempotency_key: Option<&str>,
    lines: &[JournalLineInput],
) -> Result<JournalEntrySummary, StorageError> {
    db.with_write_tx(|tx| {
        post_journal_in_tx(
            tx,
            business_id,
            entry_date_ms,
            description,
            source_type,
            source_id,
            None,
            idempotency_key,
            lines,
        )
    })
}

/// Creates a balanced reversing journal entry offsetting a previously posted entry.
pub fn reverse_journal_entry(
    db: &mut Database,
    business_id: EntityId,
    original_entry_id: EntityId,
    reversal_date_ms: i64,
    reason: &str,
) -> Result<JournalEntrySummary, StorageError> {
    db.with_write_tx(|tx| {
        let orig_doc: String = tx
            .query_row(
                "SELECT doc_number FROM journal_entries WHERE id = ?1 AND business_id = ?2 AND status = 'POSTED'",
                params![
                    original_entry_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| StorageError::NotFound("posted journal entry not found".to_string()))?;

        let already_reversed: Option<String> = tx
            .query_row(
                "SELECT doc_number FROM journal_entries WHERE business_id = ?1 AND reverses_entry_id = ?2 LIMIT 1",
                params![
                    business_id.as_bytes().as_slice(),
                    original_entry_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(rev_doc) = already_reversed {
            return Err(StorageError::Conflict(format!(
                "Journal entry {orig_doc} has already been reversed by {rev_doc}."
            )));
        }

        let mut stmt = tx.prepare(
            "SELECT account_id, debit_minor, credit_minor, memo FROM journal_lines WHERE entry_id = ?1",
        )?;
        let rows = stmt.query_map([original_entry_id.as_bytes().as_slice()], |r| {
            let aid = read_id(r.get(0)?)?.to_string();
            let dr: i64 = r.get(1)?;
            let cr: i64 = r.get(2)?;
            let memo: Option<String> = r.get(3)?;
            Ok(JournalLineInput {
                account_id: aid,
                debit_minor: cr,
                credit_minor: dr,
                memo,
            })
        })?;
        let mut reversed_lines = Vec::new();
        for row in rows {
            reversed_lines.push(row?);
        }
        drop(stmt);

        let desc = format!("Reversal of {orig_doc}: {}", reason.trim());
        post_journal_in_tx(
            tx,
            business_id,
            reversal_date_ms,
            &desc,
            "REVERSAL",
            Some(&original_entry_id.to_string()),
            Some(original_entry_id),
            None,
            &reversed_lines,
        )
    })
}

/// Lists recent journal entries for a business.
pub fn list_journal_entries(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<JournalEntrySummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT je.id, je.doc_number, je.entry_date_ms, je.status, je.source_type,
                je.source_id, je.description, je.reverses_entry_id,
                COALESCE((SELECT SUM(jl.debit_minor) FROM journal_lines jl WHERE jl.entry_id = je.id), 0)
         FROM journal_entries je
         WHERE je.business_id = ?1
         ORDER BY je.entry_date_ms DESC, je.created_at DESC
         LIMIT 200",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let rev_b: Option<Vec<u8>> = r.get(7)?;
        let rev = match rev_b {
            Some(b) => Some(read_id(b)?.to_string()),
            None => None,
        };
        Ok(JournalEntrySummary {
            id: read_id(r.get(0)?)?.to_string(),
            doc_number: r.get(1)?,
            entry_date_ms: r.get(2)?,
            status: r.get(3)?,
            source_type: r.get(4)?,
            source_id: r.get(5)?,
            description: r.get(6)?,
            reverses_entry_id: rev,
            total_minor: r.get(8)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Lists all lines of a journal entry.
pub fn get_journal_entry_lines(
    db: &Database,
    entry_id: EntityId,
) -> Result<Vec<JournalLineDetail>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT jl.id, jl.account_id, a.code, a.name, jl.debit_minor, jl.credit_minor, jl.memo
         FROM journal_lines jl
         JOIN accounts a ON a.id = jl.account_id
         WHERE jl.entry_id = ?1",
    )?;
    let rows = stmt.query_map([entry_id.as_bytes().as_slice()], |r| {
        Ok(JournalLineDetail {
            id: read_id(r.get(0)?)?.to_string(),
            account_id: read_id(r.get(1)?)?.to_string(),
            account_code: r.get(2)?,
            account_name: r.get(3)?,
            debit_minor: r.get(4)?,
            credit_minor: r.get(5)?,
            memo: r.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Generates a General Ledger report strictly from posted journal entries.
pub fn get_general_ledger(
    db: &Database,
    business_id: EntityId,
    account_id: EntityId,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<GeneralLedgerReport, StorageError> {
    let (code, name, acct_type, normal_bal, open_bal): (String, String, String, String, i64) =
        db.connection().query_row(
            "SELECT code, name, account_type, normal_balance, opening_balance_minor
             FROM accounts WHERE id = ?1 AND business_id = ?2",
            params![
                account_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    let is_debit_normal = normal_bal == "DEBIT";

    let prior_delta: i64 = if let Some(start) = from_ms {
        let (dr, cr): (i64, i64) = db.connection().query_row(
            "SELECT COALESCE(SUM(jl.debit_minor), 0), COALESCE(SUM(jl.credit_minor), 0)
             FROM journal_lines jl
             JOIN journal_entries je ON je.id = jl.entry_id
             WHERE jl.account_id = ?1 AND je.business_id = ?2
               AND je.status = 'POSTED' AND je.entry_date_ms < ?3",
            params![
                account_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                start
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if is_debit_normal { dr - cr } else { cr - dr }
    } else {
        0
    };

    let opening_balance_minor = open_bal.saturating_add(prior_delta);
    let mut running = opening_balance_minor;

    let mut stmt = db.connection().prepare(
        "SELECT je.id, je.doc_number, je.entry_date_ms, je.source_type,
                COALESCE(jl.memo, je.description), jl.debit_minor, jl.credit_minor
         FROM journal_lines jl
         JOIN journal_entries je ON je.id = jl.entry_id
         WHERE jl.account_id = ?1 AND je.business_id = ?2 AND je.status = 'POSTED'
           AND (?3 IS NULL OR je.entry_date_ms >= ?3)
           AND (?4 IS NULL OR je.entry_date_ms <= ?4)
         ORDER BY je.entry_date_ms ASC, je.created_at ASC",
    )?;
    let iter = stmt.query_map(
        params![
            account_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice(),
            from_ms,
            to_ms
        ],
        |r| {
            Ok((
                read_id(r.get(0)?)?.to_string(),
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        },
    )?;
    let mut rows = Vec::new();
    for item in iter {
        let (entry_id, doc_number, entry_date_ms, source_type, description, dr, cr) = item?;
        let delta = if is_debit_normal { dr - cr } else { cr - dr };
        running = running.saturating_add(delta);
        rows.push(GeneralLedgerRow {
            entry_id,
            doc_number,
            entry_date_ms,
            source_type,
            description,
            debit_minor: dr,
            credit_minor: cr,
            running_balance_minor: running,
        });
    }

    Ok(GeneralLedgerReport {
        account_id: account_id.to_string(),
        account_code: code,
        account_name: name,
        account_type: acct_type,
        opening_balance_minor,
        closing_balance_minor: running,
        rows,
    })
}

/// Computes the Trial Balance from all posted journal lines.
pub fn get_trial_balance(
    db: &Database,
    business_id: EntityId,
    as_of_ms: Option<i64>,
) -> Result<TrialBalanceReport, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT a.id, a.code, a.name, a.account_type,
                COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.debit_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.credit_minor ELSE 0 END), 0)
         FROM accounts a
         LEFT JOIN journal_lines jl ON jl.account_id = a.id
         LEFT JOIN journal_entries je ON je.id = jl.entry_id
              AND je.status = 'POSTED'
              AND (?2 IS NULL OR je.entry_date_ms <= ?2)
         WHERE a.business_id = ?1 AND a.deleted_at IS NULL
         GROUP BY a.id
         ORDER BY a.code ASC",
    )?;
    let mut rows = Vec::new();
    let mut total_dr = 0i64;
    let mut total_cr = 0i64;
    let iter = stmt.query_map(params![business_id.as_bytes().as_slice(), as_of_ms], |r| {
        Ok((
            read_id(r.get(0)?)?.to_string(),
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, i64>(5)?,
        ))
    })?;
    for item in iter {
        let (account_id, account_code, account_name, account_type, dr, cr) = item?;
        let net = dr - cr;
        if net == 0 {
            continue;
        }
        let (debit_minor, credit_minor) = if net > 0 { (net, 0) } else { (0, -net) };
        total_dr = total_dr.saturating_add(debit_minor);
        total_cr = total_cr.saturating_add(credit_minor);
        rows.push(TrialBalanceRow {
            account_id,
            account_code,
            account_name,
            account_type,
            debit_minor,
            credit_minor,
        });
    }

    Ok(TrialBalanceReport {
        rows,
        total_debit_minor: total_dr,
        total_credit_minor: total_cr,
        is_balanced: total_dr == total_cr,
    })
}

/// Computes the Profit & Loss statement over an optional UTC range.
pub fn get_profit_and_loss(
    db: &Database,
    business_id: EntityId,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<ProfitAndLossReport, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT a.code, a.name, a.account_type,
                COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.debit_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.credit_minor ELSE 0 END), 0)
         FROM accounts a
         LEFT JOIN journal_lines jl ON jl.account_id = a.id
         LEFT JOIN journal_entries je ON je.id = jl.entry_id
              AND je.status = 'POSTED'
              AND (?2 IS NULL OR je.entry_date_ms >= ?2)
              AND (?3 IS NULL OR je.entry_date_ms <= ?3)
         WHERE a.business_id = ?1 AND a.account_type IN ('REVENUE', 'EXPENSE') AND a.deleted_at IS NULL
         GROUP BY a.id
         ORDER BY a.code ASC",
    )?;
    let mut revenue_lines = Vec::new();
    let mut expense_lines = Vec::new();
    let mut total_revenue = 0i64;
    let mut total_expense = 0i64;
    let iter = stmt.query_map(
        params![business_id.as_bytes().as_slice(), from_ms, to_ms],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        },
    )?;
    for item in iter {
        let (code, name, acct_type, dr, cr) = item?;
        if acct_type == "REVENUE" {
            let amt = cr - dr;
            if amt != 0 {
                total_revenue = total_revenue.saturating_add(amt);
                revenue_lines.push(StatementLine {
                    account_code: code,
                    account_name: name,
                    amount_minor: amt,
                });
            }
        } else {
            let amt = dr - cr;
            if amt != 0 {
                total_expense = total_expense.saturating_add(amt);
                expense_lines.push(StatementLine {
                    account_code: code,
                    account_name: name,
                    amount_minor: amt,
                });
            }
        }
    }
    Ok(ProfitAndLossReport {
        revenue_lines,
        expense_lines,
        total_revenue_minor: total_revenue,
        total_expense_minor: total_expense,
        net_profit_minor: total_revenue.saturating_sub(total_expense),
    })
}

/// Computes the Balance Sheet verifying `Assets == Liabilities + Equity`.
pub fn get_balance_sheet(
    db: &Database,
    business_id: EntityId,
    as_of_ms: Option<i64>,
) -> Result<BalanceSheetReport, StorageError> {
    let tb = get_trial_balance(db, business_id, as_of_ms)?;
    let pnl = get_profit_and_loss(db, business_id, None, as_of_ms)?;

    let mut asset_lines = Vec::new();
    let mut liability_lines = Vec::new();
    let mut equity_lines = Vec::new();
    let mut total_assets = 0i64;
    let mut total_liabilities = 0i64;
    let mut total_equity = 0i64;

    for row in tb.rows {
        match row.account_type.as_str() {
            "ASSET" => {
                let amt = row.debit_minor - row.credit_minor;
                total_assets = total_assets.saturating_add(amt);
                asset_lines.push(StatementLine {
                    account_code: row.account_code,
                    account_name: row.account_name,
                    amount_minor: amt,
                });
            }
            "LIABILITY" => {
                let amt = row.credit_minor - row.debit_minor;
                total_liabilities = total_liabilities.saturating_add(amt);
                liability_lines.push(StatementLine {
                    account_code: row.account_code,
                    account_name: row.account_name,
                    amount_minor: amt,
                });
            }
            "EQUITY" => {
                let amt = row.credit_minor - row.debit_minor;
                total_equity = total_equity.saturating_add(amt);
                equity_lines.push(StatementLine {
                    account_code: row.account_code,
                    account_name: row.account_name,
                    amount_minor: amt,
                });
            }
            _ => {}
        }
    }

    if pnl.net_profit_minor != 0 {
        total_equity = total_equity.saturating_add(pnl.net_profit_minor);
        equity_lines.push(StatementLine {
            account_code: "EARN".to_string(),
            account_name: "Current Period Net Profit / (Loss)".to_string(),
            amount_minor: pnl.net_profit_minor,
        });
    }

    Ok(BalanceSheetReport {
        asset_lines,
        liability_lines,
        equity_lines,
        total_assets_minor: total_assets,
        total_liabilities_minor: total_liabilities,
        total_equity_minor: total_equity,
        is_balanced: total_assets == total_liabilities.saturating_add(total_equity),
    })
}

/// Computes Cash Flow movement across linked Cash and Bank GL accounts.
pub fn get_cash_flow_statement(
    db: &Database,
    business_id: EntityId,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<CashFlowReport, StorageError> {
    let (inflow, outflow): (i64, i64) = db.connection().query_row(
        "SELECT COALESCE(SUM(jl.debit_minor), 0), COALESCE(SUM(jl.credit_minor), 0)
         FROM journal_lines jl
         JOIN journal_entries je ON je.id = jl.entry_id
         JOIN bank_accounts ba ON ba.account_id = jl.account_id
         WHERE ba.business_id = ?1 AND je.status = 'POSTED'
           AND (?2 IS NULL OR je.entry_date_ms >= ?2)
           AND (?3 IS NULL OR je.entry_date_ms <= ?3)",
        params![business_id.as_bytes().as_slice(), from_ms, to_ms],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(CashFlowReport {
        total_inflow_minor: inflow,
        total_outflow_minor: outflow,
        net_cash_movement_minor: inflow.saturating_sub(outflow),
    })
}

fn build_aging_report(rows: Vec<(String, String, Option<i64>, i64)>, as_of_ms: i64) -> AgingReport {
    let mut report = AgingReport {
        current_minor: 0,
        days_1_30_minor: 0,
        days_31_60_minor: 0,
        days_61_90_minor: 0,
        over_90_minor: 0,
        total_outstanding_minor: 0,
        rows: Vec::new(),
    };
    for (doc_number, party_name, due_date_ms, outstanding) in rows {
        if outstanding <= 0 {
            continue;
        }
        let (bucket, overdue_days) = classify_aging_bucket(due_date_ms, as_of_ms);
        match bucket {
            AgingBucket::Current => report.current_minor += outstanding,
            AgingBucket::Days1To30 => report.days_1_30_minor += outstanding,
            AgingBucket::Days31To60 => report.days_31_60_minor += outstanding,
            AgingBucket::Days61To90 => report.days_61_90_minor += outstanding,
            AgingBucket::Over90 => report.over_90_minor += outstanding,
        }
        report.total_outstanding_minor += outstanding;
        report.rows.push(AgingInvoiceRow {
            doc_number,
            party_name,
            due_date_ms,
            overdue_days,
            bucket: bucket.label().to_string(),
            outstanding_minor: outstanding,
        });
    }
    report
}

/// Computes Accounts Receivable aging from unpaid `sales_invoices`.
pub fn get_ar_aging(
    db: &Database,
    business_id: EntityId,
    as_of_ms: i64,
) -> Result<AgingReport, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT si.doc_number, COALESCE(c.name, 'Walk-in'), si.due_date_ms,
                (si.total_minor - si.paid_minor)
         FROM sales_invoices si
         LEFT JOIN customers c ON c.id = si.customer_id
         WHERE si.business_id = ?1
           AND si.status NOT IN ('CANCELLED', 'PAID', 'DRAFT')
           AND (si.total_minor - si.paid_minor) > 0
         ORDER BY si.due_date_ms ASC",
    )?;
    let iter = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })?;
    let mut raw = Vec::new();
    for item in iter {
        raw.push(item?);
    }
    Ok(build_aging_report(raw, as_of_ms))
}

/// Computes Accounts Payable aging from unpaid `purchase_invoices`.
pub fn get_ap_aging(
    db: &Database,
    business_id: EntityId,
    as_of_ms: i64,
) -> Result<AgingReport, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT pi.doc_number, s.name, pi.due_date_ms,
                (pi.total_minor - pi.paid_minor)
         FROM purchase_invoices pi
         JOIN suppliers s ON s.id = pi.supplier_id
         WHERE pi.business_id = ?1
           AND pi.status NOT IN ('CANCELLED', 'PAID')
           AND (pi.total_minor - pi.paid_minor) > 0
         ORDER BY pi.due_date_ms ASC",
    )?;
    let iter = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })?;
    let mut raw = Vec::new();
    for item in iter {
        raw.push(item?);
    }
    Ok(build_aging_report(raw, as_of_ms))
}

/// Lists all Cash and Bank accounts with live posted GL balances.
pub fn list_bank_accounts(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<BankAccountView>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT ba.id, ba.account_id, a.code, ba.account_kind, ba.display_name,
                ba.bank_name, ba.account_mask,
                a.opening_balance_minor + COALESCE((
                    SELECT SUM(jl.debit_minor - jl.credit_minor)
                    FROM journal_lines jl
                    JOIN journal_entries je ON je.id = jl.entry_id
                    WHERE jl.account_id = ba.account_id AND je.status = 'POSTED'
                ), 0)
         FROM bank_accounts ba
         JOIN accounts a ON a.id = ba.account_id
         WHERE ba.business_id = ?1 AND ba.is_active = 1
         ORDER BY ba.account_kind DESC, a.code ASC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(BankAccountView {
            id: read_id(r.get(0)?)?.to_string(),
            account_id: read_id(r.get(1)?)?.to_string(),
            account_code: r.get(2)?,
            account_kind: r.get(3)?,
            display_name: r.get(4)?,
            bank_name: r.get(5)?,
            account_mask: r.get(6)?,
            current_balance_minor: r.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Records a controlled Cash/Bank transfer producing a balanced journal entry.
#[allow(clippy::too_many_arguments)]
pub fn record_cash_bank_transfer(
    db: &mut Database,
    business_id: EntityId,
    from_account_id: EntityId,
    to_account_id: EntityId,
    amount_minor: i64,
    tx_date_ms: i64,
    description: &str,
    idempotency_key: Option<&str>,
) -> Result<JournalEntrySummary, StorageError> {
    if from_account_id == to_account_id {
        return Err(StorageError::Conflict(
            "source and destination accounts must differ".to_string(),
        ));
    }
    if amount_minor <= 0 {
        return Err(StorageError::Conflict(
            "transfer amount must be positive".to_string(),
        ));
    }
    let lines = vec![
        JournalLineInput {
            account_id: to_account_id.to_string(),
            debit_minor: amount_minor,
            credit_minor: 0,
            memo: Some("Transfer in".to_string()),
        },
        JournalLineInput {
            account_id: from_account_id.to_string(),
            debit_minor: 0,
            credit_minor: amount_minor,
            memo: Some("Transfer out".to_string()),
        },
    ];
    create_and_post_journal(
        db,
        business_id,
        tx_date_ms,
        description,
        "TRANSFER",
        None,
        idempotency_key,
        &lines,
    )
}

/// Imports bank statement lines with duplicate detection on `external_ref`.
pub fn import_bank_statement_lines(
    db: &mut Database,
    business_id: EntityId,
    bank_account_id: EntityId,
    statement_name: &str,
    lines: &[BankStatementLineInput],
) -> Result<usize, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    let stmt_id = EntityId::new_v7();
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO bank_statements (id, business_id, bank_account_id, statement_name, imported_at, status)
             VALUES (?1, ?2, ?3, ?4, ?5, 'OPEN')",
            params![
                stmt_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                bank_account_id.as_bytes().as_slice(),
                statement_name.trim(),
                now
            ],
        )?;
        let mut inserted = 0usize;
        for line in lines {
            let lid = EntityId::new_v7();
            let changed = tx.execute(
                "INSERT OR IGNORE INTO bank_statement_lines (
                    id, statement_id, bank_account_id, tx_date_ms, description,
                    amount_minor, external_ref, match_status, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'UNMATCHED', ?8)",
                params![
                    lid.as_bytes().as_slice(),
                    stmt_id.as_bytes().as_slice(),
                    bank_account_id.as_bytes().as_slice(),
                    line.tx_date_ms,
                    line.description.trim(),
                    line.amount_minor,
                    line.external_ref.as_deref(),
                    now
                ],
            )?;
            inserted += changed;
        }
        Ok(inserted)
    })
}

/// Lists bank statement lines for a bank account.
pub fn list_bank_statement_lines(
    db: &Database,
    bank_account_id: EntityId,
) -> Result<Vec<BankStatementLineView>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, tx_date_ms, description, amount_minor, external_ref, match_status, matched_journal_entry_id
         FROM bank_statement_lines WHERE bank_account_id = ?1 ORDER BY tx_date_ms DESC",
    )?;
    let rows = stmt.query_map([bank_account_id.as_bytes().as_slice()], |r| {
        let je_b: Option<Vec<u8>> = r.get(6)?;
        let matched = match je_b {
            Some(b) => Some(read_id(b)?.to_string()),
            None => None,
        };
        Ok(BankStatementLineView {
            id: read_id(r.get(0)?)?.to_string(),
            tx_date_ms: r.get(1)?,
            description: r.get(2)?,
            amount_minor: r.get(3)?,
            external_ref: r.get(4)?,
            match_status: r.get(5)?,
            matched_journal_entry_id: matched,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Matches a bank statement line to a posted journal entry without mutating the journal.
pub fn match_bank_statement_line(
    db: &mut Database,
    statement_line_id: EntityId,
    journal_entry_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM journal_entries WHERE id = ?1 AND status = 'POSTED'",
            [journal_entry_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if exists == 0 {
            return Err(StorageError::NotFound(
                "posted journal entry not found".to_string(),
            ));
        }
        let changed = tx.execute(
            "UPDATE bank_statement_lines
             SET match_status = 'MATCHED', matched_journal_entry_id = ?2
             WHERE id = ?1",
            params![
                statement_line_id.as_bytes().as_slice(),
                journal_entry_id.as_bytes().as_slice()
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(
                "statement line not found".to_string(),
            ));
        }
        Ok(())
    })
}

/// Creates and atomically posts an operating expense + balanced journal entry.
#[allow(clippy::too_many_arguments)]
pub fn create_and_post_expense(
    db: &mut Database,
    business_id: EntityId,
    expense_account_id: EntityId,
    payment_account_id: EntityId,
    description: &str,
    currency_code: &str,
    amount_minor: i64,
    tax_minor: i64,
    expense_date_ms: i64,
    idempotency_key: Option<&str>,
    notes: Option<&str>,
) -> Result<ExpenseRecord, StorageError> {
    if amount_minor <= 0 || tax_minor < 0 {
        return Err(StorageError::Conflict(
            "expense amount must be positive and tax non-negative".to_string(),
        ));
    }
    let total_minor = amount_minor
        .checked_add(tax_minor)
        .ok_or_else(|| StorageError::Conflict("expense total overflow".to_string()))?;

    db.with_write_tx(|tx| {
        let doc_number = next_doc_number(tx, business_id, "EXPENSE", "EXP")?;
        let exp_id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();

        let mut lines = vec![
            JournalLineInput {
                account_id: expense_account_id.to_string(),
                debit_minor: amount_minor,
                credit_minor: 0,
                memo: Some(description.trim().to_string()),
            },
            JournalLineInput {
                account_id: payment_account_id.to_string(),
                debit_minor: 0,
                credit_minor: total_minor,
                memo: Some(format!("Payment for {doc_number}")),
            },
        ];

        if tax_minor > 0 {
            let input_tax_acct: Vec<u8> = tx
                .query_row(
                    "SELECT id FROM accounts WHERE business_id = ?1 AND code = '1400'",
                    [business_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| {
                    StorageError::NotFound("input tax account (1400) not found".to_string())
                })?;
            let tax_id = EntityId::from_slice(&input_tax_acct)?;
            lines.push(JournalLineInput {
                account_id: tax_id.to_string(),
                debit_minor: tax_minor,
                credit_minor: 0,
                memo: Some(format!("Input tax for {doc_number}")),
            });
        }

        let journal = post_journal_in_tx(
            tx,
            business_id,
            expense_date_ms,
            &format!("Expense {doc_number}: {}", description.trim()),
            "EXPENSE",
            Some(&exp_id.to_string()),
            None,
            idempotency_key,
            &lines,
        )?;
        let je_id = EntityId::parse_str(&journal.id)?;

        tx.execute(
            "INSERT INTO expenses (
                id, business_id, expense_account_id, payment_account_id, doc_number,
                description, currency_code, amount_minor, tax_minor, total_minor,
                expense_date_ms, status, journal_entry_id, idempotency_key, notes, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'POSTED', ?12, ?13, ?14, ?15)",
            params![
                exp_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                expense_account_id.as_bytes().as_slice(),
                payment_account_id.as_bytes().as_slice(),
                doc_number,
                description.trim(),
                currency_code,
                amount_minor,
                tax_minor,
                total_minor,
                expense_date_ms,
                je_id.as_bytes().as_slice(),
                idempotency_key,
                notes,
                now
            ],
        )?;

        let exp_name: String = tx.query_row(
            "SELECT name FROM accounts WHERE id = ?1",
            [expense_account_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let pay_name: String = tx.query_row(
            "SELECT name FROM accounts WHERE id = ?1",
            [payment_account_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;

        Ok(ExpenseRecord {
            id: exp_id.to_string(),
            doc_number,
            description: description.trim().to_string(),
            expense_account_name: exp_name,
            payment_account_name: pay_name,
            amount_minor,
            tax_minor,
            total_minor,
            expense_date_ms,
            status: "POSTED".to_string(),
            journal_entry_id: Some(journal.id),
        })
    })
}

/// Lists expenses for a business ordered by date descending.
pub fn list_expenses(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<ExpenseRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT e.id, e.doc_number, e.description, ea.name, pa.name,
                e.amount_minor, e.tax_minor, e.total_minor, e.expense_date_ms,
                e.status, e.journal_entry_id
         FROM expenses e
         JOIN accounts ea ON ea.id = e.expense_account_id
         JOIN accounts pa ON pa.id = e.payment_account_id
         WHERE e.business_id = ?1
         ORDER BY e.expense_date_ms DESC, e.created_at DESC
         LIMIT 200",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        let je_b: Option<Vec<u8>> = r.get(10)?;
        let je_id = match je_b {
            Some(b) => Some(read_id(b)?.to_string()),
            None => None,
        };
        Ok(ExpenseRecord {
            id: read_id(r.get(0)?)?.to_string(),
            doc_number: r.get(1)?,
            description: r.get(2)?,
            expense_account_name: r.get(3)?,
            payment_account_name: r.get(4)?,
            amount_minor: r.get(5)?,
            tax_minor: r.get(6)?,
            total_minor: r.get(7)?,
            expense_date_ms: r.get(8)?,
            status: r.get(9)?,
            journal_entry_id: je_id,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Computes FIFO & WAC valuation snapshots per product from valuation layers.
pub fn get_inventory_valuation_summary(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<ProductValuationRow>, StorageError> {
    let mut prod_stmt = db.connection().prepare(
        "SELECT id, sku, name FROM products WHERE business_id = ?1 AND is_active = 1 ORDER BY name ASC",
    )?;
    let products: Vec<(Vec<u8>, String, String)> = prod_stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut layer_stmt = db.connection().prepare(
        "SELECT qty_remaining_scaled, unit_cost_minor FROM inventory_valuation_layers
         WHERE business_id = ?1 AND product_id = ?2 AND qty_remaining_scaled > 0
         ORDER BY received_at ASC, id ASC",
    )?;

    let mut out = Vec::new();
    for (pid_b, sku, name) in products {
        let layers: Vec<ValuationLayer> = layer_stmt
            .query_map(
                params![business_id.as_bytes().as_slice(), pid_b.as_slice()],
                |r| {
                    Ok(ValuationLayer {
                        qty_remaining_scaled: r.get(0)?,
                        unit_cost_minor: r.get(1)?,
                    })
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        if layers.is_empty() {
            continue;
        }
        let qty_remaining: i64 = layers.iter().map(|l| l.qty_remaining_scaled).sum();
        let wac = calculate_weighted_average_unit_cost(&layers)?;
        let scale = i128::from(axion_domain::QUANTITY_SCALE);
        let fifo_val_i128: i128 = layers
            .iter()
            .map(|l| {
                (i128::from(l.qty_remaining_scaled) * i128::from(l.unit_cost_minor) + (scale / 2))
                    / scale
            })
            .sum();
        let fifo_value_minor = i64::try_from(fifo_val_i128).unwrap_or(0);
        out.push(ProductValuationRow {
            product_id: EntityId::from_slice(&pid_b)?.to_string(),
            sku,
            name,
            qty_remaining_scaled: qty_remaining,
            fifo_value_minor,
            wac_unit_cost_minor: wac,
        });
    }
    Ok(out)
}

/// Returns individual FIFO cost layers for drill-down inspection and CSV export.
/// Optionally filters by `product_id`. Preserves exact source GRN references via
/// `inventory_valuation_layers.movement_id -> stock_movements.reason`.
pub fn get_inventory_valuation_layers(
    db: &Database,
    business_id: EntityId,
    product_id: Option<EntityId>,
) -> Result<Vec<ValuationLayerDetailRow>, StorageError> {
    let scale = i128::from(axion_domain::QUANTITY_SCALE);
    let sql = if product_id.is_some() {
        "SELECT l.id, l.product_id, p.sku, p.name,
                COALESCE(m.reason, 'Unlinked'),
                COALESCE(l.source_type, 'LEGACY'),
                l.received_at, l.qty_received_scaled, l.qty_remaining_scaled,
                l.unit_cost_minor, l.currency_code,
                CASE WHEN w.id IS NOT NULL THEN w.code || ' — ' || w.name ELSE 'Legacy Unallocated' END
         FROM inventory_valuation_layers l
         INNER JOIN products p ON p.id = l.product_id
         LEFT JOIN stock_movements m ON m.id = l.movement_id
         LEFT JOIN warehouses w ON w.id = l.warehouse_id
         WHERE l.business_id = ?1 AND l.product_id = ?2
         ORDER BY p.name ASC, l.received_at ASC, l.id ASC"
    } else {
        "SELECT l.id, l.product_id, p.sku, p.name,
                COALESCE(m.reason, 'Unlinked'),
                COALESCE(l.source_type, 'LEGACY'),
                l.received_at, l.qty_received_scaled, l.qty_remaining_scaled,
                l.unit_cost_minor, l.currency_code,
                CASE WHEN w.id IS NOT NULL THEN w.code || ' — ' || w.name ELSE 'Legacy Unallocated' END
         FROM inventory_valuation_layers l
         INNER JOIN products p ON p.id = l.product_id
         LEFT JOIN stock_movements m ON m.id = l.movement_id
         LEFT JOIN warehouses w ON w.id = l.warehouse_id
         WHERE l.business_id = ?1
         ORDER BY p.name ASC, l.received_at ASC, l.id ASC"
    };

    let mut stmt = db.connection().prepare(sql)?;
    let map_row = |r: &rusqlite::Row<'_>| {
        let layer_id_b: Vec<u8> = r.get(0)?;
        let prod_id_b: Vec<u8> = r.get(1)?;
        let qty_received_scaled: i64 = r.get(7)?;
        let qty_remaining_scaled: i64 = r.get(8)?;
        let unit_cost_minor: i64 = r.get(9)?;
        let rem_val_i128 =
            (i128::from(qty_remaining_scaled) * i128::from(unit_cost_minor) + (scale / 2)) / scale;
        Ok(ValuationLayerDetailRow {
            layer_id: EntityId::from_slice(&layer_id_b)
                .map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Blob,
                        Box::new(e),
                    )
                })?
                .to_string(),
            product_id: EntityId::from_slice(&prod_id_b)
                .map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        1,
                        rusqlite::types::Type::Blob,
                        Box::new(e),
                    )
                })?
                .to_string(),
            sku: r.get(2)?,
            name: r.get(3)?,
            source_ref: r.get(4)?,
            source_type: r.get(5)?,
            received_at_ms: r.get(6)?,
            qty_received_scaled,
            qty_remaining_scaled,
            unit_cost_minor,
            remaining_value_minor: i64::try_from(rem_val_i128).unwrap_or(0),
            currency_code: r.get(10)?,
            warehouse_scope: r.get(11)?,
        })
    };

    let mut out = Vec::new();
    if let Some(pid) = product_id {
        let rows = stmt.query_map(
            params![business_id.as_bytes().as_slice(), pid.as_bytes().as_slice()],
            map_row,
        )?;
        for r in rows {
            out.push(r?);
        }
    } else {
        let rows = stmt.query_map([business_id.as_bytes().as_slice()], map_row)?;
        for r in rows {
            out.push(r?);
        }
    }
    Ok(out)
}

/// Computes true warehouse-level FIFO valuation directly from warehouse-owned cost layers
/// (`inventory_valuation_layers.warehouse_id = warehouse.id`).
/// Products with `warehouse_stock` lacking warehouse-owned layers are honestly reported
/// as unallocated/unavailable — never silently fabricated.
pub fn get_warehouse_valuation_summary(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<WarehouseValuationRow>, StorageError> {
    let mut wh_stmt = db.connection().prepare(
        "SELECT id, code, name FROM warehouses WHERE business_id = ?1 ORDER BY code ASC",
    )?;
    let warehouses: Vec<(Vec<u8>, String, String)> = wh_stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut layer_stmt = db.connection().prepare(
        "SELECT product_id, qty_remaining_scaled, unit_cost_minor
         FROM inventory_valuation_layers
         WHERE business_id = ?1 AND warehouse_id = ?2 AND qty_remaining_scaled > 0",
    )?;
    let mut stock_stmt = db.connection().prepare(
        "SELECT product_id, quantity_scaled FROM warehouse_stock
         WHERE business_id = ?1 AND warehouse_id = ?2 AND quantity_scaled > 0",
    )?;
    let scale = i128::from(axion_domain::QUANTITY_SCALE);

    let mut out = Vec::with_capacity(warehouses.len());
    for (wh_id_b, code, name) in warehouses {
        let layer_rows: Vec<(Vec<u8>, i64, i64)> = layer_stmt
            .query_map(
                params![business_id.as_bytes().as_slice(), wh_id_b.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?
            .collect::<Result<Vec<_>, _>>()?;

        let mut fifo_qty_scaled: i64 = 0;
        let mut fifo_value_i128: i128 = 0;
        let mut fifo_products = std::collections::HashSet::new();
        for (pid_b, qty, cost) in layer_rows {
            fifo_qty_scaled = fifo_qty_scaled.saturating_add(qty);
            fifo_value_i128 += (i128::from(qty) * i128::from(cost) + (scale / 2)) / scale;
            fifo_products.insert(EntityId::from_slice(&pid_b)?.to_string());
        }

        let stock_rows: Vec<(Vec<u8>, i64)> = stock_stmt
            .query_map(
                params![business_id.as_bytes().as_slice(), wh_id_b.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stock_qty_scaled: i64 = 0;
        let mut stock_products = std::collections::HashSet::new();
        let mut unvalued_product_count: i64 = 0;
        for (pid_b, qty_scaled) in stock_rows {
            let pid = EntityId::from_slice(&pid_b)?.to_string();
            stock_qty_scaled = stock_qty_scaled.saturating_add(qty_scaled);
            stock_products.insert(pid.clone());
            if !fifo_products.contains(&pid) {
                unvalued_product_count += 1;
            }
        }

        let total_qty_scaled = if fifo_qty_scaled > 0 {
            fifo_qty_scaled
        } else {
            stock_qty_scaled
        };
        let product_count = stock_products.union(&fifo_products).count() as i64;

        let valuation_basis = if product_count == 0 {
            "No stock allocated".to_owned()
        } else if fifo_products.is_empty() {
            "Unavailable (no warehouse FIFO layers)".to_owned()
        } else if unvalued_product_count > 0 {
            "Partial Warehouse FIFO (some items lack layers)".to_owned()
        } else {
            "Warehouse FIFO (layer-owned)".to_owned()
        };

        out.push(WarehouseValuationRow {
            warehouse_id: EntityId::from_slice(&wh_id_b)?.to_string(),
            warehouse_code: code,
            warehouse_name: name,
            total_qty_scaled,
            wac_value_minor: i64::try_from(fifo_value_i128).unwrap_or(0),
            product_count,
            unvalued_product_count,
            valuation_basis,
        });
    }
    Ok(out)
}

/// Returns real SQLite-backed Executive BI analytics across accounting and commerce.
pub fn get_bi_dashboard_summary(
    db: &Database,
    business_id: EntityId,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<BiDashboardSummary, StorageError> {
    let biz = business_id.as_bytes();
    let total_sales_invoiced_minor: i64 = db.connection().query_row(
        "SELECT COALESCE(SUM(total_minor), 0) FROM sales_invoices
         WHERE business_id = ?1 AND status NOT IN ('CANCELLED', 'DRAFT')
           AND (?2 IS NULL OR invoice_date_ms >= ?2)
           AND (?3 IS NULL OR invoice_date_ms <= ?3)",
        params![biz.as_slice(), from_ms, to_ms],
        |r| r.get(0),
    )?;
    let total_ar_outstanding_minor: i64 = db.connection().query_row(
        "SELECT COALESCE(SUM(total_minor - paid_minor), 0) FROM sales_invoices
         WHERE business_id = ?1 AND status NOT IN ('CANCELLED', 'PAID', 'DRAFT')
           AND (total_minor - paid_minor) > 0",
        [biz.as_slice()],
        |r| r.get(0),
    )?;
    let total_ap_outstanding_minor: i64 = db.connection().query_row(
        "SELECT COALESCE(SUM(total_minor - paid_minor), 0) FROM purchase_invoices
         WHERE business_id = ?1 AND status NOT IN ('CANCELLED', 'PAID')
           AND (total_minor - paid_minor) > 0",
        [biz.as_slice()],
        |r| r.get(0),
    )?;
    let total_expenses_minor: i64 = db.connection().query_row(
        "SELECT COALESCE(SUM(total_minor), 0) FROM expenses
         WHERE business_id = ?1 AND status = 'POSTED'
           AND (?2 IS NULL OR expense_date_ms >= ?2)
           AND (?3 IS NULL OR expense_date_ms <= ?3)",
        params![biz.as_slice(), from_ms, to_ms],
        |r| r.get(0),
    )?;
    let pnl = get_profit_and_loss(db, business_id, from_ms, to_ms)?;
    let total_cash_bank_minor: i64 = list_bank_accounts(db, business_id)?
        .into_iter()
        .map(|b| b.current_balance_minor)
        .sum();
    let posted_journal_count: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM journal_entries WHERE business_id = ?1 AND status = 'POSTED'",
        [biz.as_slice()],
        |r| r.get(0),
    )?;
    let open_period_count: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM accounting_periods WHERE business_id = ?1 AND status = 'OPEN'",
        [biz.as_slice()],
        |r| r.get(0),
    )?;
    let unmatched_bank_lines: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM bank_statement_lines bsl
         JOIN bank_accounts ba ON ba.id = bsl.bank_account_id
         WHERE ba.business_id = ?1 AND bsl.match_status = 'UNMATCHED'",
        [biz.as_slice()],
        |r| r.get(0),
    )?;

    Ok(BiDashboardSummary {
        total_sales_invoiced_minor,
        total_ar_outstanding_minor,
        total_ap_outstanding_minor,
        total_expenses_minor,
        net_profit_minor: pnl.net_profit_minor,
        total_cash_bank_minor,
        posted_journal_count,
        open_period_count,
        unmatched_bank_lines,
    })
}
