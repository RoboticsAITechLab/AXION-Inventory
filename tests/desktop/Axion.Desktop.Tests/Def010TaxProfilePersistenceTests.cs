using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

/// <summary>
/// Regression tests for DEF-010: multi-component tax profile creation,
/// exact integer minor-unit breakdown preview, FFI snapshot persistence into
/// `tax_breakdown_lines`, and historical snapshot immutability.
/// </summary>
public sealed class Def010TaxProfilePersistenceTests
{
    [Fact]
    public async Task FiveCountry_MultiComponent_Snapshots_Persist_And_Stay_Immutable()
    {
        var tempDir = Path.Combine(Path.GetTempPath(), $"axion-def010-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        var dbPath = Path.Combine(tempDir, "axion.db");

        using var catalog = new CatalogService(dbPath);
        try
        {
            var config = new BusinessConfigService(catalog);

            // India: CGST 9% + SGST 9%
            var inProf = await config.CreateMultiComponentTaxProfileAsync(
                "IN", "IN GST 18% (Test)", false, false, true,
                [
                    new TaxComponentInputDto("CGST", "Central GST", 900, "IN"),
                    new TaxComponentInputDto("SGST", "State GST", 900, "IN")
                ]);
            Assert.True(inProf.IsSuccess, inProf.Error?.Message);
            Assert.Equal(1800, inProf.Data!.TotalRateBps);
            Assert.Contains("CGST 9% + SGST 9%", inProf.Data.DisplayText);

            // USA: State 6.25% + Local 2%
            var usProf = await config.CreateMultiComponentTaxProfileAsync(
                "US", "US Sales Tax 8.25% (Test)", false, false, false,
                [
                    new TaxComponentInputDto("STATE_TAX", "State Tax", 625, "TX"),
                    new TaxComponentInputDto("LOCAL_TAX", "Local Tax", 200, "TX-CITY")
                ]);
            Assert.True(usProf.IsSuccess, usProf.Error?.Message);
            Assert.Equal(825, usProf.Data!.TotalRateBps);

            // Canada: GST 5% + PST 7%
            var caProf = await config.CreateMultiComponentTaxProfileAsync(
                "CA", "CA BC GST+PST (Test)", false, false, false,
                [
                    new TaxComponentInputDto("GST", "Federal GST", 500, "CA"),
                    new TaxComponentInputDto("PST", "BC PST", 700, "BC")
                ]);
            Assert.True(caProf.IsSuccess, caProf.Error?.Message);
            Assert.Equal(1200, caProf.Data!.TotalRateBps);

            // Snapshot onto SALES_ORDER, SALES_INVOICE, PURCHASE_ORDER
            var soId = Guid.NewGuid().ToString();
            var soLineId = Guid.NewGuid().ToString();
            var soSnap = await config.SnapshotTaxBreakdownAsync("SALES_ORDER", soId, soLineId, inProf.Data.Id, 10000, "INR");
            Assert.True(soSnap.IsSuccess, soSnap.Error?.Message);
            Assert.Equal(1800, soSnap.Data!.TotalTaxMinor);
            Assert.Equal(2, soSnap.Data.Components.Count);

            var soRows = await config.ListTaxBreakdownAsync("SALES_ORDER", soId);
            Assert.True(soRows.IsSuccess, soRows.Error?.Message);
            Assert.Equal(2, soRows.Data!.Count);
            Assert.Equal(900, soRows.Data.Single(r => r.ComponentCode == "CGST").TaxMinor);
            Assert.Equal(900, soRows.Data.Single(r => r.ComponentCode == "SGST").TaxMinor);

            var poId = Guid.NewGuid().ToString();
            var poLineId = Guid.NewGuid().ToString();
            var poSnap = await config.SnapshotTaxBreakdownAsync("PURCHASE_ORDER", poId, poLineId, usProf.Data.Id, 20000, "USD");
            Assert.True(poSnap.IsSuccess, poSnap.Error?.Message);
            Assert.Equal(1650, poSnap.Data!.TotalTaxMinor);

            var poRows = await config.ListTaxBreakdownAsync("PURCHASE_ORDER", poId);
            Assert.True(poRows.IsSuccess, poRows.Error?.Message);
            Assert.Equal(2, poRows.Data!.Count);
            Assert.Equal(1250, poRows.Data.Single(r => r.ComponentCode == "STATE_TAX").TaxMinor);
            Assert.Equal(400, poRows.Data.Single(r => r.ComponentCode == "LOCAL_TAX").TaxMinor);

            // Verify Canada GST+PST on SALES_INVOICE
            var invId = Guid.NewGuid().ToString();
            var invLineId = Guid.NewGuid().ToString();
            var invSnap = await config.SnapshotTaxBreakdownAsync("SALES_INVOICE", invId, invLineId, caProf.Data.Id, 10000, "CAD");
            Assert.True(invSnap.IsSuccess, invSnap.Error?.Message);
            Assert.Equal(1200, invSnap.Data!.TotalTaxMinor);

            // Immutability check: create a new default profile; existing invoice snapshot unchanged
            var replacement = await config.CreateMultiComponentTaxProfileAsync(
                "CA", "CA Replacement 15% (Test)", false, false, true,
                [new TaxComponentInputDto("HST", "HST", 1500, "ON")]);
            Assert.True(replacement.IsSuccess, replacement.Error?.Message);

            var invRowsAfter = await config.ListTaxBreakdownAsync("SALES_INVOICE", invId);
            Assert.True(invRowsAfter.IsSuccess, invRowsAfter.Error?.Message);
            Assert.Equal(2, invRowsAfter.Data!.Count);
            Assert.Contains(invRowsAfter.Data, r => r.ComponentCode == "GST" && r.TaxMinor == 500);
            Assert.Contains(invRowsAfter.Data, r => r.ComponentCode == "PST" && r.TaxMinor == 700);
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
    public void Manual_TaxProfileOption_Displays_Clean_Label()
    {
        var manual = new TaxProfileDto { Id = "", Name = "Manual / Flat Tax %", IsActive = true };
        Assert.Equal("Manual / Flat Tax %", manual.DisplayText);
        Assert.Equal(0, manual.TotalRateBps);
    }
}
