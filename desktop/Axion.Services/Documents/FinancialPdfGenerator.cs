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
                    col.Item().Text($"GST Preparation & GL Reconciliation Summary ({currencyCode})")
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
                        AddRow(table, "Output Tax / GST Collected", gst.OutputTaxDisplay);
                        AddRow(table, $"Inward Taxable Purchases ({gst.InwardInvoiceCount} bill(s))", gst.InwardTaxableDisplay);
                        AddRow(table, "Input Tax / GST Credit", gst.InputTaxDisplay);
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
}
