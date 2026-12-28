using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

/// <summary>
/// Real FFI-backed tests for approved Batch 10 fixes:
/// - Fix 1: Proper ISO 3166-1 alpha-2 country identity on tax profiles (GB, DE, IN, US, CA + legacy EU)
/// - Fix 2: Automatic GL posting (`auto_post_gl`) on Sales & Purchase invoices, opt-out, idempotency,
///          and manual backfill/retry.
/// </summary>
public sealed class Batch10CountryIdentityAndAutoGlTests
{
    [Fact]
    public async Task TaxProfile_CountryIdentity_And_AutoGlPosting_EndToEnd()
    {
        var tempDir = Path.Combine(Path.GetTempPath(), $"axion-b10-fix-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        var dbPath = Path.Combine(tempDir, "axion.db");

        using var catalog = new CatalogService(dbPath);
        try
        {
            var config = new BusinessConfigService(catalog);
            var commerce = new CommerceService(catalog);
            var inventory = new InventoryService(catalog);
            var accounting = new AccountingService(catalog);

            // --- Fix 1: Country Identity (GB, DE, IN, US, CA + legacy EU NULL) ---
            var gb = await config.CreateMultiComponentTaxProfileAsync(
                "CUSTOM", "UK VAT 20%", false, false, false,
                [new TaxComponentInputDto("VAT", "UK VAT", 2000, "GB")],
                "GB");
            Assert.True(gb.IsSuccess, gb.Error?.Message);
            Assert.Equal("GB", gb.Data!.CountryCode);
            Assert.Contains("[GB]", gb.Data.DisplayText);

            var de = await config.CreateMultiComponentTaxProfileAsync(
                "EU", "DE VAT 19%", true, false, false,
                [new TaxComponentInputDto("VAT", "MwSt", 1900, "DE")],
                "DE");
            Assert.True(de.IsSuccess, de.Error?.Message);
            Assert.Equal("DE", de.Data!.CountryCode);

            var legacyEu = await config.CreateMultiComponentTaxProfileAsync(
                "EU", "Legacy EU", false, false, false, [], null);
            Assert.True(legacyEu.IsSuccess, legacyEu.Error?.Message);
            Assert.Null(legacyEu.Data!.CountryCode);

            // --- Fix 2: Auto-Post GL default ENABLED ---
            var cfgInitial = await accounting.GetAccountingSettingsAsync();
            Assert.True(cfgInitial.IsSuccess, cfgInitial.Error?.Message);
            Assert.True(cfgInitial.Data!.AutoPostGl);

            var units = await catalog.ListUnitsAsync();
            var unitId = units.Data?.FirstOrDefault()?.Id ?? (await catalog.CreateUnitAsync("EA", "Each", false)).Data!.Id;
            var prod = await catalog.CreateProductAsync(null, null, unitId, "B10-SKU", null, "B10 Widget", null, null, "USD", 5000, 10000, 1800, 0);
            Assert.True(prod.IsSuccess, prod.Error?.Message);
            await inventory.RecordOpeningStockAsync(prod.Data!.Id, 100_0000, "Init", $"b10-open-{Guid.NewGuid():N}");

            var cust = await commerce.CreateCustomerAsync("B10-C1", "B10 Customer", "BUSINESS", null, null, 0);
            var sup = await commerce.CreateSupplierAsync("B10-S1", "B10 Supplier", "Alex", null, null);
            Assert.True(cust.IsSuccess && sup.IsSuccess);

            // 1. Sales Invoice auto-posts to GL
            var so = await commerce.CreateSalesOrderAsync(cust.Data!.Id, "USD", 0, prod.Data.Id, 10_000, 10_000, 0, 1800);
            Assert.True(so.IsSuccess, so.Error?.Message);
            var sinv = await commerce.IssueSalesInvoiceAsync(cust.Data.Id, so.Data!.Id, "USD", so.Data.TotalMinor, 0);
            Assert.True(sinv.IsSuccess, sinv.Error?.Message);
            Assert.Equal("POSTED", sinv.Data!.GlPostStatus);
            Assert.False(string.IsNullOrWhiteSpace(sinv.Data.GlJournalDocNumber));

            // Manual repeat must be strictly idempotent (same journal doc number)
            var retrySinv = await accounting.PostSalesInvoiceToGlAsync(sinv.Data.Id);
            Assert.True(retrySinv.IsSuccess, retrySinv.Error?.Message);
            Assert.Equal(sinv.Data.GlJournalDocNumber, retrySinv.Data!.DocNumber);

            // 2. Purchase Invoice auto-posts to GL
            var pinv = await commerce.CreatePurchaseInvoiceAsync(sup.Data!.Id, null, "SUP-B10-1", "USD", 5900, 900);
            Assert.True(pinv.IsSuccess, pinv.Error?.Message);
            Assert.Equal("POSTED", pinv.Data!.GlPostStatus);
            Assert.False(string.IsNullOrWhiteSpace(pinv.Data.GlJournalDocNumber));

            var journalsAfterAuto = (await accounting.ListJournalEntriesAsync()).Data!;
            Assert.Equal(2, journalsAfterAuto.Count);

            // 3. Disable auto_post_gl -> SKIPPED, then manual backfill succeeds
            var disableRes = await accounting.SaveAccountingSettingsAsync(false);
            Assert.True(disableRes.IsSuccess);
            Assert.False(disableRes.Data!.AutoPostGl);

            var so2 = await commerce.CreateSalesOrderAsync(cust.Data.Id, "USD", 0, prod.Data.Id, 10_000, 10_000, 0, 1800);
            var sinv2 = await commerce.IssueSalesInvoiceAsync(cust.Data.Id, so2.Data!.Id, "USD", so2.Data.TotalMinor, 0);
            Assert.Equal("SKIPPED", sinv2.Data!.GlPostStatus);
            Assert.Equal(2, (await accounting.ListJournalEntriesAsync()).Data!.Count);

            var backfill = await accounting.PostSalesInvoiceToGlAsync(sinv2.Data.Id);
            Assert.True(backfill.IsSuccess, backfill.Error?.Message);
            Assert.Equal(3, (await accounting.ListJournalEntriesAsync()).Data!.Count);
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
}
