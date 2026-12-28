using System.Globalization;
using QuestPDF.Fluent;
using QuestPDF.Helpers;
using QuestPDF.Infrastructure;

namespace Axion.Services.Documents;

/// <summary>
/// Offline vector PDF generator built on QuestPDF (Community License).
/// Produces customer-ready A4 / US Letter sales invoices and purchase orders
/// with multi-page repeating headers, logo support, exact currency formatting,
/// dynamic regional tax breakdowns, and page numbering.
/// </summary>
public static class PdfDocumentGenerator
{
    static PdfDocumentGenerator()
    {
        QuestPDF.Settings.License = LicenseType.Community;
    }

    public static byte[] GenerateSalesInvoicePdf(
        SalesInvoiceDocument invoice,
        DocumentBusinessInfo business,
        IReadOnlyList<DocumentTaxLine>? taxBreakdown = null,
        int currencyExponent = 2)
    {
        var taxes = taxBreakdown ?? (invoice.TaxMinor > 0 ? [new DocumentTaxLine("Tax", 0, invoice.TaxMinor)] : []);
        var pageSize = business.IsLetter ? PageSizes.Letter : PageSizes.A4;
        var issueDate = DateTimeOffset.FromUnixTimeMilliseconds(invoice.InvoiceDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
        var dueDate = invoice.DueDateMs is long d
            ? DateTimeOffset.FromUnixTimeMilliseconds(d).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture)
            : "On Receipt";

        var doc = Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(pageSize);
                page.Margin(36);
                page.DefaultTextStyle(x => x.FontSize(9.5f).FontColor(Colors.Grey.Darken4));

                page.Header().Element(h => ComposeHeader(
                    h,
                    business,
                    docTitle: "SALES INVOICE",
                    docNumber: invoice.DocNumber,
                    status: invoice.Status,
                    primaryDateLabel: "Invoice Date",
                    primaryDate: issueDate,
                    secondaryDateLabel: "Due Date",
                    secondaryDate: dueDate));

                page.Content().PaddingVertical(12).Column(col =>
                {
                    col.Spacing(10);

                    // Party Details
                    col.Item().Border(1).BorderColor(Colors.Grey.Lighten2).Padding(10).Row(row =>
                    {
                        row.RelativeItem().Column(c =>
                        {
                            c.Item().Text("BILL TO").FontSize(7.5f).SemiBold().FontColor(Colors.Grey.Darken1);
                            c.Item().Text(invoice.CustomerDisplay).FontSize(10.5f).SemiBold();
                            if (!string.IsNullOrWhiteSpace(invoice.CustomerAddress)) { c.Item().Text(invoice.CustomerAddress).FontSize(8.5f); }
                            if (!string.IsNullOrWhiteSpace(invoice.CustomerPhone)) { c.Item().Text($"Phone: {invoice.CustomerPhone}").FontSize(8.5f); }
                            if (!string.IsNullOrWhiteSpace(invoice.CustomerEmail)) { c.Item().Text($"Email: {invoice.CustomerEmail}").FontSize(8.5f); }
                            if (!string.IsNullOrWhiteSpace(invoice.CustomerTaxId)) { c.Item().Text($"Tax ID: {invoice.CustomerTaxId}").FontSize(8.5f); }
                        });
                        row.ConstantItem(16);
                        row.RelativeItem().AlignRight().Column(c =>
                        {
                            c.Item().Text("PAYMENT STATUS").FontSize(7.5f).SemiBold().FontColor(Colors.Grey.Darken1);
                            c.Item().Text(invoice.Status).FontSize(10).SemiBold().FontColor(Colors.Blue.Darken2);
                            c.Item().Text($"Currency: {invoice.CurrencyCode}").FontSize(8.5f).FontColor(Colors.Grey.Darken1);
                        });
                    });

                    // Line Items Table (header repeats on every page)
                    col.Item().Element(t => ComposeLineItemsTable(
                        t,
                        invoice.Items,
                        invoice.CurrencyCode,
                        currencyExponent,
                        rateHeader: "Rate"));

                    // Totals + Payment Summary
                    col.Item().Row(row =>
                    {
                        row.RelativeItem(1.1f).Column(notes =>
                        {
                            var text = !string.IsNullOrWhiteSpace(invoice.Notes)
                                ? invoice.Notes
                                : business.DefaultNotes;
                            if (!string.IsNullOrWhiteSpace(text))
                            {
                                notes.Item().Text("Notes").FontSize(8).SemiBold().FontColor(Colors.Grey.Darken2);
                                notes.Item().Text(text).FontSize(8.5f).FontColor(Colors.Grey.Darken3);
                            }
                            if (!string.IsNullOrWhiteSpace(business.BankDetails))
                            {
                                notes.Item().PaddingTop(8).Text("Payment / Bank Details").FontSize(8).SemiBold().FontColor(Colors.Grey.Darken2);
                                notes.Item().Text(business.BankDetails).FontSize(8.5f).FontColor(Colors.Grey.Darken3);
                            }
                        });
                        row.ConstantItem(20);
                        row.RelativeItem(1f).Element(sum => ComposeTotalsBox(
                            sum,
                            invoice.CurrencyCode,
                            currencyExponent,
                            invoice.SubtotalMinor,
                            invoice.DiscountMinor,
                            invoice.TaxableMinor,
                            taxes,
                            invoice.ShippingMinor,
                            invoice.TotalMinor,
                            invoice.PaidMinor,
                            invoice.BalanceDueMinor,
                            includePayments: true));
                    });

                    // Terms & Authorized Signature
                    col.Item().Element(f => ComposeTermsAndSignature(f, business));
                });

                page.Footer().Element(f => ComposeFooter(f, business));
            });
        });

        return doc.GeneratePdf();
    }

    public static byte[] GeneratePurchaseOrderPdf(
        PurchaseOrderDocument po,
        DocumentBusinessInfo business,
        IReadOnlyList<DocumentTaxLine>? taxBreakdown = null,
        int currencyExponent = 2)
    {
        var taxes = taxBreakdown ?? (po.TaxMinor > 0 ? [new DocumentTaxLine("Tax", 0, po.TaxMinor)] : []);
        var pageSize = business.IsLetter ? PageSizes.Letter : PageSizes.A4;
        var orderDate = DateTimeOffset.FromUnixTimeMilliseconds(po.OrderDateMs).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
        var expectedDate = po.ExpectedDateMs is long d
            ? DateTimeOffset.FromUnixTimeMilliseconds(d).LocalDateTime.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture)
            : "TBD";

        var doc = Document.Create(container =>
        {
            container.Page(page =>
            {
                page.Size(pageSize);
                page.Margin(36);
                page.DefaultTextStyle(x => x.FontSize(9.5f).FontColor(Colors.Grey.Darken4));

                page.Header().Element(h => ComposeHeader(
                    h,
                    business,
                    docTitle: "PURCHASE ORDER",
                    docNumber: po.DocNumber,
                    status: po.Status,
                    primaryDateLabel: "PO Date",
                    primaryDate: orderDate,
                    secondaryDateLabel: "Expected Delivery",
                    secondaryDate: expectedDate));

                page.Content().PaddingVertical(12).Column(col =>
                {
                    col.Spacing(10);

                    col.Item().Border(1).BorderColor(Colors.Grey.Lighten2).Padding(10).Row(row =>
                    {
                        row.RelativeItem().Column(c =>
                        {
                            c.Item().Text("SUPPLIER").FontSize(7.5f).SemiBold().FontColor(Colors.Grey.Darken1);
                            c.Item().Text(po.SupplierName).FontSize(10.5f).SemiBold();
                            if (!string.IsNullOrWhiteSpace(po.SupplierAddress)) { c.Item().Text(po.SupplierAddress).FontSize(8.5f); }
                            if (!string.IsNullOrWhiteSpace(po.SupplierPhone)) { c.Item().Text($"Phone: {po.SupplierPhone}").FontSize(8.5f); }
                            if (!string.IsNullOrWhiteSpace(po.SupplierEmail)) { c.Item().Text($"Email: {po.SupplierEmail}").FontSize(8.5f); }
                            if (!string.IsNullOrWhiteSpace(po.SupplierTaxId)) { c.Item().Text($"Tax ID: {po.SupplierTaxId}").FontSize(8.5f); }
                        });
                        row.ConstantItem(16);
                        row.RelativeItem().AlignRight().Column(c =>
                        {
                            c.Item().Text("ORDER STATUS").FontSize(7.5f).SemiBold().FontColor(Colors.Grey.Darken1);
                            c.Item().Text(po.Status).FontSize(10).SemiBold().FontColor(Colors.Blue.Darken2);
                            c.Item().Text($"Currency: {po.CurrencyCode}").FontSize(8.5f).FontColor(Colors.Grey.Darken1);
                        });
                    });

                    col.Item().Element(t => ComposeLineItemsTable(
                        t,
                        po.Items,
                        po.CurrencyCode,
                        currencyExponent,
                        rateHeader: "Unit Cost"));

                    col.Item().Row(row =>
                    {
                        row.RelativeItem(1.1f).Column(notes =>
                        {
                            var text = !string.IsNullOrWhiteSpace(po.Notes) ? po.Notes : business.DefaultNotes;
                            if (!string.IsNullOrWhiteSpace(text))
                            {
                                notes.Item().Text("Delivery Instructions / Notes").FontSize(8).SemiBold().FontColor(Colors.Grey.Darken2);
                                notes.Item().Text(text).FontSize(8.5f).FontColor(Colors.Grey.Darken3);
                            }
                        });
                        row.ConstantItem(20);
                        row.RelativeItem(1f).Element(sum => ComposeTotalsBox(
                            sum,
                            po.CurrencyCode,
                            currencyExponent,
                            po.SubtotalMinor,
                            po.DiscountMinor,
                            po.TaxableMinor,
                            taxes,
                            po.ShippingMinor,
                            po.TotalMinor,
                            paidMinor: 0,
                            balanceDueMinor: 0,
                            includePayments: false));
                    });

                    col.Item().Element(f => ComposeTermsAndSignature(f, business));
                });

                page.Footer().Element(f => ComposeFooter(f, business));
            });
        });

        return doc.GeneratePdf();
    }

    public static void SavePdf(byte[] pdfBytes, string outputPath)
    {
        var dir = Path.GetDirectoryName(outputPath);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }
        File.WriteAllBytes(outputPath, pdfBytes);
    }

    private static void ComposeHeader(
        IContainer container,
        DocumentBusinessInfo business,
        string docTitle,
        string docNumber,
        string status,
        string primaryDateLabel,
        string primaryDate,
        string secondaryDateLabel,
        string secondaryDate)
    {
        container.Column(col =>
        {
            col.Item().Row(row =>
            {
                // Logo (optional, never throws if missing/corrupt)
                if (!string.IsNullOrWhiteSpace(business.LogoPath) && File.Exists(business.LogoPath))
                {
                    try
                    {
                        var bytes = File.ReadAllBytes(business.LogoPath);
                        if (bytes.Length > 0)
                        {
                            row.ConstantItem(58).Height(52).PaddingRight(10).Image(bytes).FitArea();
                        }
                    }
                    catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                    {
                        // Skip inaccessible logo gracefully.
                    }
                }

                row.RelativeItem().Column(b =>
                {
                    b.Item().Text(business.BusinessName).FontSize(16).Bold().FontColor(Colors.Grey.Darken4);
                    if (!string.IsNullOrWhiteSpace(business.LegalName) &&
                        !string.Equals(business.LegalName, business.BusinessName, StringComparison.OrdinalIgnoreCase))
                    {
                        b.Item().Text(business.LegalName).FontSize(8.5f).FontColor(Colors.Grey.Darken2);
                    }
                    if (!string.IsNullOrWhiteSpace(business.AddressLine)) { b.Item().Text(business.AddressLine).FontSize(8.5f).FontColor(Colors.Grey.Darken2); }
                    var contact = string.Join("  |  ", new[]
                    {
                        string.IsNullOrWhiteSpace(business.Phone) ? null : $"Tel: {business.Phone}",
                        string.IsNullOrWhiteSpace(business.Email) ? null : business.Email,
                        string.IsNullOrWhiteSpace(business.Website) ? null : business.Website
                    }.Where(s => s is not null));
                    if (!string.IsNullOrEmpty(contact)) { b.Item().Text(contact).FontSize(8).FontColor(Colors.Grey.Darken1); }
                    if (!string.IsNullOrWhiteSpace(business.TaxRegistrationId)) { b.Item().Text($"{ActiveCurrencyContext.PrimaryTaxIdLabel}: {business.TaxRegistrationId}").FontSize(8).SemiBold().FontColor(Colors.Grey.Darken3); }
                });

                row.ConstantItem(180).AlignRight().Column(d =>
                {
                    d.Item().Text(docTitle).FontSize(14).Bold().FontColor(Colors.Blue.Darken2);
                    d.Item().Text(docNumber).FontSize(10.5f).SemiBold();
                    d.Item().PaddingTop(3).Text($"{primaryDateLabel}: {primaryDate}").FontSize(8.5f);
                    d.Item().Text($"{secondaryDateLabel}: {secondaryDate}").FontSize(8.5f);
                    d.Item().Text($"Status: {status}").FontSize(8).FontColor(Colors.Grey.Darken1);
                });
            });
            col.Item().PaddingTop(8).LineHorizontal(1.2f).LineColor(Colors.Blue.Darken2);
        });
    }

    private static void ComposeLineItemsTable(
        IContainer container,
        IReadOnlyList<DocumentLineItem> items,
        string currencyCode,
        int currencyExponent,
        string rateHeader)
    {
        if (items.Count == 0)
        {
            container.Border(1).BorderColor(Colors.Grey.Lighten2).Padding(16).AlignCenter()
                .Text("No line items recorded on this document.").FontSize(9).Italic().FontColor(Colors.Grey.Darken1);
            return;
        }

        container.Table(table =>
        {
            table.ColumnsDefinition(columns =>
            {
                columns.RelativeColumn(2.6f); // Item
                columns.RelativeColumn(1.1f); // SKU
                columns.RelativeColumn(0.8f); // Qty
                columns.RelativeColumn(0.6f); // Unit
                columns.RelativeColumn(1.1f); // Rate
                columns.RelativeColumn(0.9f); // Disc
                columns.RelativeColumn(0.9f); // Tax
                columns.RelativeColumn(1.2f); // Amount
            });

            // Repeating Header on every page
            table.Header(header =>
            {
                static IContainer HeaderCell(IContainer c) =>
                    c.Background(Colors.Grey.Lighten3).BorderBottom(1).BorderColor(Colors.Grey.Medium)
                     .PaddingVertical(5).PaddingHorizontal(4);

                header.Cell().Element(HeaderCell).Text("Item").FontSize(8).SemiBold();
                header.Cell().Element(HeaderCell).Text("SKU").FontSize(8).SemiBold();
                header.Cell().Element(HeaderCell).AlignRight().Text("Qty").FontSize(8).SemiBold();
                header.Cell().Element(HeaderCell).AlignCenter().Text("Unit").FontSize(8).SemiBold();
                header.Cell().Element(HeaderCell).AlignRight().Text(rateHeader).FontSize(8).SemiBold();
                header.Cell().Element(HeaderCell).AlignRight().Text("Disc.").FontSize(8).SemiBold();
                header.Cell().Element(HeaderCell).AlignRight().Text("Tax").FontSize(8).SemiBold();
                header.Cell().Element(HeaderCell).AlignRight().Text("Amount").FontSize(8).SemiBold();
            });

            for (int i = 0; i < items.Count; i++)
            {
                var item = items[i];
                var bg = i % 2 == 1 ? Colors.Grey.Lighten5 : Colors.White;
                IContainer BodyCell(IContainer c) =>
                    c.Background(bg).BorderBottom(0.5f).BorderColor(Colors.Grey.Lighten2)
                     .PaddingVertical(4).PaddingHorizontal(4);

                table.Cell().Element(BodyCell).Text(item.ProductName).FontSize(8.5f);
                table.Cell().Element(BodyCell).Text(item.Sku).FontSize(8).FontColor(Colors.Grey.Darken2);
                table.Cell().Element(BodyCell).AlignRight().Text(DocumentMoneyFormatter.FormatQuantity(item.QuantityScaled)).FontSize(8.5f);
                table.Cell().Element(BodyCell).AlignCenter().Text(item.UnitCode).FontSize(8);
                table.Cell().Element(BodyCell).AlignRight().Text(DocumentMoneyFormatter.Format(item.UnitPriceMinor, currencyCode, currencyExponent)).FontSize(8);
                table.Cell().Element(BodyCell).AlignRight().Text(item.DiscountMinor > 0 ? DocumentMoneyFormatter.Format(item.DiscountMinor, currencyCode, currencyExponent) : "—").FontSize(8);
                table.Cell().Element(BodyCell).AlignRight().Text(item.LineTaxMinor > 0 ? DocumentMoneyFormatter.Format(item.LineTaxMinor, currencyCode, currencyExponent) : "—").FontSize(8);
                table.Cell().Element(BodyCell).AlignRight().Text(DocumentMoneyFormatter.Format(item.LineTotalMinor, currencyCode, currencyExponent)).FontSize(8.5f).SemiBold();
            }
        });
    }

    private static void ComposeTotalsBox(
        IContainer container,
        string currencyCode,
        int currencyExponent,
        long subtotalMinor,
        long discountMinor,
        long taxableMinor,
        IReadOnlyList<DocumentTaxLine> taxes,
        long shippingMinor,
        long totalMinor,
        long paidMinor,
        long balanceDueMinor,
        bool includePayments)
    {
        string Fmt(long m) => DocumentMoneyFormatter.Format(m, currencyCode, currencyExponent);

        container.Border(1).BorderColor(Colors.Grey.Lighten2).Padding(8).Column(c =>
        {
            c.Spacing(3);
            void AddRow(string label, string val, bool bold = false, string? color = null)
            {
                c.Item().Row(r =>
                {
                    var l = r.RelativeItem().Text(label).FontSize(8.5f);
                    var v = r.AutoItem().Text(val).FontSize(8.5f);
                    if (bold) { l.SemiBold(); v.SemiBold(); }
                    if (color is not null) { l.FontColor(color); v.FontColor(color); }
                });
            }

            AddRow("Subtotal", Fmt(subtotalMinor));
            if (discountMinor > 0)
            {
                AddRow("Discount", $"-{Fmt(discountMinor)}");
                AddRow("Taxable Amount", Fmt(taxableMinor));
            }
            foreach (var tax in taxes)
            {
                var lbl = tax.RateBps > 0 ? $"{tax.Label} ({DocumentMoneyFormatter.FormatRatePercent(tax.RateBps)})" : tax.Label;
                AddRow(lbl, Fmt(tax.AmountMinor));
            }
            if (shippingMinor > 0)
            {
                AddRow("Shipping", Fmt(shippingMinor));
            }
            c.Item().PaddingVertical(2).LineHorizontal(0.8f).LineColor(Colors.Grey.Medium);
            AddRow("Grand Total", Fmt(totalMinor), bold: true, color: Colors.Blue.Darken2);
            if (includePayments)
            {
                AddRow("Amount Paid", Fmt(paidMinor));
                AddRow("Balance Due", Fmt(balanceDueMinor), bold: true, color: balanceDueMinor > 0 ? Colors.Red.Darken2 : Colors.Green.Darken2);
            }
        });
    }

    private static void ComposeTermsAndSignature(IContainer container, DocumentBusinessInfo business)
    {
        container.PaddingTop(16).Row(row =>
        {
            row.RelativeItem(1.45f).Column(c =>
            {
                if (!string.IsNullOrWhiteSpace(business.TermsAndConditions))
                {
                    c.Item().Text("Terms & Conditions").FontSize(8).SemiBold().FontColor(Colors.Grey.Darken2);
                    c.Item().PaddingTop(2).Text(business.TermsAndConditions).FontSize(7.5f).FontColor(Colors.Grey.Darken1);
                }
                else
                {
                    c.Item().Text("Terms & Conditions").FontSize(8).SemiBold().FontColor(Colors.Grey.Darken2);
                    c.Item().PaddingTop(2).Text("Thank you for your business. Please retain this invoice for your records.").FontSize(7.5f).FontColor(Colors.Grey.Darken1);
                }
            });
            row.ConstantItem(24);
            row.RelativeItem(1f).AlignRight().Column(c =>
            {
                c.Item().AlignCenter().Text($"For {business.BusinessName}").FontSize(8).SemiBold().FontColor(Colors.Grey.Darken3);

                var renderedImage = false;
                if (!string.IsNullOrWhiteSpace(business.SignaturePath) && File.Exists(business.SignaturePath))
                {
                    try
                    {
                        var bytes = File.ReadAllBytes(business.SignaturePath);
                        if (bytes.Length > 0)
                        {
                            c.Item().PaddingVertical(3).Height(38).AlignCenter().Image(bytes).FitArea();
                            renderedImage = true;
                        }
                    }
                    catch (IOException)
                    {
                        renderedImage = false;
                    }
                }

                if (!renderedImage)
                {
                    if (!string.IsNullOrWhiteSpace(business.SignatoryName))
                    {
                        c.Item().Height(34).AlignBottom().AlignCenter()
                            .Text(business.SignatoryName.Trim()).FontSize(13).Italic().FontColor(Colors.Blue.Darken3);
                    }
                    else
                    {
                        c.Item().Height(34);
                    }
                }

                c.Item().LineHorizontal(0.8f).LineColor(Colors.Grey.Darken2);
                if (!string.IsNullOrWhiteSpace(business.SignatoryName))
                {
                    c.Item().PaddingTop(2).AlignCenter().Text(business.SignatoryName.Trim()).FontSize(8).SemiBold().FontColor(Colors.Grey.Darken3);
                }
                var title = !string.IsNullOrWhiteSpace(business.SignatoryTitle)
                    ? business.SignatoryTitle.Trim()
                    : "Authorized Signatory";
                c.Item().PaddingTop(1).AlignCenter().Text(title).FontSize(7.5f).FontColor(Colors.Grey.Darken1);
            });
        });
    }

    private static void ComposeFooter(IContainer container, DocumentBusinessInfo business)
    {
        container.BorderTop(0.5f).BorderColor(Colors.Grey.Lighten2).PaddingTop(5).Row(row =>
        {
            var footerText = !string.IsNullOrWhiteSpace(business.FooterText)
                ? business.FooterText
                : "Generated by AXION Inventory • Offline-First Commercial Edition";
            row.RelativeItem().Text(footerText).FontSize(7.5f).FontColor(Colors.Grey.Darken1);
            row.AutoItem().Text(t =>
            {
                t.DefaultTextStyle(x => x.FontSize(7.5f).FontColor(Colors.Grey.Darken1));
                t.Span("Page ");
                t.CurrentPageNumber();
                t.Span(" of ");
                t.TotalPages();
            });
        });
    }
}
