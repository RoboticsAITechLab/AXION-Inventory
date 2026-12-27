using System.Globalization;
using QuestPDF.Fluent;
using QuestPDF.Helpers;
using QuestPDF.Infrastructure;

namespace Axion.Services.Documents;

/// <summary>
/// Generates enterprise PDF financial reports (Trial Balance, P&amp;L, Balance Sheet, GST Summary)
/// using the repository's existing QuestPDF engine.
/// </summary>
public static class FinancialPdfGenerator
{
    private static void ConfigureLicense() => QuestPDF.Settings.License = LicenseType.Community;

    public static byte[] GenerateTrialBalancePdf(
        string businessName,
        string currencyCode,
        bool isBalanced,
        string totalDebit,
        string totalCredit,
        IReadOnlyList<TrialBalanceRowDto> rows)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(32);
                page.DefaultTextStyle(x => x.FontSize(9));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(15).SemiBold();
                    col.Item().Text($"Trial Balance ({currencyCode}) — {(isBalanced ? "BALANCED" : "UNBALANCED")}")
                        .FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}")
                        .FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(6).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Table(table =>
                {
                    table.ColumnsDefinition(c =>
                    {
                        c.ConstantColumn(60);
                        c.RelativeColumn(2.2f);
                        c.ConstantColumn(75);
                        c.ConstantColumn(95);
                        c.ConstantColumn(95);
                    });

                    table.Header(h =>
                    {
                        h.Cell().Text("Code").SemiBold();
                        h.Cell().Text("Account").SemiBold();
                        h.Cell().Text("Type").SemiBold();
                        h.Cell().AlignRight().Text("Debit").SemiBold();
                        h.Cell().AlignRight().Text("Credit").SemiBold();
                    });

                    foreach (var r in rows)
                    {
                        table.Cell().PaddingVertical(3).Text(r.AccountCode);
                        table.Cell().PaddingVertical(3).Text(r.AccountName);
                        table.Cell().PaddingVertical(3).Text(r.AccountType);
                        table.Cell().PaddingVertical(3).AlignRight().Text(r.DebitDisplay);
                        table.Cell().PaddingVertical(3).AlignRight().Text(r.CreditDisplay);
                    }

                    table.Cell().ColumnSpan(3).PaddingTop(6).BorderTop(1).Text("TOTALS").SemiBold();
                    table.Cell().PaddingTop(6).BorderTop(1).AlignRight().Text(totalDebit).SemiBold();
                    table.Cell().PaddingTop(6).BorderTop(1).AlignRight().Text(totalCredit).SemiBold();
                });

                page.Footer().AlignCenter().Text(x =>
                {
                    x.Span("Page ");
                    x.CurrentPageNumber();
                    x.Span(" of ");
                    x.TotalPages();
                });
            });
        }).GeneratePdf();
    }

    public static byte[] GenerateGstSummaryPdf(
        string businessName,
        string currencyCode,
        GstSummaryDto gst)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(36);
                page.DefaultTextStyle(x => x.FontSize(10));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(16).SemiBold();
                    col.Item().Text($"{ActiveCurrencyContext.TaxRegimeName} Preparation & GL Reconciliation Summary ({currencyCode})")
                        .FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}")
                        .FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(6).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Column(col =>
                {
                    col.Spacing(8);
                    col.Item().Text($"Reconciliation Status: {(gst.IsReconciled ? "RECONCILED WITH GL" : "VARIANCE DETECTED")}").SemiBold();

                    col.Item().Table(table =>
                    {
                        table.ColumnsDefinition(c =>
                        {
                            c.RelativeColumn(2.5f);
                            c.RelativeColumn(1.2f);
                        });
                        table.Header(h =>
                        {
                            h.Cell().Text("Metric").SemiBold();
                            h.Cell().AlignRight().Text("Amount").SemiBold();
                        });

                        AddRow(table, $"Outward Taxable Sales ({gst.OutwardInvoiceCount} invoice(s))", gst.OutwardTaxableDisplay);
                        AddRow(table, "Output Tax Collected", gst.OutputTaxDisplay);
                        AddRow(table, $"Inward Taxable Purchases ({gst.InwardInvoiceCount} bill(s))", gst.InwardTaxableDisplay);
                        AddRow(table, "Input Tax Credit", gst.InputTaxDisplay);
                        AddRow(table, "Net Tax Liability (Output − Input)", gst.NetLiabilityDisplay);
                        AddRow(table, "GL Output Tax Balance (Acct 2100)", gst.GlOutputTaxDisplay);
                        AddRow(table, "GL Input Tax Balance (Acct 1400)", gst.GlInputTaxDisplay);
                    });

                    col.Item().PaddingTop(12).Text(gst.BasisNote).FontSize(8).FontColor(Colors.Grey.Darken1);
                });

                page.Footer().AlignCenter().Text(x =>
                {
                    x.Span("Page ");
                    x.CurrentPageNumber();
                    x.Span(" of ");
                    x.TotalPages();
                });
            });
        }).GeneratePdf();
    }

    private static void AddRow(TableDescriptor table, string label, string value)
    {
        table.Cell().PaddingVertical(4).BorderBottom(0.5f).BorderColor(Colors.Grey.Lighten2).Text(label);
        table.Cell().PaddingVertical(4).BorderBottom(0.5f).BorderColor(Colors.Grey.Lighten2).AlignRight().Text(value);
    }

    public static byte[] GenerateProfitAndLossPdf(
        string businessName,
        string currencyCode,
        string totalRevenue,
        string totalExpense,
        string netProfit,
        IReadOnlyList<StatementLineDto> revenueLines,
        IReadOnlyList<StatementLineDto> expenseLines)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(34);
                page.DefaultTextStyle(x => x.FontSize(9.5f));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(15).SemiBold();
                    col.Item().Text($"Profit & Loss Statement ({currencyCode})").FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}").FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(6).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Column(col =>
                {
                    col.Spacing(10);
                    col.Item().Text("Revenue").FontSize(10.5f).SemiBold();
                    col.Item().Table(t =>
                    {
                        t.ColumnsDefinition(c => { c.ConstantColumn(60); c.RelativeColumn(); c.ConstantColumn(110); });
                        foreach (var r in revenueLines)
                        {
                            t.Cell().PaddingVertical(2).Text(r.AccountCode);
                            t.Cell().PaddingVertical(2).Text(r.AccountName);
                            t.Cell().PaddingVertical(2).AlignRight().Text(r.AmountDisplay);
                        }
                        t.Cell().ColumnSpan(2).PaddingTop(4).BorderTop(0.8f).Text("Total Revenue").SemiBold();
                        t.Cell().PaddingTop(4).BorderTop(0.8f).AlignRight().Text(totalRevenue).SemiBold();
                    });

                    col.Item().Text("Expenses").FontSize(10.5f).SemiBold();
                    col.Item().Table(t =>
                    {
                        t.ColumnsDefinition(c => { c.ConstantColumn(60); c.RelativeColumn(); c.ConstantColumn(110); });
                        foreach (var e in expenseLines)
                        {
                            t.Cell().PaddingVertical(2).Text(e.AccountCode);
                            t.Cell().PaddingVertical(2).Text(e.AccountName);
                            t.Cell().PaddingVertical(2).AlignRight().Text(e.AmountDisplay);
                        }
                        t.Cell().ColumnSpan(2).PaddingTop(4).BorderTop(0.8f).Text("Total Expenses").SemiBold();
                        t.Cell().PaddingTop(4).BorderTop(0.8f).AlignRight().Text(totalExpense).SemiBold();
                    });

                    col.Item().PaddingTop(6).BorderTop(1.2f).Row(r =>
                    {
                        r.RelativeItem().Text("Net Profit / (Loss)").FontSize(11).SemiBold();
                        r.AutoItem().Text(netProfit).FontSize(11).SemiBold();
                    });
                });

                page.Footer().AlignCenter().Text(x => { x.Span("Page "); x.CurrentPageNumber(); x.Span(" of "); x.TotalPages(); });
            });
        }).GeneratePdf();
    }

    public static byte[] GenerateBalanceSheetPdf(
        string businessName,
        string currencyCode,
        bool isBalanced,
        string totalAssets,
        string totalLiabilitiesEquity,
        IReadOnlyList<StatementLineDto> assetLines,
        IReadOnlyList<StatementLineDto> liabilityLines,
        IReadOnlyList<StatementLineDto> equityLines)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(34);
                page.DefaultTextStyle(x => x.FontSize(9.5f));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(15).SemiBold();
                    col.Item().Text($"Balance Sheet ({currencyCode}) — {(isBalanced ? "BALANCED" : "UNBALANCED")}").FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}").FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(6).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Column(col =>
                {
                    col.Spacing(8);
                    col.Item().Text("Assets").FontSize(10.5f).SemiBold();
                    ComposeSectionLines(col.Item(), assetLines);
                    col.Item().BorderTop(0.8f).PaddingTop(3).Row(r =>
                    {
                        r.RelativeItem().Text("Total Assets").SemiBold();
                        r.AutoItem().Text(totalAssets).SemiBold();
                    });

                    col.Item().PaddingTop(8).Text("Liabilities").FontSize(10.5f).SemiBold();
                    ComposeSectionLines(col.Item(), liabilityLines);

                    col.Item().PaddingTop(6).Text("Equity").FontSize(10.5f).SemiBold();
                    ComposeSectionLines(col.Item(), equityLines);

                    col.Item().BorderTop(1.2f).PaddingTop(4).Row(r =>
                    {
                        r.RelativeItem().Text("Total Liabilities + Equity").FontSize(11).SemiBold();
                        r.AutoItem().Text(totalLiabilitiesEquity).FontSize(11).SemiBold();
                    });
                });

                page.Footer().AlignCenter().Text(x => { x.Span("Page "); x.CurrentPageNumber(); x.Span(" of "); x.TotalPages(); });
            });
        }).GeneratePdf();
    }

    public static byte[] GenerateAgingReportPdf(
        string businessName,
        string reportTitle,
        string currencyCode,
        IReadOnlyList<AgingInvoiceRowDto> rows)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(34);
                page.DefaultTextStyle(x => x.FontSize(9));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(15).SemiBold();
                    col.Item().Text($"{reportTitle} ({currencyCode})").FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}").FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(6).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Table(t =>
                {
                    t.ColumnsDefinition(c => { c.ConstantColumn(95); c.RelativeColumn(2f); c.ConstantColumn(85); c.ConstantColumn(105); });
                    t.Header(h =>
                    {
                        h.Cell().Text("Doc #").SemiBold();
                        h.Cell().Text("Party").SemiBold();
                        h.Cell().Text("Bucket").SemiBold();
                        h.Cell().AlignRight().Text("Outstanding").SemiBold();
                    });
                    foreach (var r in rows)
                    {
                        t.Cell().PaddingVertical(3).Text(r.DocNumber);
                        t.Cell().PaddingVertical(3).Text(r.PartyName);
                        t.Cell().PaddingVertical(3).Text(r.Bucket);
                        t.Cell().PaddingVertical(3).AlignRight().Text(r.OutstandingDisplay);
                    }
                });

                page.Footer().AlignCenter().Text(x => { x.Span("Page "); x.CurrentPageNumber(); x.Span(" of "); x.TotalPages(); });
            });
        }).GeneratePdf();
    }

    public static byte[] GenerateExpensesPdf(
        string businessName,
        string currencyCode,
        IReadOnlyList<ExpenseDto> rows)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(34);
                page.DefaultTextStyle(x => x.FontSize(8.5f));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(15).SemiBold();
                    col.Item().Text($"Expense Report ({currencyCode})").FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}").FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(6).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Table(t =>
                {
                    t.ColumnsDefinition(c => { c.ConstantColumn(75); c.ConstantColumn(70); c.RelativeColumn(1.2f); c.RelativeColumn(1.5f); c.ConstantColumn(85); });
                    t.Header(h =>
                    {
                        h.Cell().Text("Doc #").SemiBold();
                        h.Cell().Text("Date").SemiBold();
                        h.Cell().Text("Account").SemiBold();
                        h.Cell().Text("Description").SemiBold();
                        h.Cell().AlignRight().Text("Total").SemiBold();
                    });
                    foreach (var e in rows)
                    {
                        t.Cell().PaddingVertical(3).Text(e.DocNumber);
                        t.Cell().PaddingVertical(3).Text(e.DateDisplay);
                        t.Cell().PaddingVertical(3).Text(e.ExpenseAccountName);
                        t.Cell().PaddingVertical(3).Text(e.Description ?? string.Empty);
                        t.Cell().PaddingVertical(3).AlignRight().Text(e.TotalDisplay);
                    }
                });

                page.Footer().AlignCenter().Text(x => { x.Span("Page "); x.CurrentPageNumber(); x.Span(" of "); x.TotalPages(); });
            });
        }).GeneratePdf();
    }

    public static byte[] GenerateCashFlowPdf(
        string businessName,
        string currencyCode,
        string inflowsDisplay,
        string outflowsDisplay,
        string netCashFlowDisplay)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(34);
                page.DefaultTextStyle(x => x.FontSize(10));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(15).SemiBold();
                    col.Item().Text($"Cash Flow Statement ({currencyCode})").FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}").FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(6).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Table(t =>
                {
                    t.ColumnsDefinition(c => { c.RelativeColumn(2.5f); c.RelativeColumn(1.2f); });
                    AddRow(t, "Total Cash & Bank Inflows", inflowsDisplay);
                    AddRow(t, "Total Cash & Bank Outflows", outflowsDisplay);
                    t.Cell().PaddingVertical(6).BorderTop(1.2f).Text("Net Cash Flow").SemiBold();
                    t.Cell().PaddingVertical(6).BorderTop(1.2f).AlignRight().Text(netCashFlowDisplay).SemiBold();
                });

                page.Footer().AlignCenter().Text(x => { x.Span("Page "); x.CurrentPageNumber(); x.Span(" of "); x.TotalPages(); });
            });
        }).GeneratePdf();
    }

    public static byte[] GenerateGeneralLedgerPdf(
        string businessName,
        string accountLabel,
        string currencyCode,
        string closingBalanceDisplay,
        IReadOnlyList<GeneralLedgerRowDto> rows)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(30);
                page.DefaultTextStyle(x => x.FontSize(8.2f));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(14).SemiBold();
                    col.Item().Text($"General Ledger — {accountLabel} ({currencyCode})").FontSize(10.5f).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}  |  Closing Balance: {closingBalanceDisplay}")
                        .FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(5).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Table(t =>
                {
                    t.ColumnsDefinition(c =>
                    {
                        c.ConstantColumn(65);
                        c.ConstantColumn(60);
                        c.RelativeColumn(1.6f);
                        c.ConstantColumn(70);
                        c.ConstantColumn(70);
                        c.ConstantColumn(75);
                    });
                    t.Header(h =>
                    {
                        h.Cell().Text("Doc #").SemiBold();
                        h.Cell().Text("Date").SemiBold();
                        h.Cell().Text("Description").SemiBold();
                        h.Cell().AlignRight().Text("Debit").SemiBold();
                        h.Cell().AlignRight().Text("Credit").SemiBold();
                        h.Cell().AlignRight().Text("Balance").SemiBold();
                    });
                    foreach (var r in rows)
                    {
                        t.Cell().PaddingVertical(2).Text(r.DocNumber);
                        t.Cell().PaddingVertical(2).Text(r.DateDisplay);
                        t.Cell().PaddingVertical(2).Text(r.Description ?? string.Empty);
                        t.Cell().PaddingVertical(2).AlignRight().Text(r.DebitDisplay);
                        t.Cell().PaddingVertical(2).AlignRight().Text(r.CreditDisplay);
                        t.Cell().PaddingVertical(2).AlignRight().Text(r.BalanceDisplay);
                    }
                });

                page.Footer().AlignCenter().Text(x => { x.Span("Page "); x.CurrentPageNumber(); x.Span(" of "); x.TotalPages(); });
            });
        }).GeneratePdf();
    }

    public static byte[] GenerateHsnSummaryPdf(
        string businessName,
        string currencyCode,
        IReadOnlyList<HsnSacSummaryRowDto> rows)
    {
        ConfigureLicense();
        return Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(PageSizes.A4);
                page.Margin(32);
                page.DefaultTextStyle(x => x.FontSize(8.5f));

                page.Header().Column(col =>
                {
                    col.Item().Text(businessName).FontSize(15).SemiBold();
                    col.Item().Text($"Tax Classification (HSN / SAC / HS) Outward Summary ({currencyCode})").FontSize(11).FontColor(Colors.Grey.Darken2);
                    col.Item().Text($"Generated: {DateTime.Now.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)}").FontSize(8).FontColor(Colors.Grey.Medium);
                    col.Item().PaddingVertical(5).LineHorizontal(1).LineColor(Colors.Grey.Lighten1);
                });

                page.Content().Column(col =>
                {
                    col.Spacing(8);
                    col.Item().Table(t =>
                    {
                        t.ColumnsDefinition(c =>
                        {
                            c.ConstantColumn(80);
                            c.RelativeColumn(1.5f);
                            c.ConstantColumn(55);
                            c.ConstantColumn(80);
                            c.ConstantColumn(70);
                            c.ConstantColumn(80);
                        });
                        t.Header(h =>
                        {
                            h.Cell().Text("Tax Code").SemiBold();
                            h.Cell().Text("Description").SemiBold();
                            h.Cell().AlignRight().Text("Qty").SemiBold();
                            h.Cell().AlignRight().Text("Taxable").SemiBold();
                            h.Cell().AlignRight().Text("Tax").SemiBold();
                            h.Cell().AlignRight().Text("Total").SemiBold();
                        });
                        foreach (var r in rows)
                        {
                            t.Cell().PaddingVertical(2).Text(r.HsnSacCode);
                            t.Cell().PaddingVertical(2).Text(r.Description ?? string.Empty);
                            t.Cell().PaddingVertical(2).AlignRight().Text(r.QtyDisplay);
                            t.Cell().PaddingVertical(2).AlignRight().Text(r.TaxableDisplay);
                            t.Cell().PaddingVertical(2).AlignRight().Text(r.TaxDisplay);
                            t.Cell().PaddingVertical(2).AlignRight().Text(r.TotalDisplay);
                        }
                    });
                    col.Item().PaddingTop(6).Text("Note: Codes are never fabricated. Unassigned products are grouped explicitly as UNCLASSIFIED.")
                        .FontSize(7.5f).FontColor(Colors.Grey.Darken1);
                });

                page.Footer().AlignCenter().Text(x => { x.Span("Page "); x.CurrentPageNumber(); x.Span(" of "); x.TotalPages(); });
            });
        }).GeneratePdf();
    }

    private static void ComposeSectionLines(IContainer container, IReadOnlyList<StatementLineDto> lines)
    {
        container.Table(t =>
        {
            t.ColumnsDefinition(c => { c.ConstantColumn(60); c.RelativeColumn(); c.ConstantColumn(110); });
            foreach (var l in lines)
            {
                t.Cell().PaddingVertical(2).Text(l.AccountCode);
                t.Cell().PaddingVertical(2).Text(l.AccountName);
                t.Cell().PaddingVertical(2).AlignRight().Text(l.AmountDisplay);
            }
        });
    }
}
