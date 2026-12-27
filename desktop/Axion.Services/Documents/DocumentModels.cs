using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services.Documents;

/// <summary>
/// Currency-aware exact minor-unit formatter used across PDF and print documents.
/// Never hardcodes INR, USD, or any single region's symbol.
/// </summary>
public static class DocumentMoneyFormatter
{
    public static string Format(long minor, string currencyCode, int exponent = 2)
    {
        var exp = Math.Clamp(exponent, 0, 3);
        var divisor = (decimal)Math.Pow(10, exp);
        var amount = minor / divisor;
        return $"{currencyCode} {amount.ToString($"N{exp}", CultureInfo.InvariantCulture)}";
    }

    public static string FormatQuantity(long scaled) =>
        (scaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);

    public static string FormatRatePercent(long bps) =>
        $"{bps / 100m:0.##}%";
}

/// <summary>
/// Business header and branding configuration rendered onto sales invoices and purchase orders.
/// </summary>
public sealed record DocumentBusinessInfo(
    string BusinessName,
    string? LegalName = null,
    string? AddressLine = null,
    string? Phone = null,
    string? Email = null,
    string? Website = null,
    string? TaxRegistrationId = null,
    string? LogoPath = null,
    string PageFormat = "A4",
    string? FooterText = null,
    string? DefaultNotes = null,
    string? TermsAndConditions = null,
    string? BankDetails = null,
    string? SignaturePath = null,
    string? SignatoryName = null,
    string? SignatoryTitle = null)
{
    public bool IsLetter => string.Equals(PageFormat, "Letter", StringComparison.OrdinalIgnoreCase);

    public bool HasSignature =>
        (!string.IsNullOrWhiteSpace(SignaturePath) && File.Exists(SignaturePath)) ||
        !string.IsNullOrWhiteSpace(SignatoryName);

    public static DocumentBusinessInfo FromProfileAndSettings(
        BusinessProfileDto? profile,
        UiSettings uiSettings,
        string fallbackBusinessName = "AXION Inventory")
    {
        var parts = new List<string>();
        if (!string.IsNullOrWhiteSpace(profile?.AddressLine1)) { parts.Add(profile!.AddressLine1!.Trim()); }
        var cityState = string.Join(", ", new[] { profile?.City, profile?.StateProvince, profile?.PostalCode }
            .Where(s => !string.IsNullOrWhiteSpace(s))
            .Select(s => s!.Trim()));
        if (!string.IsNullOrEmpty(cityState)) { parts.Add(cityState); }
        if (!string.IsNullOrWhiteSpace(profile?.CountryCode)) { parts.Add(profile!.CountryCode!.Trim()); }

        return new DocumentBusinessInfo(
            BusinessName: !string.IsNullOrWhiteSpace(profile?.Name) ? profile!.Name : fallbackBusinessName,
            LegalName: profile?.LegalName,
            AddressLine: parts.Count > 0 ? string.Join("\n", parts) : null,
            Phone: profile?.Phone,
            Email: profile?.Email,
            Website: profile?.Website,
            TaxRegistrationId: profile?.TaxRegistrationId,
            LogoPath: uiSettings.DocumentLogoPath,
            PageFormat: uiSettings.DocumentPageFormat,
            FooterText: uiSettings.DocumentFooter,
            DefaultNotes: uiSettings.DocumentDefaultNotes,
            TermsAndConditions: uiSettings.DocumentTermsAndConditions,
            BankDetails: uiSettings.DocumentBankDetails,
            SignaturePath: uiSettings.DocumentSignaturePath,
            SignatoryName: uiSettings.DocumentSignatoryName,
            SignatoryTitle: uiSettings.DocumentSignatoryTitle);
    }
}

/// <summary>
/// Single line item rendered in a sales invoice or purchase order document.
/// Values come directly from the persisted SQLite transaction snapshot.
/// </summary>
public sealed record DocumentLineItem(
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("unit_code")] string UnitCode,
    [property: JsonPropertyName("quantity_scaled")] long QuantityScaled,
    [property: JsonPropertyName("unit_price_minor")] long UnitPriceMinor,
    [property: JsonPropertyName("discount_bps")] long DiscountBps,
    [property: JsonPropertyName("tax_rate_bps")] long TaxRateBps,
    [property: JsonPropertyName("line_tax_minor")] long LineTaxMinor,
    [property: JsonPropertyName("line_total_minor")] long LineTotalMinor)
{
    public long GrossMinor
    {
        get
        {
            var raw = (decimal)UnitPriceMinor * QuantityScaled / 10_000m;
            return (long)Math.Round(raw, MidpointRounding.ToEven);
        }
    }

    public long DiscountMinor
    {
        get
        {
            if (DiscountBps <= 0) { return 0; }
            var disc = (decimal)GrossMinor * DiscountBps / 10_000m;
            return (long)Math.Round(disc, MidpointRounding.ToEven);
        }
    }
}

/// <summary>
/// Tax breakdown row (e.g. CGST/SGST/IGST/VAT/Sales Tax) derived from active regional tax configuration.
/// </summary>
public sealed record DocumentTaxLine(string Label, long RateBps, long AmountMinor);

/// <summary>
/// Complete Sales Invoice document payload (backed by Rust SQLite snapshot).
/// </summary>
public sealed record SalesInvoiceDocument(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("subtotal_minor")] long SubtotalMinor,
    [property: JsonPropertyName("discount_minor")] long DiscountMinor,
    [property: JsonPropertyName("tax_minor")] long TaxMinor,
    [property: JsonPropertyName("shipping_minor")] long ShippingMinor,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("paid_minor")] long PaidMinor,
    [property: JsonPropertyName("invoice_date_ms")] long InvoiceDateMs,
    [property: JsonPropertyName("due_date_ms")] long? DueDateMs,
    [property: JsonPropertyName("customer_name")] string? CustomerName,
    [property: JsonPropertyName("customer_address")] string? CustomerAddress,
    [property: JsonPropertyName("customer_phone")] string? CustomerPhone,
    [property: JsonPropertyName("customer_email")] string? CustomerEmail,
    [property: JsonPropertyName("customer_tax_id")] string? CustomerTaxId,
    [property: JsonPropertyName("notes")] string? Notes,
    [property: JsonPropertyName("items")] IReadOnlyList<DocumentLineItem> Items)
{
    public long TaxableMinor => Math.Max(0, SubtotalMinor - DiscountMinor);
    public long BalanceDueMinor => Math.Max(0, TotalMinor - PaidMinor);
    public string CustomerDisplay => string.IsNullOrWhiteSpace(CustomerName) ? "Walk-in Customer" : CustomerName!;
}

/// <summary>
/// Complete Purchase Order document payload (backed by Rust SQLite snapshot).
/// </summary>
public sealed record PurchaseOrderDocument(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("subtotal_minor")] long SubtotalMinor,
    [property: JsonPropertyName("discount_minor")] long DiscountMinor,
    [property: JsonPropertyName("tax_minor")] long TaxMinor,
    [property: JsonPropertyName("shipping_minor")] long ShippingMinor,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("order_date_ms")] long OrderDateMs,
    [property: JsonPropertyName("expected_date_ms")] long? ExpectedDateMs,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("supplier_address")] string? SupplierAddress,
    [property: JsonPropertyName("supplier_phone")] string? SupplierPhone,
    [property: JsonPropertyName("supplier_email")] string? SupplierEmail,
    [property: JsonPropertyName("supplier_tax_id")] string? SupplierTaxId,
    [property: JsonPropertyName("notes")] string? Notes,
    [property: JsonPropertyName("items")] IReadOnlyList<DocumentLineItem> Items)
{
    public long TaxableMinor => Math.Max(0, SubtotalMinor - DiscountMinor);
}

/// <summary>
/// Helper for splitting total tax across configured regional tax components without hardcoding any country's rules.
/// </summary>
public static class DocumentTaxBreakdownBuilder
{
    public static IReadOnlyList<DocumentTaxLine> Build(long totalTaxMinor, TaxProfileDto? activeProfile)
    {
        if (totalTaxMinor <= 0)
        {
            return [];
        }

        if (activeProfile is null || activeProfile.IsExempt || activeProfile.Components.Count == 0)
        {
            return [new DocumentTaxLine("Tax", 0, totalTaxMinor)];
        }

        var totalRate = activeProfile.Components.Sum(c => c.RateBps);
        if (totalRate <= 0)
        {
            return [new DocumentTaxLine(activeProfile.Name, 0, totalTaxMinor)];
        }

        var result = new List<DocumentTaxLine>(activeProfile.Components.Count);
        long allocated = 0;
        for (int i = 0; i < activeProfile.Components.Count; i++)
        {
            var c = activeProfile.Components[i];
            long share = i == activeProfile.Components.Count - 1
                ? totalTaxMinor - allocated
                : (long)Math.Round((decimal)totalTaxMinor * c.RateBps / totalRate, MidpointRounding.ToEven);
            allocated += share;
            result.Add(new DocumentTaxLine(string.IsNullOrWhiteSpace(c.Label) ? c.Code : c.Label, c.RateBps, share));
        }
        return result;
    }
}
