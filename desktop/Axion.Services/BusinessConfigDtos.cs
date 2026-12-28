using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services;

/// <summary>
/// Holds the active business currency &amp; regional formatting rules loaded from SQLite.
/// Eliminates hardcoded INR / ₹ assumptions across desktop presentation layers.
/// </summary>
public static class ActiveCurrencyContext
{
    public static string CountryCode { get; private set; } = "US";
    public static string CurrencyCode { get; private set; } = "USD";
    public static string CurrencySymbol { get; private set; } = "$";
    public static int MinorUnitExponent { get; private set; } = 2;
    public static string DecimalSeparator { get; private set; } = ".";
    public static string ThousandsSeparator { get; private set; } = ",";
    public static string DateFormat { get; private set; } = "yyyy-MM-dd";
    public static string TimeFormat { get; private set; } = "HH:mm";
    public static string Timezone { get; private set; } = "UTC";
    public static string TaxRegimeName { get; private set; } = "Tax";
    public static string PrimaryTaxIdLabel { get; private set; } = "Tax ID";

    public static void Apply(RegionalSettingsDto settings)
    {
        CountryCode = string.IsNullOrWhiteSpace(settings.CountryCode) ? "US" : settings.CountryCode;
        CurrencyCode = settings.CurrencyCode;
        CurrencySymbol = settings.CurrencySymbol;
        MinorUnitExponent = settings.MinorUnitExponent;
        DecimalSeparator = string.IsNullOrEmpty(settings.DecimalSeparator) ? "." : settings.DecimalSeparator;
        ThousandsSeparator = settings.ThousandsSeparator ?? ",";
        DateFormat = string.IsNullOrWhiteSpace(settings.DateFormat) ? "yyyy-MM-dd" : settings.DateFormat;
        TimeFormat = string.IsNullOrWhiteSpace(settings.TimeFormat) ? "HH:mm" : settings.TimeFormat;
        Timezone = string.IsNullOrWhiteSpace(settings.Timezone) ? "UTC" : settings.Timezone;
    }

    public static void ApplyCountryMetadata(CountryMetadataDto? meta)
    {
        if (meta is null) { return; }
        TaxRegimeName = string.IsNullOrWhiteSpace(meta.TaxRegimeName) ? "Tax" : meta.TaxRegimeName;
        PrimaryTaxIdLabel = string.IsNullOrWhiteSpace(meta.PrimaryTaxIdLabel) ? "Tax ID" : meta.PrimaryTaxIdLabel;
    }

    public static string FormatDate(DateTimeOffset date) =>
        date.ToString(DateFormat, CultureInfo.InvariantCulture);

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
    [JsonPropertyName("country_code")] public string? CountryCode { get; set; }
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("is_inclusive")] public bool IsInclusive { get; set; }
    [JsonPropertyName("is_exempt")] public bool IsExempt { get; set; }
    [JsonPropertyName("is_default")] public bool IsDefault { get; set; }
    [JsonPropertyName("is_active")] public bool IsActive { get; set; }
    [JsonPropertyName("components")] public List<TaxComponentDto> Components { get; set; } = [];

    public string CountryDisplay => string.IsNullOrWhiteSpace(CountryCode) ? "—" : CountryCode;
    public string SummaryDisplay => IsExempt
        ? "Exempt (0%)"
        : string.Join(" + ", Components.Select(c => $"{c.Code} {c.RateBps / 100.0m:0.##}%"));
    public string PricingModeDisplay => IsInclusive ? "Inclusive" : "Exclusive";
    public long TotalRateBps => IsExempt ? 0 : Components.Sum(c => c.RateBps);
    public string DisplayText => string.IsNullOrEmpty(Id)
        ? "Manual / Flat Tax %"
        : (string.IsNullOrWhiteSpace(CountryCode)
            ? $"{Name} — {SummaryDisplay} ({PricingModeDisplay})"
            : $"[{CountryCode}] {Name} — {SummaryDisplay} ({PricingModeDisplay})");
}

public sealed record TaxComponentInputDto(
    string Code,
    string Label,
    long RateBps,
    string? Jurisdiction = null,
    string? HsnSacCode = null);

public sealed class CloudConfigDto
{
    [JsonPropertyName("operating_mode")] public string OperatingMode { get; set; } = "DESKTOP_ONLY";
    [JsonPropertyName("sync_endpoint_url")] public string? SyncEndpointUrl { get; set; }
    [JsonPropertyName("tenant_id")] public string? TenantId { get; set; }
    [JsonPropertyName("version")] public long Version { get; set; } = 1;
}

public sealed class TaxIdTypeMetadataDto
{
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("label")] public string Label { get; set; } = "";
    [JsonPropertyName("commonly_required")] public bool CommonlyRequired { get; set; }
    [JsonPropertyName("format_hint")] public string FormatHint { get; set; } = "";

    public string DisplayText => string.IsNullOrWhiteSpace(FormatHint) ? Label : $"{Label} ({FormatHint})";
}

public sealed class CountryMetadataDto
{
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("region")] public string Region { get; set; } = "";
    [JsonPropertyName("default_currency")] public string DefaultCurrency { get; set; } = "USD";
    [JsonPropertyName("default_timezone")] public string DefaultTimezone { get; set; } = "UTC";
    [JsonPropertyName("supported_timezones")] public List<string> SupportedTimezones { get; set; } = [];
    [JsonPropertyName("date_format")] public string DateFormat { get; set; } = "yyyy-MM-dd";
    [JsonPropertyName("time_format")] public string TimeFormat { get; set; } = "HH:mm";
    [JsonPropertyName("decimal_separator")] public string DecimalSeparator { get; set; } = ".";
    [JsonPropertyName("thousands_separator")] public string ThousandsSeparator { get; set; } = ",";
    [JsonPropertyName("measurement_system")] public string MeasurementSystem { get; set; } = "METRIC";
    [JsonPropertyName("phone_dial_code")] public string PhoneDialCode { get; set; } = "";
    [JsonPropertyName("address_format")] public string AddressFormat { get; set; } = "";
    [JsonPropertyName("subdivision_label")] public string SubdivisionLabel { get; set; } = "State / Province";
    [JsonPropertyName("postal_code_label")] public string PostalCodeLabel { get; set; } = "Postal Code";
    [JsonPropertyName("tax_regime_code")] public string TaxRegimeCode { get; set; } = "CUSTOM";
    [JsonPropertyName("tax_regime_name")] public string TaxRegimeName { get; set; } = "Custom Tax Regime";
    [JsonPropertyName("primary_tax_id_type")] public string PrimaryTaxIdType { get; set; } = "TAX_ID";
    [JsonPropertyName("primary_tax_id_label")] public string PrimaryTaxIdLabel { get; set; } = "Tax ID";
    [JsonPropertyName("tax_id_types")] public List<TaxIdTypeMetadataDto> TaxIdTypes { get; set; } = [];

    public string DisplayText => $"{Code} — {Name} ({Region})";
}

public sealed class CurrencyMetadataDto
{
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("symbol")] public string Symbol { get; set; } = "";
    [JsonPropertyName("minor_unit_exponent")] public int MinorUnitExponent { get; set; } = 2;

    public string DisplayText => $"{Code} ({Symbol}) — {Name} [{MinorUnitExponent} dp]";
}

public sealed class BusinessTaxIdentifierDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("identifier_type")] public string IdentifierType { get; set; } = "";
    [JsonPropertyName("label")] public string Label { get; set; } = "";
    [JsonPropertyName("value")] public string Value { get; set; } = "";
    [JsonPropertyName("jurisdiction")] public string? Jurisdiction { get; set; }
    [JsonPropertyName("is_primary")] public bool IsPrimary { get; set; }
    [JsonPropertyName("is_required")] public bool IsRequired { get; set; }
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }
    [JsonPropertyName("updated_at")] public long UpdatedAt { get; set; }

    public string PrimaryDisplay => IsPrimary ? "Primary" : "";
}

public sealed class ComputedTaxComponentDto
{
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("label")] public string Label { get; set; } = "";
    [JsonPropertyName("jurisdiction")] public string? Jurisdiction { get; set; }
    [JsonPropertyName("rate_bps")] public long RateBps { get; set; }
    [JsonPropertyName("taxable_minor")] public long TaxableMinor { get; set; }
    [JsonPropertyName("tax_minor")] public long TaxMinor { get; set; }
}

public sealed class TaxCalculationResultDto
{
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "";
    [JsonPropertyName("is_inclusive")] public bool IsInclusive { get; set; }
    [JsonPropertyName("is_exempt")] public bool IsExempt { get; set; }
    [JsonPropertyName("total_rate_bps")] public long TotalRateBps { get; set; }
    [JsonPropertyName("taxable_minor")] public long TaxableMinor { get; set; }
    [JsonPropertyName("total_tax_minor")] public long TotalTaxMinor { get; set; }
    [JsonPropertyName("total_minor")] public long TotalMinor { get; set; }
    [JsonPropertyName("components")] public List<ComputedTaxComponentDto> Components { get; set; } = [];
}

public sealed class TaxBreakdownLineDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("document_type")] public string DocumentType { get; set; } = "";
    [JsonPropertyName("document_id")] public string DocumentId { get; set; } = "";
    [JsonPropertyName("line_id")] public string LineId { get; set; } = "";
    [JsonPropertyName("tax_profile_id")] public string? TaxProfileId { get; set; }
    [JsonPropertyName("component_code")] public string ComponentCode { get; set; } = "";
    [JsonPropertyName("component_label")] public string ComponentLabel { get; set; } = "";
    [JsonPropertyName("jurisdiction")] public string? Jurisdiction { get; set; }
    [JsonPropertyName("rate_bps")] public long RateBps { get; set; }
    [JsonPropertyName("is_inclusive")] public bool IsInclusive { get; set; }
    [JsonPropertyName("taxable_minor")] public long TaxableMinor { get; set; }
    [JsonPropertyName("tax_minor")] public long TaxMinor { get; set; }
    [JsonPropertyName("currency_code")] public string CurrencyCode { get; set; } = "";
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }
}
