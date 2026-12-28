using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

public sealed class GlobalConfigTests
{
    [Fact]
    public void ActiveCurrencyContext_FormatsTwoDecimalUsdAndEur()
    {
        ActiveCurrencyContext.Apply(new RegionalSettingsDto
        {
            CountryCode = "US",
            CurrencyCode = "USD",
            CurrencySymbol = "$",
            MinorUnitExponent = 2,
            DecimalSeparator = ".",
            ThousandsSeparator = ",",
            DateFormat = "MM/dd/yyyy",
            Timezone = "America/New_York"
        });
        Assert.Equal("$1,234.56", ActiveCurrencyContext.FormatMinor(123456));
        Assert.Equal("12/27/2026", ActiveCurrencyContext.FormatDate(new DateTimeOffset(2026, 12, 27, 0, 0, 0, TimeSpan.Zero)));

        ActiveCurrencyContext.Apply(new RegionalSettingsDto
        {
            CountryCode = "DE",
            CurrencyCode = "EUR",
            CurrencySymbol = "€",
            MinorUnitExponent = 2,
            DecimalSeparator = ",",
            ThousandsSeparator = ".",
            DateFormat = "dd.MM.yyyy",
            Timezone = "Europe/Berlin"
        });
        Assert.Equal("€1.234,56", ActiveCurrencyContext.FormatMinor(123456));
        Assert.Equal("27.12.2026", ActiveCurrencyContext.FormatDate(new DateTimeOffset(2026, 12, 27, 0, 0, 0, TimeSpan.Zero)));
    }

    [Fact]
    public void ActiveCurrencyContext_FormatsZeroAndThreeDecimalCurrencies()
    {
        ActiveCurrencyContext.Apply(new RegionalSettingsDto
        {
            CountryCode = "JP",
            CurrencyCode = "JPY",
            CurrencySymbol = "¥",
            MinorUnitExponent = 0,
            DecimalSeparator = ".",
            ThousandsSeparator = ",",
            DateFormat = "yyyy/MM/dd",
            Timezone = "Asia/Tokyo"
        });
        Assert.Equal("¥12,345", ActiveCurrencyContext.FormatMinor(12345));

        ActiveCurrencyContext.Apply(new RegionalSettingsDto
        {
            CountryCode = "KW",
            CurrencyCode = "KWD",
            CurrencySymbol = "KWD",
            MinorUnitExponent = 3,
            DecimalSeparator = ".",
            ThousandsSeparator = ",",
            DateFormat = "dd/MM/yyyy",
            Timezone = "Asia/Kuwait"
        });
        Assert.Equal("KWD1,234.567", ActiveCurrencyContext.FormatMinor(1234567));
    }

    [Fact]
    public void ActiveCurrencyContext_AppliesCountryTaxMetadata()
    {
        ActiveCurrencyContext.ApplyCountryMetadata(new CountryMetadataDto
        {
            Code = "AU",
            Name = "Australia",
            TaxRegimeName = "GST",
            PrimaryTaxIdLabel = "ABN"
        });
        Assert.Equal("GST", ActiveCurrencyContext.TaxRegimeName);
        Assert.Equal("ABN", ActiveCurrencyContext.PrimaryTaxIdLabel);
    }
}
