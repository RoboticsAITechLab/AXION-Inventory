namespace Axion.Services;

/// <summary>
/// Async application service for Phase 6 Double-Entry Accounting, Financial Statements,
/// AR/AP Aging, Cash &amp; Bank, Expenses, Periods, and Executive BI.
/// Routes exclusively through Rust FFI; never accesses SQLite directly.
/// </summary>
public sealed class AccountingService
{
    private readonly CatalogService _session;

    public AccountingService(CatalogService session)
    {
        _session = session;
    }

    public Task<CoreResult<BiDashboardDto>> GetBiSummaryAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BiDashboardDto>(new { op = "get_bi_dashboard_summary" }, ct);

    public Task<CoreResult<List<AccountDto>>> ListAccountsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<AccountDto>>(new { op = "list_accounts" }, ct);

    public Task<CoreResult<AccountDto>> CreateAccountAsync(
        string code,
        string name,
        string accountType,
        string? description = null,
        long openingBalanceMinor = 0,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<AccountDto>(new
        {
            op = "create_account",
            code,
            name,
            account_type = accountType,
            description,
            opening_balance_minor = openingBalanceMinor
        }, ct);

    public Task<CoreResult<List<AccountingPeriodDto>>> ListPeriodsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<AccountingPeriodDto>>(new { op = "list_accounting_periods" }, ct);

    public Task<CoreResult<bool>> SetPeriodStatusAsync(string id, string status, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "set_accounting_period_status", id, status }, ct);

    public Task<CoreResult<List<JournalEntryDto>>> ListJournalEntriesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<JournalEntryDto>>(new { op = "list_journal_entries" }, ct);

    public Task<CoreResult<List<JournalLineDto>>> GetJournalLinesAsync(string entryId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<JournalLineDto>>(new { op = "get_journal_entry_lines", entry_id = entryId }, ct);

    public Task<CoreResult<JournalEntryDto>> CreateAndPostJournalAsync(
        long entryDateMs,
        string description,
        string debitAccountId,
        string creditAccountId,
        long amountMinor,
        string idempotencyKey,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new
        {
            op = "create_and_post_journal",
            entry_date_ms = entryDateMs,
            description,
            source_type = "MANUAL",
            idempotency_key = idempotencyKey,
            lines = new object[]
            {
                new { account_id = debitAccountId, debit_minor = amountMinor, credit_minor = 0L },
                new { account_id = creditAccountId, debit_minor = 0L, credit_minor = amountMinor }
            }
        }, ct);

    public Task<CoreResult<JournalEntryDto>> ReverseJournalEntryAsync(
        string entryId,
        string reason,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new
        {
            op = "reverse_journal_entry",
            entry_id = entryId,
            reversal_date_ms = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),
            reason
        }, ct);

    public Task<CoreResult<GeneralLedgerDto>> GetGeneralLedgerAsync(string accountId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<GeneralLedgerDto>(new { op = "get_general_ledger", account_id = accountId }, ct);

    public Task<CoreResult<TrialBalanceDto>> GetTrialBalanceAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<TrialBalanceDto>(new { op = "get_trial_balance" }, ct);

    public Task<CoreResult<ProfitAndLossDto>> GetProfitAndLossAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ProfitAndLossDto>(new { op = "get_profit_and_loss" }, ct);

    public Task<CoreResult<BalanceSheetDto>> GetBalanceSheetAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BalanceSheetDto>(new { op = "get_balance_sheet" }, ct);

    public Task<CoreResult<AgingReportDto>> GetArAgingAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<AgingReportDto>(new
        {
            op = "get_ar_aging",
            as_of_ms = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()
        }, ct);

    public Task<CoreResult<AgingReportDto>> GetApAgingAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<AgingReportDto>(new
        {
            op = "get_ap_aging",
            as_of_ms = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()
        }, ct);

    public Task<CoreResult<List<BankAccountDto>>> ListBankAccountsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<BankAccountDto>>(new { op = "list_bank_accounts" }, ct);

    public Task<CoreResult<JournalEntryDto>> TransferCashBankAsync(
        string fromAccountId,
        string toAccountId,
        long amountMinor,
        string description,
        string idempotencyKey,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new
        {
            op = "record_cash_bank_transfer",
            from_account_id = fromAccountId,
            to_account_id = toAccountId,
            amount_minor = amountMinor,
            tx_date_ms = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),
            description,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<List<ExpenseDto>>> ListExpensesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<ExpenseDto>>(new { op = "list_expenses" }, ct);

    public Task<CoreResult<List<ProductValuationDto>>> GetInventoryValuationAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<ProductValuationDto>>(new { op = "get_inventory_valuation" }, ct);

    public Task<CoreResult<List<ValuationLayerDetailDto>>> GetInventoryValuationLayersAsync(
        string? productId = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<ValuationLayerDetailDto>>(
            new { op = "get_inventory_valuation_layers", product_id = productId }, ct);

    public Task<CoreResult<List<WarehouseValuationDto>>> GetWarehouseValuationAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<WarehouseValuationDto>>(new { op = "get_warehouse_valuation" }, ct);

    public Task<CoreResult<List<FifoLayerTransferReportDto>>> GetFifoLayerTransfersAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<FifoLayerTransferReportDto>>(new { op = "get_fifo_layer_transfers" }, ct);

    public Task<CoreResult<List<FifoLayerConsumptionReportDto>>> GetFifoLayerConsumptionsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<FifoLayerConsumptionReportDto>>(new { op = "get_fifo_layer_consumptions" }, ct);

    public Task<CoreResult<List<FifoLayerReturnReportDto>>> GetFifoLayerReturnsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<FifoLayerReturnReportDto>>(new { op = "get_fifo_layer_returns" }, ct);

    public Task<CoreResult<ExpenseDto>> CreateAndPostExpenseAsync(
        string expenseAccountId,
        string paymentAccountId,
        string description,
        long amountMinor,
        long taxMinor,
        string idempotencyKey,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ExpenseDto>(new
        {
            op = "create_and_post_expense",
            expense_account_id = expenseAccountId,
            payment_account_id = paymentAccountId,
            description,
            amount_minor = amountMinor,
            tax_minor = taxMinor,
            expense_date_ms = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<GstSummaryDto>> GetGstSummaryAsync(long? fromMs = null, long? toMs = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<GstSummaryDto>(new { op = "get_gst_summary", from_ms = fromMs, to_ms = toMs }, ct);

    public Task<CoreResult<JournalEntryDto>> PostSalesInvoiceToGlAsync(string invoiceId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new { op = "post_sales_invoice_to_gl", invoice_id = invoiceId }, ct);

    public Task<CoreResult<JournalEntryDto>> PostPurchaseInvoiceToGlAsync(string purchaseInvoiceId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new { op = "post_purchase_invoice_to_gl", purchase_invoice_id = purchaseInvoiceId }, ct);

    public Task<CoreResult<JournalEntryDto>> PostSalesPaymentToGlAsync(string paymentId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new { op = "post_sales_payment_to_gl", payment_id = paymentId }, ct);

    public Task<CoreResult<JournalEntryDto>> PostSupplierPaymentToGlAsync(string supplierPaymentId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new { op = "post_supplier_payment_to_gl", supplier_payment_id = supplierPaymentId }, ct);

    public Task<CoreResult<JournalEntryDto>> PostCogsForFulfilmentToGlAsync(string fulfilmentId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new { op = "post_cogs_for_fulfilment_to_gl", fulfilment_id = fulfilmentId }, ct);

    public Task<CoreResult<JournalEntryDto>> PostSalesReturnToGlAsync(string returnId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new { op = "post_sales_return_to_gl", return_id = returnId }, ct);

    public Task<CoreResult<JournalEntryDto>> PostPurchaseReturnToGlAsync(string purchaseReturnId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<JournalEntryDto>(new { op = "post_purchase_return_to_gl", purchase_return_id = purchaseReturnId }, ct);

    public Task<CoreResult<AccountingSettingsDto>> GetAccountingSettingsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<AccountingSettingsDto>(new { op = "get_accounting_settings" }, ct);

    public Task<CoreResult<AccountingSettingsDto>> SaveAccountingSettingsAsync(bool autoPostGl, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<AccountingSettingsDto>(new { op = "save_accounting_settings", auto_post_gl = autoPostGl }, ct);

    public Task<CoreResult<CashFlowStatementDto>> GetCashFlowAsync(long? fromMs = null, long? toMs = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CashFlowStatementDto>(new { op = "get_cash_flow_statement", from_ms = fromMs, to_ms = toMs }, ct);

    public Task<CoreResult<string?>> SetProductHsnSacAsync(string productId, string? hsnSacCode, string? description, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string?>(new
        {
            op = "set_product_hsn_sac",
            product_id = productId,
            hsn_sac_code = hsnSacCode,
            description
        }, ct);

    public Task<CoreResult<List<ProductHsnSacDto>>> ListProductHsnSacAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<ProductHsnSacDto>>(new { op = "list_product_hsn_sac" }, ct);

    public Task<CoreResult<List<HsnSacSummaryRowDto>>> GetHsnSacOutwardSummaryAsync(long? fromMs = null, long? toMs = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<HsnSacSummaryRowDto>>(new { op = "get_hsn_sac_outward_summary", from_ms = fromMs, to_ms = toMs }, ct);
}

public sealed record AccountingSettingsDto(
    [property: System.Text.Json.Serialization.JsonPropertyName("auto_post_gl")] bool AutoPostGl);
