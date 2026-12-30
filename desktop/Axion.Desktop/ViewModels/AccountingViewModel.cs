using System.Collections.ObjectModel;
using System.Globalization;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// ViewModel for Phase 6 Double-Entry Accounting, Financial Statements, AR/AP,
/// Cash &amp; Bank, Expenses, Periods, and Executive BI.
/// </summary>
public sealed partial class AccountingViewModel : ObservableObject
{
    private readonly AccountingService _service;

    public ObservableCollection<AccountDto> Accounts { get; } = [];
    public ObservableCollection<AccountDto> FilteredAccounts { get; } = [];
    public ObservableCollection<AccountDto> ExpenseAccounts { get; } = [];
    public ObservableCollection<AccountingPeriodDto> Periods { get; } = [];
    public ObservableCollection<JournalEntryDto> JournalEntries { get; } = [];
    public ObservableCollection<JournalEntryDto> FilteredJournalEntries { get; } = [];
    public ObservableCollection<GeneralLedgerRowDto> LedgerRows { get; } = [];
    public ObservableCollection<TrialBalanceRowDto> TrialBalanceRows { get; } = [];
    public ObservableCollection<StatementLineDto> RevenueLines { get; } = [];
    public ObservableCollection<StatementLineDto> ExpenseLines { get; } = [];
    public ObservableCollection<StatementLineDto> AssetLines { get; } = [];
    public ObservableCollection<StatementLineDto> LiabilityLines { get; } = [];
    public ObservableCollection<StatementLineDto> EquityLines { get; } = [];
    public ObservableCollection<AgingInvoiceRowDto> ArAgingRows { get; } = [];
    public ObservableCollection<AgingInvoiceRowDto> ApAgingRows { get; } = [];
    public ObservableCollection<BankAccountDto> BankAccounts { get; } = [];
    public ObservableCollection<ExpenseDto> Expenses { get; } = [];
    public ObservableCollection<ProductValuationDto> Valuations { get; } = [];
    public ObservableCollection<ProductValuationDto> FilteredValuations { get; } = [];
    public ObservableCollection<ValuationLayerDetailDto> ValuationLayers { get; } = [];
    public ObservableCollection<ValuationLayerDetailDto> FilteredValuationLayers { get; } = [];
    public ObservableCollection<WarehouseValuationDto> WarehouseValuations { get; } = [];

    [ObservableProperty] private string _valuationSearchText = "";
    [ObservableProperty] private ProductValuationDto? _selectedValuationProduct;
    [ObservableProperty] private string _accountSearchText = "";
    [ObservableProperty] private string _journalSearchText = "";
    [ObservableProperty] private GstSummaryDto? _gstSummary;

    // HSN/SAC classification editor & grouped outward summary
    public ObservableCollection<ProductHsnSacDto> ProductHsnList { get; } = [];
    public ObservableCollection<HsnSacSummaryRowDto> HsnSummaryRows { get; } = [];
    [ObservableProperty] private ProductHsnSacDto? _selectedHsnProduct;
    [ObservableProperty] private string _hsnCodeText = "";
    [ObservableProperty] private string _hsnDescText = "";

    partial void OnSelectedHsnProductChanged(ProductHsnSacDto? value)
    {
        HsnCodeText = value?.HsnSacCode ?? "";
        HsnDescText = value?.Description ?? "";
    }

    [RelayCommand]
    private async Task RefreshHsnAsync()
    {
        var listRes = await _service.ListProductHsnSacAsync();
        ProductHsnList.Clear();
        if (listRes.IsSuccess && listRes.Data is not null)
        {
            foreach (var p in listRes.Data) { ProductHsnList.Add(p); }
        }
        var sumRes = await _service.GetHsnSacOutwardSummaryAsync();
        HsnSummaryRows.Clear();
        if (sumRes.IsSuccess && sumRes.Data is not null)
        {
            foreach (var r in sumRes.Data) { HsnSummaryRows.Add(r); }
        }
        StatusMessage = $"Loaded {ProductHsnList.Count} product(s) and {HsnSummaryRows.Count} HSN/SAC group(s).";
    }

    [RelayCommand]
    private async Task SaveHsnCodeAsync()
    {
        if (SelectedHsnProduct is null) { return; }
        var res = await _service.SetProductHsnSacAsync(SelectedHsnProduct.ProductId, HsnCodeText, HsnDescText);
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to save HSN/SAC code.";
            return;
        }
        StatusMessage = res.Data is null
            ? $"Cleared HSN/SAC code for {SelectedHsnProduct.Sku}."
            : $"Saved HSN/SAC '{res.Data}' for {SelectedHsnProduct.Sku}.";
        await RefreshHsnAsync();
    }

    [RelayCommand]
    private async Task ClearHsnCodeAsync()
    {
        if (SelectedHsnProduct is null) { return; }
        HsnCodeText = "";
        HsnDescText = "";
        await SaveHsnCodeAsync();
    }

    public async Task ExportHsnCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("HSN/SAC,Description,Lines,Qty,Taxable,Tax,Total");
            foreach (var r in HsnSummaryRows)
            {
                sb.AppendLine(CultureInfo.InvariantCulture, $"{CsvEsc(r.HsnSacCode)},{CsvEsc(r.Description ?? "")},{r.LineCount},{r.QtyDisplay},{CsvEsc(r.TaxableDisplay)},{CsvEsc(r.TaxDisplay)},{CsvEsc(r.TotalDisplay)}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {HsnSummaryRows.Count} HSN/SAC row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"CSV export failed: {ex.Message}";
        }
    }

    public async Task ExportHsnPdfAsync(string path)
    {
        try
        {
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateHsnSummaryPdf(
                "AXION Inventory Business",
                ActiveCurrencyContext.CurrencyCode,
                HsnSummaryRows.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported HSN/SAC Summary PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    [RelayCommand]
    private async Task RefreshGstAsync()
    {
        var res = await _service.GetGstSummaryAsync();
        if (res.IsSuccess && res.Data is not null)
        {
            GstSummary = res.Data;
            StatusMessage = $"GST summary loaded — {res.Data.ReconciliationDisplay}.";
        }
        else
        {
            StatusMessage = res.Error?.Message ?? "Failed to load GST summary.";
        }
    }

    public async Task ExportTrialBalancePdfAsync(string path)
    {
        try
        {
            var isBalanced = string.Equals(TrialBalanceStatus, "BALANCED", StringComparison.OrdinalIgnoreCase);
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateTrialBalancePdf(
                "AXION Inventory Business",
                ActiveCurrencyContext.CurrencyCode,
                isBalanced,
                TrialBalanceTotals,
                TrialBalanceTotals,
                TrialBalanceRows.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported Trial Balance PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportGstPdfAsync(string path)
    {
        if (GstSummary is null)
        {
            await RefreshGstAsync();
        }
        if (GstSummary is null)
        {
            return;
        }
        try
        {
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateGstSummaryPdf(
                "AXION Inventory Business",
                ActiveCurrencyContext.CurrencyCode,
                GstSummary);
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported GST Summary PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportProfitAndLossPdfAsync(string path)
    {
        try
        {
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateProfitAndLossPdf(
                "AXION Inventory Business",
                ActiveCurrencyContext.CurrencyCode,
                PnlRevenueDisplay,
                PnlExpenseDisplay,
                PnlNetDisplay,
                RevenueLines.ToList(),
                ExpenseLines.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported Profit & Loss PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportBalanceSheetPdfAsync(string path)
    {
        try
        {
            var isBalanced = string.Equals(BalanceSheetStatus, "BALANCED", StringComparison.OrdinalIgnoreCase);
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateBalanceSheetPdf(
                "AXION Inventory Business",
                ActiveCurrencyContext.CurrencyCode,
                isBalanced,
                BsAssetsDisplay,
                BsLiabilitiesEquityDisplay,
                AssetLines.ToList(),
                LiabilityLines.ToList(),
                EquityLines.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported Balance Sheet PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportArAgingPdfAsync(string path)
    {
        try
        {
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateAgingReportPdf(
                "AXION Inventory Business",
                "Accounts Receivable Ageing",
                ActiveCurrencyContext.CurrencyCode,
                ArAgingRows.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported AR Ageing PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportApAgingPdfAsync(string path)
    {
        try
        {
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateAgingReportPdf(
                "AXION Inventory Business",
                "Accounts Payable Ageing",
                ActiveCurrencyContext.CurrencyCode,
                ApAgingRows.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported AP Ageing PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportExpensesPdfAsync(string path)
    {
        try
        {
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateExpensesPdf(
                "AXION Inventory Business",
                ActiveCurrencyContext.CurrencyCode,
                Expenses.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported Expenses PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportCashFlowPdfAsync(string path)
    {
        try
        {
            var cfRes = await _service.GetCashFlowAsync();
            var inflows = cfRes.IsSuccess && cfRes.Data is not null ? AccountingFormat.Money(cfRes.Data.TotalInflowMinor) : AccountingFormat.Money(0);
            var outflows = cfRes.IsSuccess && cfRes.Data is not null ? AccountingFormat.Money(cfRes.Data.TotalOutflowMinor) : AccountingFormat.Money(0);
            var net = cfRes.IsSuccess && cfRes.Data is not null ? AccountingFormat.Money(cfRes.Data.NetCashMovementMinor) : AccountingFormat.Money(0);
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateCashFlowPdf(
                "AXION Inventory Business",
                ActiveCurrencyContext.CurrencyCode,
                inflows,
                outflows,
                net);
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported Cash Flow PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    public async Task ExportGeneralLedgerPdfAsync(string path)
    {
        try
        {
            var label = SelectedLedgerAccount?.DisplayLabel ?? "Selected Account";
            var bytes = Axion.Services.Documents.FinancialPdfGenerator.GenerateGeneralLedgerPdf(
                "AXION Inventory Business",
                label,
                ActiveCurrencyContext.CurrencyCode,
                LedgerClosingDisplay,
                LedgerRows.ToList());
            await System.IO.File.WriteAllBytesAsync(path, bytes);
            StatusMessage = $"Exported General Ledger PDF to {System.IO.Path.GetFileName(path)}.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"PDF export failed: {ex.Message}";
        }
    }

    partial void OnValuationSearchTextChanged(string value) => ApplyValuationFilter();
    partial void OnSelectedValuationProductChanged(ProductValuationDto? value) => ApplyValuationFilter();
    partial void OnAccountSearchTextChanged(string value) => ApplyAccountFilter();
    partial void OnJournalSearchTextChanged(string value) => ApplyJournalFilter();

    private void ApplyAccountFilter()
    {
        var q = AccountSearchText.Trim();
        FilteredAccounts.Clear();
        foreach (var a in Accounts)
        {
            if (string.IsNullOrEmpty(q) ||
                a.Code.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                a.Name.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                a.AccountType.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                FilteredAccounts.Add(a);
            }
        }
    }

    private void ApplyJournalFilter()
    {
        var q = JournalSearchText.Trim();
        FilteredJournalEntries.Clear();
        foreach (var j in JournalEntries)
        {
            if (string.IsNullOrEmpty(q) ||
                j.DocNumber.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                j.SourceType.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                j.Status.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                (j.Description?.Contains(q, StringComparison.OrdinalIgnoreCase) == true))
            {
                FilteredJournalEntries.Add(j);
            }
        }
    }

    [RelayCommand]
    private void ResetAccountSearch()
    {
        AccountSearchText = "";
        ApplyAccountFilter();
    }

    [RelayCommand]
    private void ResetJournalSearch()
    {
        JournalSearchText = "";
        ApplyJournalFilter();
    }

    public async Task ExportTrialBalanceCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("Code,Account,Type,Debit,Credit");
            foreach (var r in TrialBalanceRows)
            {
                sb.AppendLine(CultureInfo.InvariantCulture, $"{CsvEsc(r.AccountCode)},{CsvEsc(r.AccountName)},{CsvEsc(r.AccountType)},{CsvEsc(r.DebitDisplay)},{CsvEsc(r.CreditDisplay)}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {TrialBalanceRows.Count} trial balance row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"CSV export failed: {ex.Message}";
        }
    }

    public async Task ExportExpensesCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("Doc #,Date,Expense Account,Paid Via,Description,Total");
            foreach (var e in Expenses)
            {
                sb.AppendLine(CultureInfo.InvariantCulture, $"{CsvEsc(e.DocNumber)},{CsvEsc(e.DateDisplay)},{CsvEsc(e.ExpenseAccountName)},{CsvEsc(e.PaymentAccountName)},{CsvEsc(e.Description ?? "")},{CsvEsc(e.TotalDisplay)}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {Expenses.Count} expense row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            StatusMessage = $"CSV export failed: {ex.Message}";
        }
    }

    private static string CsvEsc(string value)
    {
        if (value.Contains(',') || value.Contains('"') || value.Contains('\n') || value.Contains('\r'))
        {
            return $"\"{value.Replace("\"", "\"\"")}\"";
        }
        return value;
    }

    private void ApplyValuationFilter()
    {
        var query = ValuationSearchText.Trim();
        FilteredValuations.Clear();
        foreach (var v in Valuations)
        {
            if (string.IsNullOrEmpty(query) ||
                v.Sku.Contains(query, StringComparison.OrdinalIgnoreCase) ||
                v.Name.Contains(query, StringComparison.OrdinalIgnoreCase))
            {
                FilteredValuations.Add(v);
            }
        }

        FilteredValuationLayers.Clear();
        foreach (var l in ValuationLayers)
        {
            if (SelectedValuationProduct is not null &&
                !string.Equals(l.ProductId, SelectedValuationProduct.ProductId, StringComparison.OrdinalIgnoreCase))
            {
                continue;
            }
            if (string.IsNullOrEmpty(query) ||
                l.Sku.Contains(query, StringComparison.OrdinalIgnoreCase) ||
                l.Name.Contains(query, StringComparison.OrdinalIgnoreCase) ||
                l.SourceRef.Contains(query, StringComparison.OrdinalIgnoreCase))
            {
                FilteredValuationLayers.Add(l);
            }
        }
    }

    [ObservableProperty] private string _statusMessage = "Ready";
    [ObservableProperty] private bool _isBusy;

    // BI KPIs
    [ObservableProperty] private string _salesInvoicedDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _arOutstandingDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _apOutstandingDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _expensesTotalDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _netProfitDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _cashBankTotalDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _postedJournalCount = "0";
    [ObservableProperty] private string _openPeriodCount = "0";

    // Statements KPIs
    [ObservableProperty] private string _trialBalanceStatus = "—";
    [ObservableProperty] private string _trialBalanceTotals = $"{AccountingFormat.Money(0)} / {AccountingFormat.Money(0)}";
    [ObservableProperty] private string _balanceSheetStatus = "—";
    [ObservableProperty] private string _pnlRevenueDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _pnlExpenseDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _pnlNetDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _bsAssetsDisplay = AccountingFormat.Money(0);
    [ObservableProperty] private string _bsLiabilitiesEquityDisplay = AccountingFormat.Money(0);

    // New account form
    [ObservableProperty] private string _newAccountCode = "";
    [ObservableProperty] private string _newAccountName = "";
    [ObservableProperty] private string _newAccountType = "EXPENSE";
    public string[] AccountTypes { get; } = ["ASSET", "LIABILITY", "EQUITY", "REVENUE", "EXPENSE"];

    // Quick journal form
    [ObservableProperty] private AccountDto? _journalDebitAccount;
    [ObservableProperty] private AccountDto? _journalCreditAccount;
    [ObservableProperty] private string _journalAmountText = "";
    [ObservableProperty] private string _journalDescription = "";
    [ObservableProperty] private JournalEntryDto? _selectedJournal;

    // General ledger selector
    [ObservableProperty] private AccountDto? _selectedLedgerAccount;
    [ObservableProperty] private string _ledgerClosingDisplay = AccountingFormat.Money(0);

    // Quick expense form
    [ObservableProperty] private AccountDto? _selectedExpenseAccount;
    [ObservableProperty] private AccountDto? _selectedExpensePaymentAccount;
    [ObservableProperty] private string _expenseDescription = "";
    [ObservableProperty] private string _expenseAmountText = "";
    [ObservableProperty] private string _expenseTaxText = "0";

    // Transfer form
    [ObservableProperty] private BankAccountDto? _transferFromAccount;
    [ObservableProperty] private BankAccountDto? _transferToAccount;
    [ObservableProperty] private string _transferAmountText = "";
    [ObservableProperty] private string _transferDescription = "Cash / Bank Transfer";

    public AccountingViewModel(AccountingService service)
    {
        _service = service;
        _ = RefreshAllAsync();
    }

    public Task RefreshOnNavigateAsync() => IsBusy ? Task.CompletedTask : RefreshAllAsync();

    private static bool TryParseMinor(string text, out long minor)
    {
        minor = 0;
        if (decimal.TryParse(text.Trim(), NumberStyles.Number, CultureInfo.InvariantCulture, out var amount) && amount >= 0)
        {
            minor = (long)Math.Round(amount * 100m, MidpointRounding.AwayFromZero);
            return true;
        }
        return false;
    }

    [RelayCommand]
    private async Task RefreshAllAsync()
    {
        IsBusy = true;
        try
        {
            var biTask = _service.GetBiSummaryAsync();
            var acctTask = _service.ListAccountsAsync();
            var jeTask = _service.ListJournalEntriesAsync();
            var tbTask = _service.GetTrialBalanceAsync();
            var pnlTask = _service.GetProfitAndLossAsync();
            var bsTask = _service.GetBalanceSheetAsync();
            var arTask = _service.GetArAgingAsync();
            var apTask = _service.GetApAgingAsync();
            var bankTask = _service.ListBankAccountsAsync();
            var expTask = _service.ListExpensesAsync();
            var periodTask = _service.ListPeriodsAsync();

            await Task.WhenAll(biTask, acctTask, jeTask, tbTask, pnlTask, bsTask, arTask, apTask, bankTask, expTask, periodTask);

            var biRes = await biTask;
            if (biRes.IsSuccess && biRes.Data is { } bi)
            {
                SalesInvoicedDisplay = AccountingFormat.Money(bi.TotalSalesInvoicedMinor);
                ArOutstandingDisplay = AccountingFormat.Money(bi.TotalArOutstandingMinor);
                ApOutstandingDisplay = AccountingFormat.Money(bi.TotalApOutstandingMinor);
                ExpensesTotalDisplay = AccountingFormat.Money(bi.TotalExpensesMinor);
                NetProfitDisplay = AccountingFormat.Money(bi.NetProfitMinor);
                CashBankTotalDisplay = AccountingFormat.Money(bi.TotalCashBankMinor);
                PostedJournalCount = bi.PostedJournalCount.ToString(CultureInfo.InvariantCulture);
                OpenPeriodCount = bi.OpenPeriodCount.ToString(CultureInfo.InvariantCulture);
            }

            var acctRes = await acctTask;
            if (acctRes.IsSuccess && acctRes.Data is { } acctList)
            {
                var prevLedger = SelectedLedgerAccount?.Id;
                Accounts.Clear();
                ExpenseAccounts.Clear();
                foreach (var a in acctList)
                {
                    Accounts.Add(a);
                    if (a.AccountType == "EXPENSE")
                    {
                        ExpenseAccounts.Add(a);
                    }
                }
                JournalDebitAccount ??= Accounts.FirstOrDefault(a => a.Code == "1000");
                JournalCreditAccount ??= Accounts.FirstOrDefault(a => a.Code == "3000");
                SelectedExpenseAccount ??= ExpenseAccounts.FirstOrDefault();
                SelectedExpensePaymentAccount ??= Accounts.FirstOrDefault(a => a.Code == "1000");
                SelectedLedgerAccount = Accounts.FirstOrDefault(a => a.Id == prevLedger) ?? Accounts.FirstOrDefault(a => a.Code == "1000");
                ApplyAccountFilter();
            }

            var jeRes = await jeTask;
            if (jeRes.IsSuccess && jeRes.Data is { } jeList)
            {
                JournalEntries.Clear();
                foreach (var j in jeList)
                {
                    JournalEntries.Add(j);
                }
                ApplyJournalFilter();
            }

            var tbRes = await tbTask;
            if (tbRes.IsSuccess && tbRes.Data is { } tb)
            {
                TrialBalanceRows.Clear();
                foreach (var r in tb.Rows)
                {
                    TrialBalanceRows.Add(r);
                }
                TrialBalanceStatus = tb.IsBalanced ? "BALANCED" : "UNBALANCED";
                TrialBalanceTotals = $"{AccountingFormat.Money(tb.TotalDebitMinor)} / {AccountingFormat.Money(tb.TotalCreditMinor)}";
            }

            var pnlRes = await pnlTask;
            if (pnlRes.IsSuccess && pnlRes.Data is { } pnl)
            {
                RevenueLines.Clear();
                ExpenseLines.Clear();
                foreach (var r in pnl.RevenueLines) { RevenueLines.Add(r); }
                foreach (var e in pnl.ExpenseLines) { ExpenseLines.Add(e); }
                PnlRevenueDisplay = AccountingFormat.Money(pnl.TotalRevenueMinor);
                PnlExpenseDisplay = AccountingFormat.Money(pnl.TotalExpenseMinor);
                PnlNetDisplay = AccountingFormat.Money(pnl.NetProfitMinor);
            }

            var bsRes = await bsTask;
            if (bsRes.IsSuccess && bsRes.Data is { } bs)
            {
                AssetLines.Clear();
                LiabilityLines.Clear();
                EquityLines.Clear();
                foreach (var a in bs.AssetLines) { AssetLines.Add(a); }
                foreach (var l in bs.LiabilityLines) { LiabilityLines.Add(l); }
                foreach (var eq in bs.EquityLines) { EquityLines.Add(eq); }
                BsAssetsDisplay = AccountingFormat.Money(bs.TotalAssetsMinor);
                BsLiabilitiesEquityDisplay = AccountingFormat.Money(bs.TotalLiabilitiesMinor + bs.TotalEquityMinor);
                BalanceSheetStatus = bs.IsBalanced ? "BALANCED (A = L + E)" : "OUT OF BALANCE";
            }

            var arRes = await arTask;
            if (arRes.IsSuccess && arRes.Data is { } ar)
            {
                ArAgingRows.Clear();
                foreach (var r in ar.Rows) { ArAgingRows.Add(r); }
            }

            var apRes = await apTask;
            if (apRes.IsSuccess && apRes.Data is { } ap)
            {
                ApAgingRows.Clear();
                foreach (var r in ap.Rows) { ApAgingRows.Add(r); }
            }

            var bankRes = await bankTask;
            if (bankRes.IsSuccess && bankRes.Data is { } banks)
            {
                BankAccounts.Clear();
                foreach (var b in banks) { BankAccounts.Add(b); }
                TransferFromAccount ??= BankAccounts.FirstOrDefault();
                TransferToAccount ??= BankAccounts.Skip(1).FirstOrDefault();
            }

            var expRes = await expTask;
            if (expRes.IsSuccess && expRes.Data is { } exps)
            {
                Expenses.Clear();
                foreach (var e in exps) { Expenses.Add(e); }
            }

            var periodRes = await periodTask;
            if (periodRes.IsSuccess && periodRes.Data is { } ps)
            {
                Periods.Clear();
                foreach (var p in ps) { Periods.Add(p); }
            }

            var valRes = await _service.GetInventoryValuationAsync();
            if (valRes.IsSuccess && valRes.Data is { } vals)
            {
                Valuations.Clear();
                foreach (var v in vals) { Valuations.Add(v); }
            }

            var layersRes = await _service.GetInventoryValuationLayersAsync();
            if (layersRes.IsSuccess && layersRes.Data is { } layers)
            {
                ValuationLayers.Clear();
                foreach (var l in layers) { ValuationLayers.Add(l); }
            }

            var whValRes = await _service.GetWarehouseValuationAsync();
            if (whValRes.IsSuccess && whValRes.Data is { } whVals)
            {
                WarehouseValuations.Clear();
                foreach (var w in whVals) { WarehouseValuations.Add(w); }
            }

            ApplyValuationFilter();

            await LoadLedgerAsync();
            StatusMessage = $"Accounting refreshed at {DateTime.Now:HH:mm:ss}.";
        }
        finally
        {
            IsBusy = false;
        }
    }

    partial void OnSelectedLedgerAccountChanged(AccountDto? value)
    {
        if (value is not null)
        {
            _ = LoadLedgerAsync();
        }
    }

    [RelayCommand]
    private async Task LoadLedgerAsync()
    {
        if (SelectedLedgerAccount is null)
        {
            return;
        }
        var res = await _service.GetGeneralLedgerAsync(SelectedLedgerAccount.Id);
        if (res.IsSuccess && res.Data is { } gl)
        {
            LedgerRows.Clear();
            foreach (var r in gl.Rows)
            {
                LedgerRows.Add(r);
            }
            LedgerClosingDisplay = AccountingFormat.Money(gl.ClosingBalanceMinor);
        }
    }

    [RelayCommand]
    private async Task CreateAccountAsync()
    {
        if (string.IsNullOrWhiteSpace(NewAccountCode) || string.IsNullOrWhiteSpace(NewAccountName))
        {
            StatusMessage = "Account code and name are required.";
            return;
        }
        var res = await _service.CreateAccountAsync(NewAccountCode.Trim(), NewAccountName.Trim(), NewAccountType);
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to create account.";
            return;
        }
        NewAccountCode = "";
        NewAccountName = "";
        StatusMessage = $"Created account {res.Data?.Code} — {res.Data?.Name}.";
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task PostJournalAsync()
    {
        if (JournalDebitAccount is null || JournalCreditAccount is null)
        {
            StatusMessage = "Select both debit and credit accounts.";
            return;
        }
        if (JournalDebitAccount.Id == JournalCreditAccount.Id)
        {
            StatusMessage = "Debit and credit accounts must be different.";
            return;
        }
        if (!TryParseMinor(JournalAmountText, out var amountMinor) || amountMinor <= 0)
        {
            StatusMessage = "Enter a valid positive amount.";
            return;
        }
        if (string.IsNullOrWhiteSpace(JournalDescription))
        {
            StatusMessage = "Enter a journal description.";
            return;
        }
        var res = await _service.CreateAndPostJournalAsync(
            DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),
            JournalDescription.Trim(),
            JournalDebitAccount.Id,
            JournalCreditAccount.Id,
            amountMinor,
            $"ui-je-{Guid.NewGuid():N}");
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to post journal.";
            return;
        }
        JournalAmountText = "";
        JournalDescription = "";
        StatusMessage = $"Posted journal {res.Data?.DocNumber}.";
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task ReverseSelectedJournalAsync()
    {
        if (SelectedJournal is null)
        {
            StatusMessage = "Select a journal entry to reverse.";
            return;
        }
        var res = await _service.ReverseJournalEntryAsync(SelectedJournal.Id, "Manual reversal from desktop");
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Reversal failed.";
            return;
        }
        StatusMessage = $"Created reversal entry {res.Data?.DocNumber}.";
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task PostExpenseAsync()
    {
        if (SelectedExpenseAccount is null || SelectedExpensePaymentAccount is null)
        {
            StatusMessage = "Select expense and payment accounts.";
            return;
        }
        if (!TryParseMinor(ExpenseAmountText, out var amountMinor) || amountMinor <= 0)
        {
            StatusMessage = "Enter a valid expense amount.";
            return;
        }
        if (!TryParseMinor(ExpenseTaxText, out var taxMinor))
        {
            taxMinor = 0;
        }
        if (string.IsNullOrWhiteSpace(ExpenseDescription))
        {
            StatusMessage = "Enter an expense description.";
            return;
        }
        var res = await _service.CreateAndPostExpenseAsync(
            SelectedExpenseAccount.Id,
            SelectedExpensePaymentAccount.Id,
            ExpenseDescription.Trim(),
            amountMinor,
            taxMinor,
            $"ui-exp-{Guid.NewGuid():N}");
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to record expense.";
            return;
        }
        ExpenseDescription = "";
        ExpenseAmountText = "";
        ExpenseTaxText = "0";
        StatusMessage = $"Posted expense {res.Data?.DocNumber}.";
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task TransferFundsAsync()
    {
        if (TransferFromAccount is null || TransferToAccount is null)
        {
            StatusMessage = "Select source and destination accounts.";
            return;
        }
        if (!TryParseMinor(TransferAmountText, out var amountMinor) || amountMinor <= 0)
        {
            StatusMessage = "Enter a valid transfer amount.";
            return;
        }
        var res = await _service.TransferCashBankAsync(
            TransferFromAccount.AccountId,
            TransferToAccount.AccountId,
            amountMinor,
            string.IsNullOrWhiteSpace(TransferDescription) ? "Transfer" : TransferDescription.Trim(),
            $"ui-trf-{Guid.NewGuid():N}");
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Transfer failed.";
            return;
        }
        TransferAmountText = "";
        StatusMessage = $"Transfer posted ({res.Data?.DocNumber}).";
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task LockPeriodAsync(AccountingPeriodDto? period)
    {
        if (period is null)
        {
            return;
        }
        var nextStatus = period.Status == "OPEN" ? "LOCKED" : "OPEN";
        var res = await _service.SetPeriodStatusAsync(period.Id, nextStatus);
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to update period.";
            return;
        }
        StatusMessage = $"Period '{period.Name}' set to {nextStatus}.";
        await RefreshAllAsync();
    }
}
