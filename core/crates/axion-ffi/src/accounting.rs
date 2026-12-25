//! Phase 6 FFI command router for Accounting, Financial Statements, AR/AP,
//! Cash & Bank, Bank Reconciliation, Expenses, Periods, Valuation & BI.

use crate::{STATUS_BAD_REQUEST, STATUS_ERROR, STATUS_OK, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    AccountRecord, AccountingPeriodRecord, AgingInvoiceRow, AgingReport, BalanceSheetReport,
    BankAccountView, BankStatementLineInput, BankStatementLineView, BiDashboardSummary,
    CashFlowReport, Database, ExpenseRecord, GeneralLedgerReport, GeneralLedgerRow,
    JournalEntrySummary, JournalLineDetail, JournalLineInput, ProductValuationRow,
    ProfitAndLossReport, StatementLine, TrialBalanceReport, TrialBalanceRow,
    ValuationLayerDetailRow, WarehouseValuationRow, archive_account, create_account,
    create_accounting_period, create_and_post_expense, create_and_post_journal, get_ap_aging,
    get_ar_aging, get_balance_sheet, get_bi_dashboard_summary, get_cash_flow_statement,
    get_general_ledger, get_inventory_valuation_layers, get_inventory_valuation_summary,
    get_journal_entry_lines, get_profit_and_loss, get_trial_balance,
    get_warehouse_valuation_summary, import_bank_statement_lines, list_accounting_periods,
    list_accounts, list_bank_accounts, list_bank_statement_lines, list_expenses,
    list_journal_entries, match_bank_statement_line, record_cash_bank_transfer,
    reverse_journal_entry, set_accounting_period_status,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum AccountingCommand {
    ListAccounts,
    CreateAccount {
        code: String,
        name: String,
        account_type: String,
        description: Option<String>,
        #[serde(default)]
        opening_balance_minor: i64,
    },
    ArchiveAccount {
        id: String,
    },
    ListAccountingPeriods,
    CreateAccountingPeriod {
        name: String,
        start_date_ms: i64,
        end_date_ms: i64,
    },
    SetAccountingPeriodStatus {
        id: String,
        status: String,
    },
    ListJournalEntries,
    GetJournalEntryLines {
        entry_id: String,
    },
    CreateAndPostJournal {
        entry_date_ms: i64,
        description: String,
        #[serde(default = "default_manual")]
        source_type: String,
        source_id: Option<String>,
        idempotency_key: Option<String>,
        lines: Vec<JournalLineReq>,
    },
    ReverseJournalEntry {
        entry_id: String,
        reversal_date_ms: i64,
        reason: String,
    },
    GetGeneralLedger {
        account_id: String,
        from_ms: Option<i64>,
        to_ms: Option<i64>,
    },
    GetTrialBalance {
        as_of_ms: Option<i64>,
    },
    GetProfitAndLoss {
        from_ms: Option<i64>,
        to_ms: Option<i64>,
    },
    GetBalanceSheet {
        as_of_ms: Option<i64>,
    },
    GetCashFlowStatement {
        from_ms: Option<i64>,
        to_ms: Option<i64>,
    },
    GetArAging {
        as_of_ms: i64,
    },
    GetApAging {
        as_of_ms: i64,
    },
    ListBankAccounts,
    RecordCashBankTransfer {
        from_account_id: String,
        to_account_id: String,
        amount_minor: i64,
        tx_date_ms: i64,
        description: String,
        idempotency_key: Option<String>,
    },
    ImportBankStatementLines {
        bank_account_id: String,
        statement_name: String,
        lines: Vec<BankStatementLineReq>,
    },
    ListBankStatementLines {
        bank_account_id: String,
    },
    MatchBankStatementLine {
        statement_line_id: String,
        journal_entry_id: String,
    },
    ListExpenses,
    CreateAndPostExpense {
        expense_account_id: String,
        payment_account_id: String,
        description: String,
        amount_minor: i64,
        #[serde(default)]
        tax_minor: i64,
        expense_date_ms: i64,
        idempotency_key: Option<String>,
        notes: Option<String>,
    },
    GetInventoryValuation,
    GetInventoryValuationLayers {
        product_id: Option<String>,
    },
    GetWarehouseValuation,
    GetFifoLayerTransfers,
    GetFifoLayerConsumptions,
    GetFifoLayerReturns,
    GetBiDashboardSummary {
        from_ms: Option<i64>,
        to_ms: Option<i64>,
    },
}

fn default_manual() -> String {
    "MANUAL".to_string()
}

#[derive(Deserialize)]
struct JournalLineReq {
    account_id: String,
    #[serde(default)]
    debit_minor: i64,
    #[serde(default)]
    credit_minor: i64,
    memo: Option<String>,
}

#[derive(Deserialize)]
struct BankStatementLineReq {
    tx_date_ms: i64,
    description: String,
    amount_minor: i64,
    external_ref: Option<String>,
}

#[derive(Serialize)]
struct AccountDto {
    id: String,
    code: String,
    name: String,
    description: Option<String>,
    account_type: String,
    normal_balance: String,
    parent_id: Option<String>,
    currency_code: String,
    opening_balance_minor: i64,
    is_system: bool,
    is_active: bool,
}

impl From<AccountRecord> for AccountDto {
    fn from(r: AccountRecord) -> Self {
        Self {
            id: r.id,
            code: r.code,
            name: r.name,
            description: r.description,
            account_type: r.account_type,
            normal_balance: r.normal_balance,
            parent_id: r.parent_id,
            currency_code: r.currency_code,
            opening_balance_minor: r.opening_balance_minor,
            is_system: r.is_system,
            is_active: r.is_active,
        }
    }
}

#[derive(Serialize)]
struct AccountingPeriodDto {
    id: String,
    name: String,
    start_date_ms: i64,
    end_date_ms: i64,
    status: String,
}

impl From<AccountingPeriodRecord> for AccountingPeriodDto {
    fn from(r: AccountingPeriodRecord) -> Self {
        Self {
            id: r.id,
            name: r.name,
            start_date_ms: r.start_date_ms,
            end_date_ms: r.end_date_ms,
            status: r.status,
        }
    }
}

#[derive(Serialize)]
struct JournalEntryDto {
    id: String,
    doc_number: String,
    entry_date_ms: i64,
    status: String,
    source_type: String,
    source_id: Option<String>,
    description: String,
    total_minor: i64,
    reverses_entry_id: Option<String>,
}

impl From<JournalEntrySummary> for JournalEntryDto {
    fn from(r: JournalEntrySummary) -> Self {
        Self {
            id: r.id,
            doc_number: r.doc_number,
            entry_date_ms: r.entry_date_ms,
            status: r.status,
            source_type: r.source_type,
            source_id: r.source_id,
            description: r.description,
            total_minor: r.total_minor,
            reverses_entry_id: r.reverses_entry_id,
        }
    }
}

#[derive(Serialize)]
struct JournalLineDto {
    id: String,
    account_id: String,
    account_code: String,
    account_name: String,
    debit_minor: i64,
    credit_minor: i64,
    memo: Option<String>,
}

impl From<JournalLineDetail> for JournalLineDto {
    fn from(r: JournalLineDetail) -> Self {
        Self {
            id: r.id,
            account_id: r.account_id,
            account_code: r.account_code,
            account_name: r.account_name,
            debit_minor: r.debit_minor,
            credit_minor: r.credit_minor,
            memo: r.memo,
        }
    }
}

#[derive(Serialize)]
struct GeneralLedgerRowDto {
    entry_id: String,
    doc_number: String,
    entry_date_ms: i64,
    source_type: String,
    description: String,
    debit_minor: i64,
    credit_minor: i64,
    running_balance_minor: i64,
}

impl From<GeneralLedgerRow> for GeneralLedgerRowDto {
    fn from(r: GeneralLedgerRow) -> Self {
        Self {
            entry_id: r.entry_id,
            doc_number: r.doc_number,
            entry_date_ms: r.entry_date_ms,
            source_type: r.source_type,
            description: r.description,
            debit_minor: r.debit_minor,
            credit_minor: r.credit_minor,
            running_balance_minor: r.running_balance_minor,
        }
    }
}

#[derive(Serialize)]
struct GeneralLedgerDto {
    account_id: String,
    account_code: String,
    account_name: String,
    account_type: String,
    opening_balance_minor: i64,
    closing_balance_minor: i64,
    rows: Vec<GeneralLedgerRowDto>,
}

impl From<GeneralLedgerReport> for GeneralLedgerDto {
    fn from(r: GeneralLedgerReport) -> Self {
        Self {
            account_id: r.account_id,
            account_code: r.account_code,
            account_name: r.account_name,
            account_type: r.account_type,
            opening_balance_minor: r.opening_balance_minor,
            closing_balance_minor: r.closing_balance_minor,
            rows: r.rows.into_iter().map(GeneralLedgerRowDto::from).collect(),
        }
    }
}

#[derive(Serialize)]
struct TrialBalanceRowDto {
    account_id: String,
    account_code: String,
    account_name: String,
    account_type: String,
    debit_minor: i64,
    credit_minor: i64,
}

impl From<TrialBalanceRow> for TrialBalanceRowDto {
    fn from(r: TrialBalanceRow) -> Self {
        Self {
            account_id: r.account_id,
            account_code: r.account_code,
            account_name: r.account_name,
            account_type: r.account_type,
            debit_minor: r.debit_minor,
            credit_minor: r.credit_minor,
        }
    }
}

#[derive(Serialize)]
struct TrialBalanceDto {
    rows: Vec<TrialBalanceRowDto>,
    total_debit_minor: i64,
    total_credit_minor: i64,
    is_balanced: bool,
}

impl From<TrialBalanceReport> for TrialBalanceDto {
    fn from(r: TrialBalanceReport) -> Self {
        Self {
            rows: r.rows.into_iter().map(TrialBalanceRowDto::from).collect(),
            total_debit_minor: r.total_debit_minor,
            total_credit_minor: r.total_credit_minor,
            is_balanced: r.is_balanced,
        }
    }
}

#[derive(Serialize)]
struct StatementLineDto {
    account_code: String,
    account_name: String,
    amount_minor: i64,
}

impl From<StatementLine> for StatementLineDto {
    fn from(r: StatementLine) -> Self {
        Self {
            account_code: r.account_code,
            account_name: r.account_name,
            amount_minor: r.amount_minor,
        }
    }
}

#[derive(Serialize)]
struct ProfitAndLossDto {
    revenue_lines: Vec<StatementLineDto>,
    expense_lines: Vec<StatementLineDto>,
    total_revenue_minor: i64,
    total_expense_minor: i64,
    net_profit_minor: i64,
}

impl From<ProfitAndLossReport> for ProfitAndLossDto {
    fn from(r: ProfitAndLossReport) -> Self {
        Self {
            revenue_lines: r
                .revenue_lines
                .into_iter()
                .map(StatementLineDto::from)
                .collect(),
            expense_lines: r
                .expense_lines
                .into_iter()
                .map(StatementLineDto::from)
                .collect(),
            total_revenue_minor: r.total_revenue_minor,
            total_expense_minor: r.total_expense_minor,
            net_profit_minor: r.net_profit_minor,
        }
    }
}

#[derive(Serialize)]
struct BalanceSheetDto {
    asset_lines: Vec<StatementLineDto>,
    liability_lines: Vec<StatementLineDto>,
    equity_lines: Vec<StatementLineDto>,
    total_assets_minor: i64,
    total_liabilities_minor: i64,
    total_equity_minor: i64,
    is_balanced: bool,
}

impl From<BalanceSheetReport> for BalanceSheetDto {
    fn from(r: BalanceSheetReport) -> Self {
        Self {
            asset_lines: r
                .asset_lines
                .into_iter()
                .map(StatementLineDto::from)
                .collect(),
            liability_lines: r
                .liability_lines
                .into_iter()
                .map(StatementLineDto::from)
                .collect(),
            equity_lines: r
                .equity_lines
                .into_iter()
                .map(StatementLineDto::from)
                .collect(),
            total_assets_minor: r.total_assets_minor,
            total_liabilities_minor: r.total_liabilities_minor,
            total_equity_minor: r.total_equity_minor,
            is_balanced: r.is_balanced,
        }
    }
}

#[derive(Serialize)]
struct CashFlowDto {
    total_inflow_minor: i64,
    total_outflow_minor: i64,
    net_cash_movement_minor: i64,
}

impl From<CashFlowReport> for CashFlowDto {
    fn from(r: CashFlowReport) -> Self {
        Self {
            total_inflow_minor: r.total_inflow_minor,
            total_outflow_minor: r.total_outflow_minor,
            net_cash_movement_minor: r.net_cash_movement_minor,
        }
    }
}

#[derive(Serialize)]
struct AgingInvoiceRowDto {
    doc_number: String,
    party_name: String,
    due_date_ms: Option<i64>,
    overdue_days: i64,
    bucket: String,
    outstanding_minor: i64,
}

impl From<AgingInvoiceRow> for AgingInvoiceRowDto {
    fn from(r: AgingInvoiceRow) -> Self {
        Self {
            doc_number: r.doc_number,
            party_name: r.party_name,
            due_date_ms: r.due_date_ms,
            overdue_days: r.overdue_days,
            bucket: r.bucket,
            outstanding_minor: r.outstanding_minor,
        }
    }
}

#[derive(Serialize)]
struct AgingReportDto {
    current_minor: i64,
    days_1_30_minor: i64,
    days_31_60_minor: i64,
    days_61_90_minor: i64,
    over_90_minor: i64,
    total_outstanding_minor: i64,
    rows: Vec<AgingInvoiceRowDto>,
}

impl From<AgingReport> for AgingReportDto {
    fn from(r: AgingReport) -> Self {
        Self {
            current_minor: r.current_minor,
            days_1_30_minor: r.days_1_30_minor,
            days_31_60_minor: r.days_31_60_minor,
            days_61_90_minor: r.days_61_90_minor,
            over_90_minor: r.over_90_minor,
            total_outstanding_minor: r.total_outstanding_minor,
            rows: r.rows.into_iter().map(AgingInvoiceRowDto::from).collect(),
        }
    }
}

#[derive(Serialize)]
struct BankAccountDto {
    id: String,
    account_id: String,
    account_code: String,
    account_kind: String,
    display_name: String,
    bank_name: Option<String>,
    account_mask: Option<String>,
    current_balance_minor: i64,
}

impl From<BankAccountView> for BankAccountDto {
    fn from(r: BankAccountView) -> Self {
        Self {
            id: r.id,
            account_id: r.account_id,
            account_code: r.account_code,
            account_kind: r.account_kind,
            display_name: r.display_name,
            bank_name: r.bank_name,
            account_mask: r.account_mask,
            current_balance_minor: r.current_balance_minor,
        }
    }
}

#[derive(Serialize)]
struct BankStatementLineDto {
    id: String,
    tx_date_ms: i64,
    description: String,
    amount_minor: i64,
    external_ref: Option<String>,
    match_status: String,
    matched_journal_entry_id: Option<String>,
}

impl From<BankStatementLineView> for BankStatementLineDto {
    fn from(r: BankStatementLineView) -> Self {
        Self {
            id: r.id,
            tx_date_ms: r.tx_date_ms,
            description: r.description,
            amount_minor: r.amount_minor,
            external_ref: r.external_ref,
            match_status: r.match_status,
            matched_journal_entry_id: r.matched_journal_entry_id,
        }
    }
}

#[derive(Serialize)]
struct ExpenseDto {
    id: String,
    doc_number: String,
    description: String,
    expense_account_name: String,
    payment_account_name: String,
    amount_minor: i64,
    tax_minor: i64,
    total_minor: i64,
    expense_date_ms: i64,
    status: String,
    journal_entry_id: Option<String>,
}

impl From<ExpenseRecord> for ExpenseDto {
    fn from(r: ExpenseRecord) -> Self {
        Self {
            id: r.id,
            doc_number: r.doc_number,
            description: r.description,
            expense_account_name: r.expense_account_name,
            payment_account_name: r.payment_account_name,
            amount_minor: r.amount_minor,
            tax_minor: r.tax_minor,
            total_minor: r.total_minor,
            expense_date_ms: r.expense_date_ms,
            status: r.status,
            journal_entry_id: r.journal_entry_id,
        }
    }
}

#[derive(Serialize)]
struct ProductValuationDto {
    product_id: String,
    sku: String,
    name: String,
    qty_remaining_scaled: i64,
    fifo_value_minor: i64,
    wac_unit_cost_minor: i64,
}

impl From<ProductValuationRow> for ProductValuationDto {
    fn from(r: ProductValuationRow) -> Self {
        Self {
            product_id: r.product_id,
            sku: r.sku,
            name: r.name,
            qty_remaining_scaled: r.qty_remaining_scaled,
            fifo_value_minor: r.fifo_value_minor,
            wac_unit_cost_minor: r.wac_unit_cost_minor,
        }
    }
}

#[derive(Serialize)]
struct ValuationLayerDetailDto {
    layer_id: String,
    product_id: String,
    sku: String,
    name: String,
    source_ref: String,
    source_type: String,
    received_at_ms: i64,
    qty_received_scaled: i64,
    qty_remaining_scaled: i64,
    unit_cost_minor: i64,
    remaining_value_minor: i64,
    currency_code: String,
    warehouse_scope: String,
}

impl From<ValuationLayerDetailRow> for ValuationLayerDetailDto {
    fn from(r: ValuationLayerDetailRow) -> Self {
        Self {
            layer_id: r.layer_id,
            product_id: r.product_id,
            sku: r.sku,
            name: r.name,
            source_ref: r.source_ref,
            source_type: r.source_type,
            received_at_ms: r.received_at_ms,
            qty_received_scaled: r.qty_received_scaled,
            qty_remaining_scaled: r.qty_remaining_scaled,
            unit_cost_minor: r.unit_cost_minor,
            remaining_value_minor: r.remaining_value_minor,
            currency_code: r.currency_code,
            warehouse_scope: r.warehouse_scope,
        }
    }
}

#[derive(Serialize)]
struct WarehouseValuationDto {
    warehouse_id: String,
    warehouse_code: String,
    warehouse_name: String,
    total_qty_scaled: i64,
    wac_value_minor: i64,
    product_count: i64,
    unvalued_product_count: i64,
    valuation_basis: String,
}

impl From<WarehouseValuationRow> for WarehouseValuationDto {
    fn from(r: WarehouseValuationRow) -> Self {
        Self {
            warehouse_id: r.warehouse_id,
            warehouse_code: r.warehouse_code,
            warehouse_name: r.warehouse_name,
            total_qty_scaled: r.total_qty_scaled,
            wac_value_minor: r.wac_value_minor,
            product_count: r.product_count,
            unvalued_product_count: r.unvalued_product_count,
            valuation_basis: r.valuation_basis,
        }
    }
}

#[derive(Serialize)]
struct BiDashboardDto {
    total_sales_invoiced_minor: i64,
    total_ar_outstanding_minor: i64,
    total_ap_outstanding_minor: i64,
    total_expenses_minor: i64,
    net_profit_minor: i64,
    total_cash_bank_minor: i64,
    posted_journal_count: i64,
    open_period_count: i64,
    unmatched_bank_lines: i64,
}

impl From<BiDashboardSummary> for BiDashboardDto {
    fn from(r: BiDashboardSummary) -> Self {
        Self {
            total_sales_invoiced_minor: r.total_sales_invoiced_minor,
            total_ar_outstanding_minor: r.total_ar_outstanding_minor,
            total_ap_outstanding_minor: r.total_ap_outstanding_minor,
            total_expenses_minor: r.total_expenses_minor,
            net_profit_minor: r.net_profit_minor,
            total_cash_bank_minor: r.total_cash_bank_minor,
            posted_journal_count: r.posted_journal_count,
            open_period_count: r.open_period_count,
            unmatched_bank_lines: r.unmatched_bank_lines,
        }
    }
}

fn parse_uuid(s: &str, field: &str) -> Result<EntityId, (i32, String)> {
    EntityId::parse_str(s.trim()).map_err(|_| {
        err_json(
            STATUS_BAD_REQUEST,
            "INVALID_ID",
            format!("Invalid UUID for '{field}'."),
        )
    })
}

const ACCOUNTING_OPS: &[&str] = &[
    "list_accounts",
    "create_account",
    "archive_account",
    "list_accounting_periods",
    "create_accounting_period",
    "set_accounting_period_status",
    "list_journal_entries",
    "get_journal_entry_lines",
    "create_and_post_journal",
    "reverse_journal_entry",
    "get_general_ledger",
    "get_trial_balance",
    "get_profit_and_loss",
    "get_balance_sheet",
    "get_cash_flow_statement",
    "get_ar_aging",
    "get_ap_aging",
    "list_bank_accounts",
    "record_cash_bank_transfer",
    "import_bank_statement_lines",
    "list_bank_statement_lines",
    "match_bank_statement_line",
    "list_expenses",
    "create_and_post_expense",
    "get_inventory_valuation",
    "get_inventory_valuation_layers",
    "get_warehouse_valuation",
    "get_fifo_layer_transfers",
    "get_fifo_layer_consumptions",
    "get_fifo_layer_returns",
    "get_bi_dashboard_summary",
];

/// Handles Phase 6 accounting JSON commands, returning `None` if `op` belongs to an earlier phase.
pub(crate) fn try_dispatch_accounting(
    db: &mut Database,
    bid: EntityId,
    currency_code: &str,
    req_json: &str,
) -> Option<(i32, String)> {
    let val: serde_json::Value = serde_json::from_str(req_json).ok()?;
    let op = val.get("op").and_then(|v| v.as_str())?;
    if !ACCOUNTING_OPS.contains(&op) {
        return None;
    }

    let cmd: AccountingCommand = match serde_json::from_value(val) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid accounting request: {e}"),
            ));
        }
    };

    let res = match cmd {
        AccountingCommand::ListAccounts => match list_accounts(db, bid) {
            Ok(v) => ok_json(v.into_iter().map(AccountDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::CreateAccount {
            code,
            name,
            account_type,
            description,
            opening_balance_minor,
        } => match create_account(
            db,
            bid,
            &code,
            &name,
            &account_type,
            description.as_deref(),
            currency_code,
            opening_balance_minor,
        ) {
            Ok(v) => ok_json(AccountDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::ArchiveAccount { id } => {
            let aid = match parse_uuid(&id, "id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match archive_account(db, bid, aid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::ListAccountingPeriods => match list_accounting_periods(db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(AccountingPeriodDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::CreateAccountingPeriod {
            name,
            start_date_ms,
            end_date_ms,
        } => match create_accounting_period(db, bid, &name, start_date_ms, end_date_ms) {
            Ok(v) => ok_json(AccountingPeriodDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::SetAccountingPeriodStatus { id, status } => {
            let pid = match parse_uuid(&id, "id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match set_accounting_period_status(db, bid, pid, &status) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::ListJournalEntries => match list_journal_entries(db, bid) {
            Ok(v) => ok_json(v.into_iter().map(JournalEntryDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::GetJournalEntryLines { entry_id } => {
            let eid = match parse_uuid(&entry_id, "entry_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match get_journal_entry_lines(db, eid) {
                Ok(v) => ok_json(v.into_iter().map(JournalLineDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::CreateAndPostJournal {
            entry_date_ms,
            description,
            source_type,
            source_id,
            idempotency_key,
            lines,
        } => {
            let inputs: Vec<JournalLineInput> = lines
                .into_iter()
                .map(|l| JournalLineInput {
                    account_id: l.account_id,
                    debit_minor: l.debit_minor,
                    credit_minor: l.credit_minor,
                    memo: l.memo,
                })
                .collect();
            match create_and_post_journal(
                db,
                bid,
                entry_date_ms,
                &description,
                &source_type,
                source_id.as_deref(),
                idempotency_key.as_deref(),
                &inputs,
            ) {
                Ok(v) => ok_json(JournalEntryDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::ReverseJournalEntry {
            entry_id,
            reversal_date_ms,
            reason,
        } => {
            let eid = match parse_uuid(&entry_id, "entry_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match reverse_journal_entry(db, bid, eid, reversal_date_ms, &reason) {
                Ok(v) => ok_json(JournalEntryDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetGeneralLedger {
            account_id,
            from_ms,
            to_ms,
        } => {
            let aid = match parse_uuid(&account_id, "account_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match get_general_ledger(db, bid, aid, from_ms, to_ms) {
                Ok(v) => ok_json(GeneralLedgerDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetTrialBalance { as_of_ms } => {
            match get_trial_balance(db, bid, as_of_ms) {
                Ok(v) => ok_json(TrialBalanceDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetProfitAndLoss { from_ms, to_ms } => {
            match get_profit_and_loss(db, bid, from_ms, to_ms) {
                Ok(v) => ok_json(ProfitAndLossDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetBalanceSheet { as_of_ms } => {
            match get_balance_sheet(db, bid, as_of_ms) {
                Ok(v) => ok_json(BalanceSheetDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetCashFlowStatement { from_ms, to_ms } => {
            match get_cash_flow_statement(db, bid, from_ms, to_ms) {
                Ok(v) => ok_json(CashFlowDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetArAging { as_of_ms } => match get_ar_aging(db, bid, as_of_ms) {
            Ok(v) => ok_json(AgingReportDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::GetApAging { as_of_ms } => match get_ap_aging(db, bid, as_of_ms) {
            Ok(v) => ok_json(AgingReportDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::ListBankAccounts => match list_bank_accounts(db, bid) {
            Ok(v) => ok_json(v.into_iter().map(BankAccountDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::RecordCashBankTransfer {
            from_account_id,
            to_account_id,
            amount_minor,
            tx_date_ms,
            description,
            idempotency_key,
        } => {
            let from_id = match parse_uuid(&from_account_id, "from_account_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let to_id = match parse_uuid(&to_account_id, "to_account_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match record_cash_bank_transfer(
                db,
                bid,
                from_id,
                to_id,
                amount_minor,
                tx_date_ms,
                &description,
                idempotency_key.as_deref(),
            ) {
                Ok(v) => ok_json(JournalEntryDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::ImportBankStatementLines {
            bank_account_id,
            statement_name,
            lines,
        } => {
            let ba_id = match parse_uuid(&bank_account_id, "bank_account_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let inputs: Vec<BankStatementLineInput> = lines
                .into_iter()
                .map(|l| BankStatementLineInput {
                    tx_date_ms: l.tx_date_ms,
                    description: l.description,
                    amount_minor: l.amount_minor,
                    external_ref: l.external_ref,
                })
                .collect();
            match import_bank_statement_lines(db, bid, ba_id, &statement_name, &inputs) {
                Ok(count) => ok_json(count),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::ListBankStatementLines { bank_account_id } => {
            let ba_id = match parse_uuid(&bank_account_id, "bank_account_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match list_bank_statement_lines(db, ba_id) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(BankStatementLineDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::MatchBankStatementLine {
            statement_line_id,
            journal_entry_id,
        } => {
            let sl_id = match parse_uuid(&statement_line_id, "statement_line_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let je_id = match parse_uuid(&journal_entry_id, "journal_entry_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match match_bank_statement_line(db, sl_id, je_id) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::ListExpenses => match list_expenses(db, bid) {
            Ok(v) => ok_json(v.into_iter().map(ExpenseDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        AccountingCommand::CreateAndPostExpense {
            expense_account_id,
            payment_account_id,
            description,
            amount_minor,
            tax_minor,
            expense_date_ms,
            idempotency_key,
            notes,
        } => {
            let exp_id = match parse_uuid(&expense_account_id, "expense_account_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let pay_id = match parse_uuid(&payment_account_id, "payment_account_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match create_and_post_expense(
                db,
                bid,
                exp_id,
                pay_id,
                &description,
                currency_code,
                amount_minor,
                tax_minor,
                expense_date_ms,
                idempotency_key.as_deref(),
                notes.as_deref(),
            ) {
                Ok(v) => ok_json(ExpenseDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetInventoryValuation => {
            match get_inventory_valuation_summary(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(ProductValuationDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetInventoryValuationLayers { product_id } => {
            let pid = match product_id {
                Some(ref s) if !s.trim().is_empty() => match EntityId::parse_str(s.trim()) {
                    Ok(id) => Some(id),
                    Err(e) => {
                        return Some(err_json(
                            STATUS_BAD_REQUEST,
                            "INVALID_ID",
                            format!("Invalid product_id: {e}"),
                        ));
                    }
                },
                _ => None,
            };
            match get_inventory_valuation_layers(db, bid, pid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(ValuationLayerDetailDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetWarehouseValuation => {
            match get_warehouse_valuation_summary(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(WarehouseValuationDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetFifoLayerTransfers => {
            #[derive(Serialize)]
            struct Dto {
                transfer_doc_no: String,
                from_warehouse_code: String,
                to_warehouse_code: String,
                sku: String,
                product_name: String,
                source_layer_id: String,
                dest_layer_id: String,
                qty_transferred_scaled: i64,
                unit_cost_minor: i64,
                currency_code: String,
                transferred_at_ms: i64,
                source_movement_ref: String,
            }
            match axion_storage::get_fifo_layer_transfers(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            transfer_doc_no: r.transfer_doc_no,
                            from_warehouse_code: r.from_warehouse_code,
                            to_warehouse_code: r.to_warehouse_code,
                            sku: r.sku,
                            product_name: r.product_name,
                            source_layer_id: r.source_layer_id,
                            dest_layer_id: r.dest_layer_id,
                            qty_transferred_scaled: r.qty_transferred_scaled,
                            unit_cost_minor: r.unit_cost_minor,
                            currency_code: r.currency_code,
                            transferred_at_ms: r.transferred_at_ms,
                            source_movement_ref: r.source_movement_ref,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetFifoLayerConsumptions => {
            #[derive(Serialize)]
            struct Dto {
                consumption_id: String,
                fulfilment_doc_no: String,
                so_doc_no: String,
                sku: String,
                product_name: String,
                warehouse_code: String,
                layer_id: String,
                qty_consumed_scaled: i64,
                unit_cost_minor: i64,
                cogs_minor: i64,
                currency_code: String,
                consumed_at_ms: i64,
            }
            match axion_storage::get_fifo_layer_consumptions(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            consumption_id: r.consumption_id,
                            fulfilment_doc_no: r.fulfilment_doc_no,
                            so_doc_no: r.so_doc_no,
                            sku: r.sku,
                            product_name: r.product_name,
                            warehouse_code: r.warehouse_code,
                            layer_id: r.layer_id,
                            qty_consumed_scaled: r.qty_consumed_scaled,
                            unit_cost_minor: r.unit_cost_minor,
                            cogs_minor: r.cogs_minor,
                            currency_code: r.currency_code,
                            consumed_at_ms: r.consumed_at_ms,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetFifoLayerReturns => {
            #[derive(Serialize)]
            struct Dto {
                return_doc_no: String,
                fulfilment_doc_no: String,
                customer_name: String,
                sku: String,
                product_name: String,
                layer_id: String,
                warehouse_code: String,
                returned_qty_scaled: i64,
                restocked: bool,
                restored_qty_scaled: i64,
                restored_cost_minor: i64,
                currency_code: String,
                returned_at_ms: i64,
            }
            match axion_storage::get_fifo_layer_returns(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            return_doc_no: r.return_doc_no,
                            fulfilment_doc_no: r.fulfilment_doc_no,
                            customer_name: r.customer_name,
                            sku: r.sku,
                            product_name: r.product_name,
                            layer_id: r.layer_id,
                            warehouse_code: r.warehouse_code,
                            returned_qty_scaled: r.returned_qty_scaled,
                            restocked: r.restocked,
                            restored_qty_scaled: r.restored_qty_scaled,
                            restored_cost_minor: r.restored_cost_minor,
                            currency_code: r.currency_code,
                            returned_at_ms: r.returned_at_ms,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        AccountingCommand::GetBiDashboardSummary { from_ms, to_ms } => {
            match get_bi_dashboard_summary(db, bid, from_ms, to_ms) {
                Ok(v) => ok_json(BiDashboardDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
    };

    let _ = (STATUS_OK, STATUS_ERROR);
    Some(res)
}
