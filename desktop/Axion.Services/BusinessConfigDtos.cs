using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services;

/// <summary>
/// Holds the active business currency &amp; regional formatting rules loaded from SQLite.
/// Eliminates hardcoded INR / ₹ assumptions across desktop presentation layers.
/// </summary>
public static class ActiveCurrencyContext
{
    public static string CurrencyCode { get; private set; } = "USD";
    public static string CurrencySymbol { get; private set; } = "$";
    public static int MinorUnitExponent { get; private set; } = 2;
    public static string DecimalSeparator { get; private set; } = ".";
    public static string ThousandsSeparator { get; private set; } = ",";
    public static string Timezone { get; private set; } = "UTC";

    public static void Apply(RegionalSettingsDto settings)
    {
        CurrencyCode = settings.CurrencyCode;
        CurrencySymbol = settings.CurrencySymbol;
        MinorUnitExponent = settings.MinorUnitExponent;
        DecimalSeparator = string.IsNullOrEmpty(settings.DecimalSeparator) ? "." : settings.DecimalSeparator;
        ThousandsSeparator = settings.ThousandsSeparator ?? ",";
        Timezone = string.IsNullOrWhiteSpace(settings.Timezone) ? "UTC" : settings.Timezone;
    }

    public static string FormatMinor(long minor)
    {
        var divisor = (decimal)Math.Pow(10, MinorUnitExponent);
        var amount = minor / divisor;
        var nfi = new NumberFormatInfo
        {
            NumberDecimalDigits = MinorUnitExponent,
            NumberDecimalSeparator = DecimalSeparator,
            NumberGroupSeparator = ThousandsSeparator
        };
        var formatted = amount.ToString("N", nfi);
        return $"{CurrencySymbol}{formatted}";
    }
}

public sealed class BusinessProfileDto
{
    [JsonPropertyName("business_id")] public string BusinessId { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("legal_name")] public string? LegalName { get; set; }
    [JsonPropertyName("tax_registration_id")] public string? TaxRegistrationId { get; set; }
    [JsonPropertyName("address_line1")] public string? AddressLine1 { get; set; }
    [JsonPropertyName("city")] public string? City { get; set; }
    [JsonPropertyName("state_province")] public string? StateProvince { get; set; }
    [JsonPropertyName("postal_code")] public string? PostalCode { get; set; }
    [JsonPropertyName("country_code")] public string CountryCode { get; set; } = "US";
    [JsonPropertyName("phone")] public string? Phone { get; set; }
    [JsonPropertyName("email")] public string? Email { get; set; }
    [JsonPropertyName("website")] public string? Website { get; set; }
    [JsonPropertyName("default_currency")] public string DefaultCurrency { get; set; } = "USD";
    [JsonPropertyName("timezone")] public string Timezone { get; set; } = "UTC";
}

public sealed class RegionalSettingsDto
{
    [JsonPropertyName("country_code")] public string CountryCode { get; set; } = "US";
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "USD";
    [JsonPropertyName("currency_symbol")] public string CurrencySymbol { get; set; } = "$";
    [JsonPropertyName("minor_unit_exponent")] public int MinorUnitExponent { get; set; } = 2;
    [JsonPropertyName("timezone")] public string Timezone { get; set; } = "UTC";
    [JsonPropertyName("date_format")] public string DateFormat { get; set; } = "yyyy-MM-dd";
    [JsonPropertyName("time_format")] public string TimeFormat { get; set; } = "HH:mm";
    [JsonPropertyName("decimal_separator")] public string DecimalSeparator { get; set; } = ".";
    [JsonPropertyName("thousands_separator")] public string ThousandsSeparator { get; set; } = ",";
    [JsonPropertyName("measurement_system")] public string MeasurementSystem { get; set; } = "IMPERIAL";
}

public sealed class TaxComponentDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("label")] public string Label { get; set; } = "";
    [JsonPropertyName("rate_bps")] public long RateBps { get; set; }
    [JsonPropertyName("jurisdiction")] public string? Jurisdiction { get; set; }
    [JsonPropertyName("hsn_sac_code")] public string? HsnSacCode { get; set; }
}

public sealed class TaxProfileDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("region_code")] public string RegionCode { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("is_inclusive")] public bool IsInclusive { get; set; }
    [JsonPropertyName("is_exempt")] public bool IsExempt { get; set; }
    [JsonPropertyName("is_default")] public bool IsDefault { get; set; }
    [JsonPropertyName("is_active")] public bool IsActive { get; set; }
    [JsonPropertyName("components")] public List<TaxComponentDto> Components { get; set; } = [];

    public string SummaryDisplay => IsExempt
        ? "Exempt (0%)"
        : string.Join(" + ", Components.Select(c => $"{c.Code} {c.RateBps / 100.0m:0.##}%"));
    public string PricingModeDisplay => IsInclusive ? "Inclusive" : "Exclusive";
}

public sealed class CloudConfigDto
{
    [JsonPropertyName("operating_mode")] public string OperatingMode { get; set; } = "DESKTOP_ONLY";
    [JsonPropertyName("sync_endpoint_url")] public string? SyncEndpointUrl { get; set; }
    [JsonPropertyName("tenant_id")] public string? TenantId { get; set; }
    [JsonPropertyName("version")] public long Version { get; set; } = 1;
}
