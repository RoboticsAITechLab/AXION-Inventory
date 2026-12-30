using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services;

public sealed class AccountDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("description")] public string? Description { get; set; }
    [JsonPropertyName("account_type")] public string AccountType { get; set; } = "";
    [JsonPropertyName("normal_balance")] public string NormalBalance { get; set; } = "";
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "USD";
    [JsonPropertyName("opening_balance_minor")] public long OpeningBalanceMinor { get; set; }
    [JsonPropertyName("is_system")] public bool IsSystem { get; set; }
    [JsonPropertyName("is_active")] public bool IsActive { get; set; }

    public string DisplayLabel => $"{Code} — {Name}";
}

public sealed class AccountingPeriodDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("start_date_ms")] public long StartDateMs { get; set; }
    [JsonPropertyName("end_date_ms")] public long EndDateMs { get; set; }
    [JsonPropertyName("status")] public string Status { get; set; } = "OPEN";

    public string StartDisplay => DateTimeOffset.FromUnixTimeMilliseconds(StartDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    public string EndDisplay => DateTimeOffset.FromUnixTimeMilliseconds(EndDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
}

public sealed class JournalEntryDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("doc_number")] public string DocNumber { get; set; } = "";
    [JsonPropertyName("entry_date_ms")] public long EntryDateMs { get; set; }
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("source_type")] public string SourceType { get; set; } = "";
    [JsonPropertyName("source_id")] public string? SourceId { get; set; }
    [JsonPropertyName("description")] public string Description { get; set; } = "";
    [JsonPropertyName("total_minor")] public long TotalMinor { get; set; }

    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(EntryDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    public string TotalDisplay => AccountingFormat.Money(TotalMinor);
}

public sealed class JournalLineDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("account_code")] public string AccountCode { get; set; } = "";
    [JsonPropertyName("account_name")] public string AccountName { get; set; } = "";
    [JsonPropertyName("debit_minor")] public long DebitMinor { get; set; }
    [JsonPropertyName("credit_minor")] public long CreditMinor { get; set; }
    [JsonPropertyName("memo")] public string? Memo { get; set; }

    public string DebitDisplay => DebitMinor > 0 ? AccountingFormat.Money(DebitMinor) : "";
    public string CreditDisplay => CreditMinor > 0 ? AccountingFormat.Money(CreditMinor) : "";
}

public sealed class GeneralLedgerRowDto
{
    [JsonPropertyName("doc_number")] public string DocNumber { get; set; } = "";
    [JsonPropertyName("entry_date_ms")] public long EntryDateMs { get; set; }
    [JsonPropertyName("source_type")] public string SourceType { get; set; } = "";
    [JsonPropertyName("source_id")] public string? SourceId { get; set; }
    [JsonPropertyName("description")] public string Description { get; set; } = "";
    [JsonPropertyName("debit_minor")] public long DebitMinor { get; set; }
    [JsonPropertyName("credit_minor")] public long CreditMinor { get; set; }
    [JsonPropertyName("running_balance_minor")] public long RunningBalanceMinor { get; set; }

    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(EntryDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    public string DebitDisplay => DebitMinor > 0 ? AccountingFormat.Money(DebitMinor) : "";
    public string CreditDisplay => CreditMinor > 0 ? AccountingFormat.Money(CreditMinor) : "";
    public string BalanceDisplay => AccountingFormat.Money(RunningBalanceMinor);
}

public sealed class GeneralLedgerDto
{
    [JsonPropertyName("account_code")] public string AccountCode { get; set; } = "";
    [JsonPropertyName("account_name")] public string AccountName { get; set; } = "";
    [JsonPropertyName("opening_balance_minor")] public long OpeningBalanceMinor { get; set; }
    [JsonPropertyName("closing_balance_minor")] public long ClosingBalanceMinor { get; set; }
    [JsonPropertyName("rows")] public List<GeneralLedgerRowDto> Rows { get; set; } = [];
}

public sealed class TrialBalanceRowDto
{
    [JsonPropertyName("account_code")] public string AccountCode { get; set; } = "";
    [JsonPropertyName("account_name")] public string AccountName { get; set; } = "";
    [JsonPropertyName("account_type")] public string AccountType { get; set; } = "";
    [JsonPropertyName("debit_minor")] public long DebitMinor { get; set; }
    [JsonPropertyName("credit_minor")] public long CreditMinor { get; set; }

    public string DebitDisplay => DebitMinor > 0 ? AccountingFormat.Money(DebitMinor) : "";
    public string CreditDisplay => CreditMinor > 0 ? AccountingFormat.Money(CreditMinor) : "";
}

public sealed class TrialBalanceDto
{
    [JsonPropertyName("rows")] public List<TrialBalanceRowDto> Rows { get; set; } = [];
    [JsonPropertyName("total_debit_minor")] public long TotalDebitMinor { get; set; }
    [JsonPropertyName("total_credit_minor")] public long TotalCreditMinor { get; set; }
    [JsonPropertyName("is_balanced")] public bool IsBalanced { get; set; }
}

public sealed class StatementLineDto
{
    [JsonPropertyName("account_code")] public string AccountCode { get; set; } = "";
    [JsonPropertyName("account_name")] public string AccountName { get; set; } = "";
    [JsonPropertyName("amount_minor")] public long AmountMinor { get; set; }

    public string AmountDisplay => AccountingFormat.Money(AmountMinor);
}

public sealed class ProfitAndLossDto
{
    [JsonPropertyName("revenue_lines")] public List<StatementLineDto> RevenueLines { get; set; } = [];
    [JsonPropertyName("expense_lines")] public List<StatementLineDto> ExpenseLines { get; set; } = [];
    [JsonPropertyName("total_revenue_minor")] public long TotalRevenueMinor { get; set; }
    [JsonPropertyName("total_expense_minor")] public long TotalExpenseMinor { get; set; }
    [JsonPropertyName("net_profit_minor")] public long NetProfitMinor { get; set; }
}

public sealed class BalanceSheetDto
{
    [JsonPropertyName("asset_lines")] public List<StatementLineDto> AssetLines { get; set; } = [];
    [JsonPropertyName("liability_lines")] public List<StatementLineDto> LiabilityLines { get; set; } = [];
    [JsonPropertyName("equity_lines")] public List<StatementLineDto> EquityLines { get; set; } = [];
    [JsonPropertyName("total_assets_minor")] public long TotalAssetsMinor { get; set; }
    [JsonPropertyName("total_liabilities_minor")] public long TotalLiabilitiesMinor { get; set; }
    [JsonPropertyName("total_equity_minor")] public long TotalEquityMinor { get; set; }
    [JsonPropertyName("is_balanced")] public bool IsBalanced { get; set; }
}

public sealed class AgingInvoiceRowDto
{
    [JsonPropertyName("doc_number")] public string DocNumber { get; set; } = "";
    [JsonPropertyName("party_name")] public string PartyName { get; set; } = "";
    [JsonPropertyName("overdue_days")] public long OverdueDays { get; set; }
    [JsonPropertyName("bucket")] public string Bucket { get; set; } = "";
    [JsonPropertyName("outstanding_minor")] public long OutstandingMinor { get; set; }

    public string OutstandingDisplay => AccountingFormat.Money(OutstandingMinor);
}

public sealed class AgingReportDto
{
    [JsonPropertyName("current_minor")] public long CurrentMinor { get; set; }
    [JsonPropertyName("days_1_30_minor")] public long Days1To30Minor { get; set; }
    [JsonPropertyName("days_31_60_minor")] public long Days31To60Minor { get; set; }
    [JsonPropertyName("days_61_90_minor")] public long Days61To90Minor { get; set; }
    [JsonPropertyName("over_90_minor")] public long Over90Minor { get; set; }
    [JsonPropertyName("total_outstanding_minor")] public long TotalOutstandingMinor { get; set; }
    [JsonPropertyName("rows")] public List<AgingInvoiceRowDto> Rows { get; set; } = [];
}

public sealed class BankAccountDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("account_id")] public string AccountId { get; set; } = "";
    [JsonPropertyName("account_code")] public string AccountCode { get; set; } = "";
    [JsonPropertyName("account_kind")] public string AccountKind { get; set; } = "";
    [JsonPropertyName("display_name")] public string DisplayName { get; set; } = "";
    [JsonPropertyName("current_balance_minor")] public long CurrentBalanceMinor { get; set; }

    public string BalanceDisplay => AccountingFormat.Money(CurrentBalanceMinor);
}

public sealed class ExpenseDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("doc_number")] public string DocNumber { get; set; } = "";
    [JsonPropertyName("description")] public string Description { get; set; } = "";
    [JsonPropertyName("expense_account_name")] public string ExpenseAccountName { get; set; } = "";
    [JsonPropertyName("payment_account_name")] public string PaymentAccountName { get; set; } = "";
    [JsonPropertyName("amount_minor")] public long AmountMinor { get; set; }
    [JsonPropertyName("tax_minor")] public long TaxMinor { get; set; }
    [JsonPropertyName("total_minor")] public long TotalMinor { get; set; }
    [JsonPropertyName("expense_date_ms")] public long ExpenseDateMs { get; set; }
    [JsonPropertyName("status")] public string Status { get; set; } = "";

    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(ExpenseDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    public string TotalDisplay => AccountingFormat.Money(TotalMinor);
}

public sealed class BiDashboardDto
{
    [JsonPropertyName("total_sales_invoiced_minor")] public long TotalSalesInvoicedMinor { get; set; }
    [JsonPropertyName("total_ar_outstanding_minor")] public long TotalArOutstandingMinor { get; set; }
    [JsonPropertyName("total_ap_outstanding_minor")] public long TotalApOutstandingMinor { get; set; }
    [JsonPropertyName("total_expenses_minor")] public long TotalExpensesMinor { get; set; }
    [JsonPropertyName("net_profit_minor")] public long NetProfitMinor { get; set; }
    [JsonPropertyName("total_cash_bank_minor")] public long TotalCashBankMinor { get; set; }
    [JsonPropertyName("posted_journal_count")] public long PostedJournalCount { get; set; }
    [JsonPropertyName("open_period_count")] public long OpenPeriodCount { get; set; }
    [JsonPropertyName("unmatched_bank_lines")] public long UnmatchedBankLines { get; set; }
}

public sealed class ProductValuationDto
{
    [JsonPropertyName("product_id")] public string ProductId { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("qty_remaining_scaled")] public long QtyRemainingScaled { get; set; }
    [JsonPropertyName("fifo_value_minor")] public long FifoValueMinor { get; set; }
    [JsonPropertyName("wac_unit_cost_minor")] public long WacUnitCostMinor { get; set; }

    public string QtyDisplay => (QtyRemainingScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string FifoValueDisplay => AccountingFormat.Money(FifoValueMinor);
    public string WacUnitCostDisplay => AccountingFormat.Money(WacUnitCostMinor);
}

public sealed class ValuationLayerDetailDto
{
    [JsonPropertyName("layer_id")] public string LayerId { get; set; } = "";
    [JsonPropertyName("product_id")] public string ProductId { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("source_ref")] public string SourceRef { get; set; } = "";
    [JsonPropertyName("source_type")] public string SourceType { get; set; } = "";
    [JsonPropertyName("received_at_ms")] public long ReceivedAtMs { get; set; }
    [JsonPropertyName("qty_received_scaled")] public long QtyReceivedScaled { get; set; }
    [JsonPropertyName("qty_remaining_scaled")] public long QtyRemainingScaled { get; set; }
    [JsonPropertyName("unit_cost_minor")] public long UnitCostMinor { get; set; }
    [JsonPropertyName("remaining_value_minor")] public long RemainingValueMinor { get; set; }
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "";
    [JsonPropertyName("warehouse_scope")] public string WarehouseScope { get; set; } = "";

    public string ReceivedDateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(ReceivedAtMs).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
    public string QtyReceivedDisplay => (QtyReceivedScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string QtyRemainingDisplay => (QtyRemainingScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string UnitCostDisplay => AccountingFormat.Money(UnitCostMinor);
    public string RemainingValueDisplay => AccountingFormat.Money(RemainingValueMinor);
}

public sealed class WarehouseValuationDto
{
    [JsonPropertyName("warehouse_id")] public string WarehouseId { get; set; } = "";
    [JsonPropertyName("warehouse_code")] public string WarehouseCode { get; set; } = "";
    [JsonPropertyName("warehouse_name")] public string WarehouseName { get; set; } = "";
    [JsonPropertyName("total_qty_scaled")] public long TotalQtyScaled { get; set; }
    [JsonPropertyName("wac_value_minor")] public long WacValueMinor { get; set; }
    [JsonPropertyName("product_count")] public long ProductCount { get; set; }
    [JsonPropertyName("unvalued_product_count")] public long UnvaluedProductCount { get; set; }
    [JsonPropertyName("valuation_basis")] public string ValuationBasis { get; set; } = "";

    public string TotalQtyDisplay => (TotalQtyScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string WacValueDisplay => AccountingFormat.Money(WacValueMinor);
}

public sealed class FifoLayerTransferReportDto
{
    [JsonPropertyName("transfer_doc_no")] public string TransferDocNo { get; set; } = "";
    [JsonPropertyName("from_warehouse_code")] public string FromWarehouseCode { get; set; } = "";
    [JsonPropertyName("to_warehouse_code")] public string ToWarehouseCode { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("product_name")] public string ProductName { get; set; } = "";
    [JsonPropertyName("source_layer_id")] public string SourceLayerId { get; set; } = "";
    [JsonPropertyName("dest_layer_id")] public string DestLayerId { get; set; } = "";
    [JsonPropertyName("qty_transferred_scaled")] public long QtyTransferredScaled { get; set; }
    [JsonPropertyName("unit_cost_minor")] public long UnitCostMinor { get; set; }
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "";
    [JsonPropertyName("transferred_at_ms")] public long TransferredAtMs { get; set; }
    [JsonPropertyName("source_movement_ref")] public string SourceMovementRef { get; set; } = "";

    public string QtyDisplay => (QtyTransferredScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string UnitCostDisplay => AccountingFormat.Money(UnitCostMinor);
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(TransferredAtMs).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public sealed class FifoLayerConsumptionReportDto
{
    [JsonPropertyName("consumption_id")] public string ConsumptionId { get; set; } = "";
    [JsonPropertyName("fulfilment_doc_no")] public string FulfilmentDocNo { get; set; } = "";
    [JsonPropertyName("so_doc_no")] public string SoDocNo { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("product_name")] public string ProductName { get; set; } = "";
    [JsonPropertyName("warehouse_code")] public string WarehouseCode { get; set; } = "";
    [JsonPropertyName("layer_id")] public string LayerId { get; set; } = "";
    [JsonPropertyName("qty_consumed_scaled")] public long QtyConsumedScaled { get; set; }
    [JsonPropertyName("unit_cost_minor")] public long UnitCostMinor { get; set; }
    [JsonPropertyName("cogs_minor")] public long CogsMinor { get; set; }
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "";
    [JsonPropertyName("consumed_at_ms")] public long ConsumedAtMs { get; set; }

    public string QtyDisplay => (QtyConsumedScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string UnitCostDisplay => AccountingFormat.Money(UnitCostMinor);
    public string CogsDisplay => AccountingFormat.Money(CogsMinor);
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(ConsumedAtMs).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public sealed class FifoLayerReturnReportDto
{
    [JsonPropertyName("return_doc_no")] public string ReturnDocNo { get; set; } = "";
    [JsonPropertyName("fulfilment_doc_no")] public string FulfilmentDocNo { get; set; } = "";
    [JsonPropertyName("customer_name")] public string CustomerName { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("product_name")] public string ProductName { get; set; } = "";
    [JsonPropertyName("layer_id")] public string LayerId { get; set; } = "";
    [JsonPropertyName("warehouse_code")] public string WarehouseCode { get; set; } = "";
    [JsonPropertyName("returned_qty_scaled")] public long ReturnedQtyScaled { get; set; }
    [JsonPropertyName("restocked")] public bool Restocked { get; set; }
    [JsonPropertyName("restored_qty_scaled")] public long RestoredQtyScaled { get; set; }
    [JsonPropertyName("restored_cost_minor")] public long RestoredCostMinor { get; set; }
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "";
    [JsonPropertyName("returned_at_ms")] public long ReturnedAtMs { get; set; }

    public string ReturnedQtyDisplay => (ReturnedQtyScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string RestockedDisplay => Restocked ? "Restocked" : "Non-Restocked";
    public string RestoredQtyDisplay => (RestoredQtyScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string RestoredCostDisplay => AccountingFormat.Money(RestoredCostMinor);
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(ReturnedAtMs).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public static class AccountingFormat
{
    public static string Money(long minor) => ActiveCurrencyContext.FormatMinor(minor);
}

public sealed record GstSummaryDto(
    [property: JsonPropertyName("from_ms")] long? FromMs,
    [property: JsonPropertyName("to_ms")] long? ToMs,
    [property: JsonPropertyName("outward_invoice_count")] long OutwardInvoiceCount,
    [property: JsonPropertyName("outward_taxable_minor")] long OutwardTaxableMinor,
    [property: JsonPropertyName("output_tax_minor")] long OutputTaxMinor,
    [property: JsonPropertyName("inward_invoice_count")] long InwardInvoiceCount,
    [property: JsonPropertyName("inward_taxable_minor")] long InwardTaxableMinor,
    [property: JsonPropertyName("input_tax_minor")] long InputTaxMinor,
    [property: JsonPropertyName("net_tax_liability_minor")] long NetTaxLiabilityMinor,
    [property: JsonPropertyName("gl_output_tax_minor")] long GlOutputTaxMinor,
    [property: JsonPropertyName("gl_input_tax_minor")] long GlInputTaxMinor,
    [property: JsonPropertyName("is_reconciled")] bool IsReconciled,
    [property: JsonPropertyName("basis_note")] string BasisNote)
{
    public string OutwardTaxableDisplay => AccountingFormat.Money(OutwardTaxableMinor);
    public string OutputTaxDisplay => AccountingFormat.Money(OutputTaxMinor);
    public string InwardTaxableDisplay => AccountingFormat.Money(InwardTaxableMinor);
    public string InputTaxDisplay => AccountingFormat.Money(InputTaxMinor);
    public string NetLiabilityDisplay => AccountingFormat.Money(NetTaxLiabilityMinor);
    public string GlOutputTaxDisplay => AccountingFormat.Money(GlOutputTaxMinor);
    public string GlInputTaxDisplay => AccountingFormat.Money(GlInputTaxMinor);
    public string ReconciliationDisplay => IsReconciled ? "RECONCILED WITH GL" : "VARIANCE DETECTED";
}

public sealed record CashFlowStatementDto(
    [property: JsonPropertyName("total_inflow_minor")] long TotalInflowMinor,
    [property: JsonPropertyName("total_outflow_minor")] long TotalOutflowMinor,
    [property: JsonPropertyName("net_cash_movement_minor")] long NetCashMovementMinor);

public sealed record ProductHsnSacDto(
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("hsn_sac_code")] string? HsnSacCode,
    [property: JsonPropertyName("description")] string? Description)
{
    public string CodeDisplay => string.IsNullOrWhiteSpace(HsnSacCode) ? "UNCLASSIFIED" : HsnSacCode;
    public string Label => $"{Sku} — {ProductName} ({CodeDisplay})";
}

public sealed record HsnSacSummaryRowDto(
    [property: JsonPropertyName("hsn_sac_code")] string HsnSacCode,
    [property: JsonPropertyName("description")] string? Description,
    [property: JsonPropertyName("line_count")] long LineCount,
    [property: JsonPropertyName("total_qty_scaled")] long TotalQtyScaled,
    [property: JsonPropertyName("taxable_minor")] long TaxableMinor,
    [property: JsonPropertyName("tax_minor")] long TaxMinor,
    [property: JsonPropertyName("total_minor")] long TotalMinor)
{
    public string QtyDisplay => (TotalQtyScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string TaxableDisplay => AccountingFormat.Money(TaxableMinor);
    public string TaxDisplay => AccountingFormat.Money(TaxMinor);
    public string TotalDisplay => AccountingFormat.Money(TotalMinor);
}
