using System.Text;
using System.Text.RegularExpressions;
using Axion.Services;
using Axion.Services.Documents;
using Xunit;

namespace Axion.Desktop.Tests;

public sealed class DocumentEngineTests
{
    private static DocumentBusinessInfo SampleBusiness(string pageFormat = "A4", string? logoPath = null) =>
        new(
            BusinessName: "KINETICLAB Demo Store",
            LegalName: "KINETICLAB SOLUTIONS",
            AddressLine: "42 Commerce Street\nAustin, TX 78701\nUS",
            Phone: "+1-555-0100",
            Email: "billing@example.com",
            Website: "https://example.com",
            TaxRegistrationId: "TAX-99-123456",
            LogoPath: logoPath,
            PageFormat: pageFormat,
            FooterText: "Thank you for your business!",
            DefaultNotes: "Payment due within 15 days.",
            TermsAndConditions: "Goods once sold are subject to store return policy.",
            BankDetails: "Bank: Demo Bank | Acct: 000123456789");

    private static int CountPdfPages(byte[] pdf)
    {
        var text = Encoding.Latin1.GetString(pdf);
        return Regex.Matches(text, @"/Type\s*/Page\b").Count;
    }

    [Fact]
    public void SalesInvoicePdf_GeneratesValidA4Pdf_WithItemsDiscountsTaxesAndPartialPayment()
    {
        var items = new List<DocumentLineItem>
        {
            new("Assam Gold Tea — Extra Long Wrapping Product Name For Commercial Invoice Verification", "TEA-001", "BOX", 20_000, 1_500, 500, 1_800, 513, 3_363),
            new("Ceramic Mug Set (₹ / € / £ Unicode Check)", "MUG-002", "PCS", 10_000, 2_000, 0, 1_800, 360, 2_360)
        };
        var inv = new SalesInvoiceDocument(
            Id: "inv-1",
            DocNumber: "INV-00001",
            Status: "PARTIALLY_PAID",
            CurrencyCode: "USD",
            SubtotalMinor: 5_000,
            DiscountMinor: 150,
            TaxMinor: 873,
            ShippingMinor: 250,
            TotalMinor: 5_973,
            PaidMinor: 2_000,
            InvoiceDateMs: DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),
            DueDateMs: DateTimeOffset.UtcNow.AddDays(15).ToUnixTimeMilliseconds(),
            CustomerName: "Acme Retail LLC",
            CustomerAddress: "100 Main St, Dallas, TX",
            CustomerPhone: "+1-555-0200",
            CustomerEmail: "ap@acme.example",
            CustomerTaxId: "CUST-TAX-77",
            Notes: "Deliver to receiving dock B.",
            Items: items);

        var profile = new TaxProfileDto
        {
            Name = "GST 18%",
            Components =
            [
                new TaxComponentDto { Code = "CGST", Label = "CGST", RateBps = 900 },
                new TaxComponentDto { Code = "SGST", Label = "SGST", RateBps = 900 }
            ]
        };
        var taxes = DocumentTaxBreakdownBuilder.Build(inv.TaxMinor, profile);
        Assert.Equal(2, taxes.Count);
        Assert.Equal(inv.TaxMinor, taxes.Sum(t => t.AmountMinor));

        var pdf = PdfDocumentGenerator.GenerateSalesInvoicePdf(inv, SampleBusiness("A4"), taxes);
        Assert.True(pdf.Length > 1000);
        Assert.StartsWith("%PDF-", Encoding.ASCII.GetString(pdf, 0, 5));
        Assert.Contains("%%EOF", Encoding.ASCII.GetString(pdf, Math.Max(0, pdf.Length - 64), Math.Min(64, pdf.Length)));
        Assert.True(CountPdfPages(pdf) >= 1);
    }

    [Fact]
    public void SalesInvoicePdf_SupportsMultiPage_AndUsLetter()
    {
        var items = Enumerable.Range(1, 80)
            .Select(i => new DocumentLineItem(
                $"Commercial Product Line Item Number {i} With Descriptive Text",
                $"SKU-{i:000}",
                "PCS",
                10_000,
                1_000,
                0,
                1_000,
                100,
                1_100))
            .ToList();

        var inv = new SalesInvoiceDocument(
            "inv-mp", "INV-00099", "ISSUED", "CAD",
            80_000, 0, 8_000, 0, 88_000, 0,
            DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(), null,
            "Multi-Page Customer", null, null, null, null, null, items);

        var pdf = PdfDocumentGenerator.GenerateSalesInvoicePdf(inv, SampleBusiness("Letter"));
        Assert.StartsWith("%PDF-", Encoding.ASCII.GetString(pdf, 0, 5));
        Assert.True(CountPdfPages(pdf) >= 2, $"Expected multi-page PDF (>=2 pages), got {CountPdfPages(pdf)}");
    }

    [Fact]
    public void PurchaseOrderPdf_GeneratesValidPdf_AndHandlesMissingLogoAndEmptyItems()
    {
        var po = new PurchaseOrderDocument(
            "po-1", "PO-00001", "APPROVED", "EUR",
            0, 0, 0, 0, 0,
            DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),
            DateTimeOffset.UtcNow.AddDays(7).ToUnixTimeMilliseconds(),
            "Euro Supply GmbH", "Berlin, DE", "+49-30-5555", "orders@euro.example", "DE123456789",
            "Call before delivery", []);

        var pdf = PdfDocumentGenerator.GeneratePurchaseOrderPdf(
            po,
            SampleBusiness("A4", logoPath: @"Z:\does-not-exist\missing-logo.png"));
        Assert.True(pdf.Length > 500);
        Assert.StartsWith("%PDF-", Encoding.ASCII.GetString(pdf, 0, 5));
    }

    [Fact]
    public void DocumentMoneyFormatter_AndTaxBreakdown_AreExact()
    {
        Assert.Equal("USD 123.45", DocumentMoneyFormatter.Format(12_345, "USD", 2));
        Assert.Equal("JPY 1,234", DocumentMoneyFormatter.Format(1_234, "JPY", 0));
        Assert.Equal("2.5", DocumentMoneyFormatter.FormatQuantity(25_000));
        Assert.Equal("18%", DocumentMoneyFormatter.FormatRatePercent(1_800));

        var split = DocumentTaxBreakdownBuilder.Build(101, new TaxProfileDto
        {
            Name = "Split",
            Components =
            [
                new TaxComponentDto { Code = "A", Label = "Tax A", RateBps = 500 },
                new TaxComponentDto { Code = "B", Label = "Tax B", RateBps = 500 }
            ]
        });
        Assert.Equal(101, split.Sum(t => t.AmountMinor));
    }
}
