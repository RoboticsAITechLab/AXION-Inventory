using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

/// <summary>
/// Real FFI-backed calculation oracle tests invoking the compiled Rust `axion_core.dll`
/// via `CatalogService` + `BusinessConfigService.CalculateTaxPreviewAsync` against an
/// isolated temporary SQLite database.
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

    [Fact]
    public async Task RustFfi_TaxPreview_Matches_Independent_Oracle_For_Us_Uk_De_And_In()
    {
        var tempDir = Path.Combine(Path.GetTempPath(), $"axion-oracle-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        var dbPath = Path.Combine(tempDir, "axion.db");

        using var catalog = new CatalogService(dbPath);
        try
        {
            var config = new BusinessConfigService(catalog);

            // 1. UK Standard VAT 20% exclusive (GBP)
            var ukProf = await config.CreateTaxProfileAsync("EU", "UK Std 20% (Test)", false, false, false, "VAT", "Standard VAT", 2000, "GB", null);
            Assert.True(ukProf.IsSuccess, ukProf.Error?.Message);
            var ukRes = await config.CalculateTaxPreviewAsync(ukProf.Data!.Id, 123456, "GBP");
            Assert.True(ukRes.IsSuccess, ukRes.Error?.Message);
            var ukExpected = OracleExclusiveTax(123456, 2000);
            Assert.Equal(ukExpected, ukRes.Data!.TotalTaxMinor);
            Assert.Equal(123456 + ukExpected, ukRes.Data.TotalMinor);

            // 2. Germany Standard VAT 19% inclusive (EUR)
            var deProf = await config.CreateTaxProfileAsync("EU", "DE VAT 19% Incl (Test)", true, false, false, "VAT", "MwSt", 1900, "DE", null);
            Assert.True(deProf.IsSuccess, deProf.Error?.Message);
            var deRes = await config.CalculateTaxPreviewAsync(deProf.Data!.Id, 11900, "EUR");
            Assert.True(deRes.IsSuccess, deRes.Error?.Message);
            var (deBase, deTax) = OracleInclusiveSplit(11900, 1900);
            Assert.Equal(deBase, deRes.Data!.TaxableMinor);
            Assert.Equal(deTax, deRes.Data.TotalTaxMinor);
            Assert.Equal(11900, deRes.Data.TotalMinor);

            // 3. India GST 18% inclusive odd gross (INR)
            var inProf = await config.CreateTaxProfileAsync("IN", "IN GST 18% Incl (Test)", true, false, false, "GST", "GST", 1800, "IN", null);
            Assert.True(inProf.IsSuccess, inProf.Error?.Message);
            var inRes = await config.CalculateTaxPreviewAsync(inProf.Data!.Id, 10001, "INR");
            Assert.True(inRes.IsSuccess, inRes.Error?.Message);
            var (inBase, inTax) = OracleInclusiveSplit(10001, 1800);
            Assert.Equal(inBase, inRes.Data!.TaxableMinor);
            Assert.Equal(inTax, inRes.Data.TotalTaxMinor);
            Assert.Equal(10001, inRes.Data.TaxableMinor + inRes.Data.TotalTaxMinor);

            // 4. US Sales Tax 8.25% exclusive (USD) + negative input rejected
            var usProf = await config.CreateTaxProfileAsync("US", "US TX 8.25% (Test)", false, false, false, "SALES_TAX", "TX Sales Tax", 825, "TX", null);
            Assert.True(usProf.IsSuccess, usProf.Error?.Message);
            var usRes = await config.CalculateTaxPreviewAsync(usProf.Data!.Id, 10000, "USD");
            Assert.True(usRes.IsSuccess, usRes.Error?.Message);
            Assert.Equal(OracleExclusiveTax(10000, 825), usRes.Data!.TotalTaxMinor);

            var neg = await config.CalculateTaxPreviewAsync(usProf.Data.Id, -100, "USD");
            Assert.False(neg.IsSuccess);
        }
        finally
        {
            catalog.Dispose();
            if (Directory.Exists(tempDir))
            {
                try { Directory.Delete(tempDir, true); } catch { }
            }
        }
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
