using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

/// <summary>
/// Independent calculation oracle tests verifying minor-unit precision,
/// exclusive/inclusive tax math, rounding boundaries, and DEF-008 timezone normalization.
/// </summary>
public sealed class GlobalTaxOracleTests
{
    private static long OracleExclusiveTax(long netMinor, long rateBps) =>
        (long)Math.Round((decimal)netMinor * rateBps / 10_000m, 0, MidpointRounding.ToEven);

    private static (long TaxableMinor, long TaxMinor) OracleInclusiveSplit(long grossMinor, long totalRateBps)
    {
        var taxable = (long)Math.Round((decimal)grossMinor * 10_000m / (10_000m + totalRateBps), 0, MidpointRounding.ToEven);
        return (taxable, grossMinor - taxable);
    }

    [Theory]
    [InlineData(0, 1800, 0)]          // 0.00 @ 18%
    [InlineData(1, 1800, 0)]          // 0.01 @ 18% -> 0.0018 -> 0
    [InlineData(5, 1000, 0)]          // 0.05 @ 10% -> 0.005 -> banker's round to even 0
    [InlineData(10, 500, 0)]          // 0.10 @ 5% -> 0.005 -> banker's round to even 0
    [InlineData(9999, 1000, 1000)]    // 99.99 @ 10% -> 9.999 -> 10.00
    [InlineData(10000, 825, 825)]     // US TX+Austin 100.00 @ 8.25%
    [InlineData(99999, 2000, 20000)]  // UK 999.99 @ 20% -> 199.998 -> 200.00
    [InlineData(123456, 1900, 23457)] // DE 1234.56 @ 19% -> 234.5664 -> 234.57
    public void ExclusiveTax_Oracle_Matches_Expected_Bankers_Rounding(long netMinor, long rateBps, long expectedTax)
    {
        Assert.Equal(expectedTax, OracleExclusiveTax(netMinor, rateBps));
    }

    [Theory]
    [InlineData(11000, 1000, 10000, 1000)]  // 110.00 @ 10% inclusive
    [InlineData(11900, 1900, 10000, 1900)]  // DE 119.00 @ 19% inclusive
    [InlineData(12000, 2000, 10000, 2000)]  // UK 120.00 @ 20% inclusive
    [InlineData(10001, 1800, 8475, 1526)]   // Odd gross IN 100.01 @ 18% inclusive -> exact sum
    public void InclusiveTax_Oracle_Conserves_Gross_Total(long grossMinor, long rateBps, long expectedBase, long expectedTax)
    {
        var (baseMinor, taxMinor) = OracleInclusiveSplit(grossMinor, rateBps);
        Assert.Equal(expectedBase, baseMinor);
        Assert.Equal(expectedTax, taxMinor);
        Assert.Equal(grossMinor, baseMinor + taxMinor);
    }

    [Fact]
    public void Timezone_Utc_Applies_And_Never_Becomes_Blank()
    {
        ActiveCurrencyContext.Apply(new RegionalSettingsDto
        {
            CountryCode = "US",
            CurrencyCode = "USD",
            CurrencySymbol = "$",
            MinorUnitExponent = 2,
            Timezone = "UTC"
        });
        Assert.Equal("UTC", ActiveCurrencyContext.Timezone);

        ActiveCurrencyContext.Apply(new RegionalSettingsDto
        {
            CountryCode = "US",
            CurrencyCode = "USD",
            CurrencySymbol = "$",
            MinorUnitExponent = 2,
            Timezone = "   "
        });
        Assert.Equal("UTC", ActiveCurrencyContext.Timezone);
    }
}
