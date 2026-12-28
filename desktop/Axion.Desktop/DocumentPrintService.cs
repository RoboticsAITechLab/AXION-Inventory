using System.Globalization;
using System.IO;
using System.Printing;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Axion.Services;
using Axion.Services.Documents;

namespace Axion.Desktop;

/// <summary>
/// Builds itemized Sales Invoice and Purchase Order <see cref="FlowDocument"/> instances
/// for WPF preview and Windows printing (A4 / US Letter, logo, line items, taxes, totals).
/// Also saves offline vector PDFs via <see cref="PdfDocumentGenerator"/>.
/// </summary>
public static class DocumentPrintService
{
    public static FlowDocument BuildSalesInvoiceFlowDocument(
        SalesInvoiceDocument invoice,
        DocumentBusinessInfo business,
        IReadOnlyList<DocumentTaxLine>? taxBreakdown = null,
        int currencyExponent = 2)
    {
        var taxes = taxBreakdown ?? (invoice.TaxMinor > 0 ? [new DocumentTaxLine("Tax", 0, invoice.TaxMinor)] : []);
        var issueDate = DateTimeOffset.FromUnixTimeMilliseconds(invoice.InvoiceDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
        var dueDate = invoice.DueDateMs is long d
            ? DateTimeOffset.FromUnixTimeMilliseconds(d).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture)
            : "On Receipt";

        var partyLines = new List<string> { invoice.CustomerDisplay };
        if (!string.IsNullOrWhiteSpace(invoice.CustomerAddress)) { partyLines.Add(invoice.CustomerAddress!); }
        if (!string.IsNullOrWhiteSpace(invoice.CustomerPhone)) { partyLines.Add($"Phone: {invoice.CustomerPhone}"); }
        if (!string.IsNullOrWhiteSpace(invoice.CustomerEmail)) { partyLines.Add($"Email: {invoice.CustomerEmail}"); }
        if (!string.IsNullOrWhiteSpace(invoice.CustomerTaxId)) { partyLines.Add($"Tax ID: {invoice.CustomerTaxId}"); }

        return BuildFlowDocument(
            business: business,
            docTitle: "SALES INVOICE",
            docNumber: invoice.DocNumber,
            status: invoice.Status,
            primaryDateLabel: "Invoice Date",
            primaryDate: issueDate,
            secondaryDateLabel: "Due Date",
            secondaryDate: dueDate,
            partyHeader: "BILL TO",
            partyLines: partyLines,
            items: invoice.Items,
            currencyCode: invoice.CurrencyCode,
            currencyExponent: currencyExponent,
            rateHeader: "Rate",
            subtotalMinor: invoice.SubtotalMinor,
            discountMinor: invoice.DiscountMinor,
            taxableMinor: invoice.TaxableMinor,
            taxes: taxes,
            shippingMinor: invoice.ShippingMinor,
            totalMinor: invoice.TotalMinor,
            paidMinor: invoice.PaidMinor,
            balanceDueMinor: invoice.BalanceDueMinor,
            includePayments: true,
            notes: !string.IsNullOrWhiteSpace(invoice.Notes) ? invoice.Notes : business.DefaultNotes);
    }

    public static FlowDocument BuildPurchaseOrderFlowDocument(
        PurchaseOrderDocument po,
        DocumentBusinessInfo business,
        IReadOnlyList<DocumentTaxLine>? taxBreakdown = null,
        int currencyExponent = 2)
    {
        var taxes = taxBreakdown ?? (po.TaxMinor > 0 ? [new DocumentTaxLine("Tax", 0, po.TaxMinor)] : []);
        var orderDate = DateTimeOffset.FromUnixTimeMilliseconds(po.OrderDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
        var expectedDate = po.ExpectedDateMs is long d
            ? DateTimeOffset.FromUnixTimeMilliseconds(d).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture)
            : "TBD";

        var partyLines = new List<string> { po.SupplierName };
        if (!string.IsNullOrWhiteSpace(po.SupplierAddress)) { partyLines.Add(po.SupplierAddress!); }
        if (!string.IsNullOrWhiteSpace(po.SupplierPhone)) { partyLines.Add($"Phone: {po.SupplierPhone}"); }
        if (!string.IsNullOrWhiteSpace(po.SupplierEmail)) { partyLines.Add($"Email: {po.SupplierEmail}"); }
        if (!string.IsNullOrWhiteSpace(po.SupplierTaxId)) { partyLines.Add($"Tax ID: {po.SupplierTaxId}"); }

        return BuildFlowDocument(
            business: business,
            docTitle: "PURCHASE ORDER",
            docNumber: po.DocNumber,
            status: po.Status,
            primaryDateLabel: "PO Date",
            primaryDate: orderDate,
            secondaryDateLabel: "Expected Delivery",
            secondaryDate: expectedDate,
            partyHeader: "SUPPLIER",
            partyLines: partyLines,
            items: po.Items,
            currencyCode: po.CurrencyCode,
            currencyExponent: currencyExponent,
            rateHeader: "Unit Cost",
            subtotalMinor: po.SubtotalMinor,
            discountMinor: po.DiscountMinor,
            taxableMinor: po.TaxableMinor,
            taxes: taxes,
            shippingMinor: po.ShippingMinor,
            totalMinor: po.TotalMinor,
            paidMinor: 0,
            balanceDueMinor: 0,
            includePayments: false,
            notes: !string.IsNullOrWhiteSpace(po.Notes) ? po.Notes : business.DefaultNotes);
    }

    /// <summary>
    /// Opens the Windows print dialog and handles cancellation or unavailable printers gracefully.
    /// Returns <c>true</c> if sent to the printer, <c>false</c> if cancelled or failed.
    /// </summary>
    public static bool PrintFlowDocument(FlowDocument doc, string jobTitle, out string? errorMessage)
    {
        errorMessage = null;
        try
        {
            var dlg = new PrintDialog();
            if (dlg.ShowDialog() != true)
            {
                return false;
            }
            IDocumentPaginatorSource paginator = doc;
            dlg.PrintDocument(paginator.DocumentPaginator, jobTitle);
            return true;
        }
        catch (PrintSystemException ex)
        {
            errorMessage = $"Printer unavailable or print error: {ex.Message}";
            return false;
        }
        catch (Exception ex) when (ex is InvalidOperationException or IOException)
        {
            errorMessage = $"Unable to print document: {ex.Message}";
            return false;
        }
    }

    private static FlowDocument BuildFlowDocument(
        DocumentBusinessInfo business,
        string docTitle,
        string docNumber,
        string status,
        string primaryDateLabel,
        string primaryDate,
        string secondaryDateLabel,
        string secondaryDate,
        string partyHeader,
        List<string> partyLines,
        IReadOnlyList<DocumentLineItem> items,
        string currencyCode,
        int currencyExponent,
        string rateHeader,
        long subtotalMinor,
        long discountMinor,
        long taxableMinor,
        IReadOnlyList<DocumentTaxLine> taxes,
        long shippingMinor,
        long totalMinor,
        long paidMinor,
        long balanceDueMinor,
        bool includePayments,
        string? notes)
    {
        // A4 = 793.7 x 1122.5 DIP; US Letter = 816 x 1056 DIP (at 96 DPI)
        var pageWidth = business.IsLetter ? 816d : 793.7d;
        var pageHeight = business.IsLetter ? 1056d : 1122.5d;

        var doc = new FlowDocument
        {
            PageWidth = pageWidth,
            PageHeight = pageHeight,
            PagePadding = new Thickness(42),
            ColumnWidth = pageWidth - 84,
            FontFamily = new FontFamily("Segoe UI"),
            FontSize = 10.5,
            Foreground = new SolidColorBrush(Color.FromRgb(15, 23, 42)),
            Background = Brushes.White
        };

        var accentBrush = new SolidColorBrush(Color.FromRgb(29, 78, 216));
        var mutedBrush = new SolidColorBrush(Color.FromRgb(71, 85, 105));
        var borderBrush = new SolidColorBrush(Color.FromRgb(203, 213, 225));

        // Header Table (Logo + Business Info | Document Title + Meta)
        var headerTable = new Table { CellSpacing = 0 };
        headerTable.Columns.Add(new TableColumn { Width = new GridLength(1, GridUnitType.Star) });
        headerTable.Columns.Add(new TableColumn { Width = new GridLength(220) });
        var headerGroup = new TableRowGroup();
        var headerRow = new TableRow();

        var bizCell = new TableCell { Padding = new Thickness(0, 0, 12, 8), BorderBrush = accentBrush, BorderThickness = new Thickness(0, 0, 0, 1.5) };
        var logo = TryLoadLogo(business.LogoPath);
        if (logo is not null)
        {
            var img = new Image { Source = logo, Height = 44, MaxWidth = 120, Margin = new Thickness(0, 0, 0, 4) };
            bizCell.Blocks.Add(new BlockUIContainer(img) { Margin = new Thickness(0, 0, 0, 4) });
        }
        bizCell.Blocks.Add(new Paragraph(new Run(business.BusinessName)) { FontSize = 18, FontWeight = FontWeights.Bold, Margin = new Thickness(0) });
        if (!string.IsNullOrWhiteSpace(business.AddressLine)) { bizCell.Blocks.Add(new Paragraph(new Run(business.AddressLine)) { FontSize = 9.5, Foreground = mutedBrush, Margin = new Thickness(0, 2, 0, 0) }); }
        var contact = string.Join("  |  ", new[] { business.Phone, business.Email, business.Website }.Where(s => !string.IsNullOrWhiteSpace(s)));
        if (!string.IsNullOrEmpty(contact)) { bizCell.Blocks.Add(new Paragraph(new Run(contact)) { FontSize = 9, Foreground = mutedBrush, Margin = new Thickness(0, 2, 0, 0) }); }
        if (!string.IsNullOrWhiteSpace(business.TaxRegistrationId)) { bizCell.Blocks.Add(new Paragraph(new Run($"{ActiveCurrencyContext.PrimaryTaxIdLabel}: {business.TaxRegistrationId}")) { FontSize = 9, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 2, 0, 0) }); }

        var metaCell = new TableCell { Padding = new Thickness(0, 0, 0, 8), BorderBrush = accentBrush, BorderThickness = new Thickness(0, 0, 0, 1.5) };
        metaCell.Blocks.Add(new Paragraph(new Run(docTitle)) { FontSize = 15, FontWeight = FontWeights.Bold, Foreground = accentBrush, TextAlignment = TextAlignment.Right, Margin = new Thickness(0) });
        metaCell.Blocks.Add(new Paragraph(new Run(docNumber)) { FontSize = 11.5, FontWeight = FontWeights.SemiBold, TextAlignment = TextAlignment.Right, Margin = new Thickness(0, 2, 0, 4) });
        metaCell.Blocks.Add(new Paragraph(new Run($"{primaryDateLabel}: {primaryDate}")) { FontSize = 9.5, TextAlignment = TextAlignment.Right, Margin = new Thickness(0) });
        metaCell.Blocks.Add(new Paragraph(new Run($"{secondaryDateLabel}: {secondaryDate}")) { FontSize = 9.5, TextAlignment = TextAlignment.Right, Margin = new Thickness(0) });
        metaCell.Blocks.Add(new Paragraph(new Run($"Status: {status}")) { FontSize = 9, Foreground = mutedBrush, TextAlignment = TextAlignment.Right, Margin = new Thickness(0, 2, 0, 0) });

        headerRow.Cells.Add(bizCell);
        headerRow.Cells.Add(metaCell);
        headerGroup.Rows.Add(headerRow);
        headerTable.RowGroups.Add(headerGroup);
        doc.Blocks.Add(headerTable);

        // Party Box
        var partyPara = new Paragraph { Margin = new Thickness(0, 12, 0, 12), Padding = new Thickness(10), BorderBrush = borderBrush, BorderThickness = new Thickness(1) };
        partyPara.Inlines.Add(new Run($"{partyHeader}\n") { FontSize = 8.5, FontWeight = FontWeights.SemiBold, Foreground = mutedBrush });
        for (int i = 0; i < partyLines.Count; i++)
        {
            partyPara.Inlines.Add(new Run(partyLines[i] + (i < partyLines.Count - 1 ? "\n" : ""))
            {
                FontSize = i == 0 ? 11.5 : 9.5,
                FontWeight = i == 0 ? FontWeights.SemiBold : FontWeights.Normal
            });
        }
        doc.Blocks.Add(partyPara);

        // Line Items Table
        var table = new Table { CellSpacing = 0, Margin = new Thickness(0, 0, 0, 12) };
        double[] colWeights = [2.6, 1.1, 0.8, 0.65, 1.05, 0.9, 0.9, 1.2];
        foreach (var w in colWeights)
        {
            table.Columns.Add(new TableColumn { Width = new GridLength(w, GridUnitType.Star) });
        }

        var itemsGroup = new TableRowGroup();
        var thRow = new TableRow { Background = new SolidColorBrush(Color.FromRgb(241, 245, 249)) };
        string[] headers = ["Item", "SKU", "Qty", "Unit", rateHeader, "Disc.", "Tax", "Amount"];
        for (int i = 0; i < headers.Length; i++)
        {
            var align = i is 0 or 1 ? TextAlignment.Left : (i == 3 ? TextAlignment.Center : TextAlignment.Right);
            thRow.Cells.Add(new TableCell(new Paragraph(new Run(headers[i])) { FontWeight = FontWeights.SemiBold, FontSize = 9, TextAlignment = align, Margin = new Thickness(0) })
            {
                Padding = new Thickness(5, 6, 5, 6),
                BorderBrush = borderBrush,
                BorderThickness = new Thickness(0, 1, 0, 1)
            });
        }
        itemsGroup.Rows.Add(thRow);

        string Fmt(long m) => DocumentMoneyFormatter.Format(m, currencyCode, currencyExponent);

        if (items.Count == 0)
        {
            var emptyRow = new TableRow();
            emptyRow.Cells.Add(new TableCell(new Paragraph(new Run("No line items recorded on this document.")) { FontStyle = FontStyles.Italic, Foreground = mutedBrush, TextAlignment = TextAlignment.Center, Margin = new Thickness(0) })
            {
                ColumnSpan = 8,
                Padding = new Thickness(12),
                BorderBrush = borderBrush,
                BorderThickness = new Thickness(0, 0, 0, 1)
            });
            itemsGroup.Rows.Add(emptyRow);
        }
        else
        {
            foreach (var item in items)
            {
                var tr = new TableRow();
                tr.Cells.Add(Cell(item.ProductName, TextAlignment.Left, borderBrush));
                tr.Cells.Add(Cell(item.Sku, TextAlignment.Left, borderBrush, mutedBrush));
                tr.Cells.Add(Cell(DocumentMoneyFormatter.FormatQuantity(item.QuantityScaled), TextAlignment.Right, borderBrush));
                tr.Cells.Add(Cell(item.UnitCode, TextAlignment.Center, borderBrush));
                tr.Cells.Add(Cell(Fmt(item.UnitPriceMinor), TextAlignment.Right, borderBrush));
                tr.Cells.Add(Cell(item.DiscountMinor > 0 ? Fmt(item.DiscountMinor) : "—", TextAlignment.Right, borderBrush));
                tr.Cells.Add(Cell(item.LineTaxMinor > 0 ? Fmt(item.LineTaxMinor) : "—", TextAlignment.Right, borderBrush));
                tr.Cells.Add(Cell(Fmt(item.LineTotalMinor), TextAlignment.Right, borderBrush, bold: true));
                itemsGroup.Rows.Add(tr);
            }
        }
        table.RowGroups.Add(itemsGroup);
        doc.Blocks.Add(table);

        // Totals Table
        var totalsTable = new Table { CellSpacing = 0, Margin = new Thickness(0, 0, 0, 14) };
        totalsTable.Columns.Add(new TableColumn { Width = new GridLength(1.2, GridUnitType.Star) });
        totalsTable.Columns.Add(new TableColumn { Width = new GridLength(250) });
        var tg = new TableRowGroup();
        var tRow = new TableRow();

        var notesCell = new TableCell { Padding = new Thickness(0, 0, 16, 0) };
        if (!string.IsNullOrWhiteSpace(notes))
        {
            notesCell.Blocks.Add(new Paragraph(new Run("Notes")) { FontSize = 9, FontWeight = FontWeights.SemiBold, Foreground = mutedBrush, Margin = new Thickness(0) });
            notesCell.Blocks.Add(new Paragraph(new Run(notes)) { FontSize = 9.5, Margin = new Thickness(0, 2, 0, 6) });
        }
        if (includePayments && !string.IsNullOrWhiteSpace(business.BankDetails))
        {
            notesCell.Blocks.Add(new Paragraph(new Run("Payment / Bank Details")) { FontSize = 9, FontWeight = FontWeights.SemiBold, Foreground = mutedBrush, Margin = new Thickness(0) });
            notesCell.Blocks.Add(new Paragraph(new Run(business.BankDetails)) { FontSize = 9.5, Margin = new Thickness(0, 2, 0, 0) });
        }
        if (!string.IsNullOrWhiteSpace(business.TermsAndConditions))
        {
            notesCell.Blocks.Add(new Paragraph(new Run("Terms & Conditions")) { FontSize = 9, FontWeight = FontWeights.SemiBold, Foreground = mutedBrush, Margin = new Thickness(0, 8, 0, 0) });
            notesCell.Blocks.Add(new Paragraph(new Run(business.TermsAndConditions)) { FontSize = 8.5, Foreground = mutedBrush, Margin = new Thickness(0, 2, 0, 0) });
        }

        var sumCell = new TableCell { BorderBrush = borderBrush, BorderThickness = new Thickness(1), Padding = new Thickness(10, 8, 10, 8) };
        void AddSumLine(string lbl, string val, bool bold = false, Brush? brush = null)
        {
            var p = new Paragraph { Margin = new Thickness(0, 1.5, 0, 1.5) };
            p.Inlines.Add(new Run($"{lbl}: ") { FontWeight = bold ? FontWeights.Bold : FontWeights.Normal, Foreground = brush ?? Brushes.Black });
            p.Inlines.Add(new Run(val) { FontWeight = bold ? FontWeights.Bold : FontWeights.SemiBold, Foreground = brush ?? Brushes.Black });
            p.TextAlignment = TextAlignment.Right;
            sumCell.Blocks.Add(p);
        }
        AddSumLine("Subtotal", Fmt(subtotalMinor));
        if (discountMinor > 0)
        {
            AddSumLine("Discount", $"-{Fmt(discountMinor)}");
            AddSumLine("Taxable Amount", Fmt(taxableMinor));
        }
        foreach (var tx in taxes)
        {
            var lbl = tx.RateBps > 0 ? $"{tx.Label} ({DocumentMoneyFormatter.FormatRatePercent(tx.RateBps)})" : tx.Label;
            AddSumLine(lbl, Fmt(tx.AmountMinor));
        }
        if (shippingMinor > 0) { AddSumLine("Shipping", Fmt(shippingMinor)); }
        AddSumLine("Grand Total", Fmt(totalMinor), bold: true, brush: accentBrush);
        if (includePayments)
        {
            AddSumLine("Amount Paid", Fmt(paidMinor));
            AddSumLine("Balance Due", Fmt(balanceDueMinor), bold: true, brush: balanceDueMinor > 0 ? Brushes.DarkRed : Brushes.DarkGreen);
        }

        tRow.Cells.Add(notesCell);
        tRow.Cells.Add(sumCell);
        tg.Rows.Add(tRow);
        totalsTable.RowGroups.Add(tg);
        doc.Blocks.Add(totalsTable);

        // Footer & Signature
        var footer = !string.IsNullOrWhiteSpace(business.FooterText)
            ? business.FooterText
            : "Generated by AXION Inventory • Offline-First Commercial Edition";
        doc.Blocks.Add(new Paragraph(new Run("Authorized Signature"))
        {
            FontSize = 9,
            Foreground = mutedBrush,
            TextAlignment = TextAlignment.Right,
            Margin = new Thickness(0, 26, 0, 12)
        });
        doc.Blocks.Add(new Paragraph(new Run(footer))
        {
            FontSize = 8.5,
            Foreground = mutedBrush,
            TextAlignment = TextAlignment.Center,
            Margin = new Thickness(0, 6, 0, 0),
            BorderBrush = borderBrush,
            BorderThickness = new Thickness(0, 0.75, 0, 0),
            Padding = new Thickness(0, 6, 0, 0)
        });

        return doc;
    }

    private static TableCell Cell(string text, TextAlignment align, Brush border, Brush? fg = null, bool bold = false) =>
        new(new Paragraph(new Run(text))
        {
            FontSize = 9,
            FontWeight = bold ? FontWeights.SemiBold : FontWeights.Normal,
            Foreground = fg ?? Brushes.Black,
            TextAlignment = align,
            Margin = new Thickness(0)
        })
        {
            Padding = new Thickness(5, 4, 5, 4),
            BorderBrush = border,
            BorderThickness = new Thickness(0, 0, 0, 0.5)
        };

    private static BitmapImage? TryLoadLogo(string? path)
    {
        if (string.IsNullOrWhiteSpace(path) || !File.Exists(path)) { return null; }
        try
        {
            var bmp = new BitmapImage();
            bmp.BeginInit();
            bmp.CacheOption = BitmapCacheOption.OnLoad;
            bmp.UriSource = new Uri(path, UriKind.Absolute);
            bmp.EndInit();
            bmp.Freeze();
            return bmp;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException)
        {
            return null;
        }
    }
}
