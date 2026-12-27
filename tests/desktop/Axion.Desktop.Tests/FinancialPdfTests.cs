using System.Text;
using Axion.Services;
using Axion.Services.Documents;
using Xunit;

namespace Axion.Desktop.Tests;

public sealed class FinancialPdfTests
{
    private static void AssertValidPdf(byte[] bytes)
    {
        Assert.NotNull(bytes);
        Assert.True(bytes.Length > 500, "Generated PDF is unexpectedly small.");
        Assert.Equal("%PDF-", Encoding.ASCII.GetString(bytes, 0, 5));
    }

    [Fact]
    public void AllFinancialReportPdfGeneratorsProduceValidPdfDocuments()
    {
        var tb = FinancialPdfGenerator.GenerateTrialBalancePdf(
            "AXION Test Biz", "USD", true, "$1,000.00", "$1,000.00",
            [new TrialBalanceRowDto { AccountCode = "1000", AccountName = "Cash", AccountType = "ASSET", DebitMinor = 100_000, CreditMinor = 0 }]);
        AssertValidPdf(tb);

        var gst = FinancialPdfGenerator.GenerateGstSummaryPdf(
            "AXION Test Biz", "INR",
            new GstSummaryDto(null, null, 1, 10_000, 1_800, 1, 5_000, 900, 900, 1_800, 900, true, "Test note"));
        AssertValidPdf(gst);

        var pnl = FinancialPdfGenerator.GenerateProfitAndLossPdf(
            "AXION Test Biz", "USD", "$500.00", "$200.00", "$300.00",
            [new StatementLineDto { AccountCode = "4000", AccountName = "Sales", AmountMinor = 50_000 }],
            [new StatementLineDto { AccountCode = "5200", AccountName = "Rent", AmountMinor = 20_000 }]);
        AssertValidPdf(pnl);

        var bs = FinancialPdfGenerator.GenerateBalanceSheetPdf(
            "AXION Test Biz", "USD", true, "$1,000.00", "$1,000.00",
            [new StatementLineDto { AccountCode = "1000", AccountName = "Cash", AmountMinor = 100_000 }],
            [],
            [new StatementLineDto { AccountCode = "3000", AccountName = "Equity", AmountMinor = 100_000 }]);
        AssertValidPdf(bs);

        var aging = FinancialPdfGenerator.GenerateAgingReportPdf(
            "AXION Test Biz", "Accounts Receivable Ageing", "USD",
            [new AgingInvoiceRowDto { DocNumber = "INV-1", PartyName = "Acme", Bucket = "0-30", OutstandingMinor = 15_000 }]);
        AssertValidPdf(aging);

        var exp = FinancialPdfGenerator.GenerateExpensesPdf(
            "AXION Test Biz", "USD",
            [new ExpenseDto { DocNumber = "EXP-1", ExpenseAccountName = "Rent", Description = "Office", TotalMinor = 25_000 }]);
        AssertValidPdf(exp);

        var cf = FinancialPdfGenerator.GenerateCashFlowPdf(
            "AXION Test Biz", "USD", "$1,000.00", "$250.00", "$750.00");
        AssertValidPdf(cf);

        var gl = FinancialPdfGenerator.GenerateGeneralLedgerPdf(
            "AXION Test Biz", "1000 — Cash", "USD", "$750.00",
            [new GeneralLedgerRowDto { DocNumber = "JE-1", Description = "Opening", DebitMinor = 100_000, CreditMinor = 0, RunningBalanceMinor = 100_000 }]);
        AssertValidPdf(gl);

        var hsn = FinancialPdfGenerator.GenerateHsnSummaryPdf(
            "AXION Test Biz", "INR",
            [new HsnSacSummaryRowDto("847130", "Laptops", 1, 10_000, 10_000, 1_800, 11_800)]);
        AssertValidPdf(hsn);
    }
}
