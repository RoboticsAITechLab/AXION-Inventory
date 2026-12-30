using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

/// <summary>
/// Real FFI-backed tests for Batch 12: automatic FIFO COGS GL posting on
/// Sales Fulfilment, Sales Returns GL posting, Purchase Returns GL posting,
/// idempotent manual retry, and balanced Trial Balance.
/// </summary>
public sealed class Batch12ReturnsCogsAutoGlTests
{
    [Fact]
    public async Task Fulfilment_Cogs_SalesReturn_And_PurchaseReturn_AutoPost_And_Reconcile_TrialBalance()
    {
        var tempDir = Path.Combine(Path.GetTempPath(), $"axion-b12-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        var dbPath = Path.Combine(tempDir, "axion.db");

        using var catalog = new CatalogService(dbPath);
        try
        {
            var commerce = new CommerceService(catalog);
            var accounting = new AccountingService(catalog);

            var units = await catalog.ListUnitsAsync();
            var unitId = units.Data?.FirstOrDefault()?.Id ?? (await catalog.CreateUnitAsync("EA", "Each", false)).Data!.Id;
            var prod = (await catalog.CreateProductAsync(null, null, unitId, "B12-SKU", null, "B12 Widget", null, null, "USD", 1000, 3000, 0, 0)).Data!;
            var sup = (await commerce.CreateSupplierAsync("B12-S1", "B12 Supplier", "Sam", null, null)).Data!;
            var cust = (await commerce.CreateCustomerAsync("B12-C1", "B12 Customer", "BUSINESS", null, null, 0)).Data!;

            // 1. Purchase Layer 1: 5 @ $10.00 ($50.00)
            var po1 = (await commerce.CreatePurchaseOrderAsync(sup.Id, "USD", 0, null, prod.Id, 50_000, 1000, 0, 0)).Data!;
            var po1Items = (await commerce.ListPoItemsAsync(po1.Id)).Data!;
            var grn1 = await commerce.ReceivePoGoodsAsync(po1.Id, po1Items[0].Id, prod.Id, 50_000, 0, 1000, null, $"b12-grn1-{Guid.NewGuid():N}");
            Assert.True(grn1.IsSuccess, grn1.Error?.Message);
            var pinv1 = (await commerce.CreatePurchaseInvoiceAsync(sup.Id, po1.Id, "B12-PINV-1", "USD", 5000, 0)).Data!;
            Assert.Equal("POSTED", pinv1.GlPostStatus);

            // 2. Purchase Layer 2: 5 @ $20.00 ($100.00)
            var po2 = (await commerce.CreatePurchaseOrderAsync(sup.Id, "USD", 0, null, prod.Id, 50_000, 2000, 0, 0)).Data!;
            var po2Items = (await commerce.ListPoItemsAsync(po2.Id)).Data!;
            var grn2 = await commerce.ReceivePoGoodsAsync(po2.Id, po2Items[0].Id, prod.Id, 50_000, 0, 2000, null, $"b12-grn2-{Guid.NewGuid():N}");
            Assert.True(grn2.IsSuccess, grn2.Error?.Message);
            var pinv2 = (await commerce.CreatePurchaseInvoiceAsync(sup.Id, po2.Id, "B12-PINV-2", "USD", 10000, 0)).Data!;
            Assert.Equal("POSTED", pinv2.GlPostStatus);

            // 3. Sell & Fulfil 7 @ $30.00 -> FIFO COGS auto-posts Dr 5000 / Cr 1300 = $90.00 (5*$10 + 2*$20)
            var so = (await commerce.CreateSalesOrderAsync(cust.Id, "USD", 0, prod.Id, 70_000, 3000, 0, 0)).Data!;
            var soItems = (await commerce.ListSoItemsAsync(so.Id)).Data!;
            var ful = await commerce.FulfilSalesOrderLineAsync(so.Id, soItems[0].Id, prod.Id, 70_000, $"b12-ful-{Guid.NewGuid():N}");
            Assert.True(ful.IsSuccess, ful.Error?.Message);
            var sinv = (await commerce.IssueSalesInvoiceAsync(cust.Id, so.Id, "USD", 21000, 0)).Data!;
            Assert.Equal("POSTED", sinv.GlPostStatus);

            var journalsAfterFul = (await accounting.ListJournalEntriesAsync()).Data!;
            var cogsJe = journalsAfterFul.FirstOrDefault(j => j.SourceType == "SALES_FULFILMENT_COGS");
            Assert.NotNull(cogsJe);
            Assert.Equal(9000, cogsJe!.TotalMinor);
            Assert.False(string.IsNullOrWhiteSpace(cogsJe.SourceId));

            // Idempotent manual retry on COGS journal
            var cogsRetry = await accounting.PostCogsForFulfilmentToGlAsync(cogsJe.SourceId!);
            Assert.True(cogsRetry.IsSuccess, cogsRetry.Error?.Message);
            Assert.Equal(cogsJe.DocNumber, cogsRetry.Data!.DocNumber);

            // 4. Sales Return (1 unit, restocked, CASH refund $30.00) -> auto-posts SRET journal
            var sret = await commerce.CreateMultilineSalesReturnAsync(
                cogsJe.SourceId!,
                [new ReturnLineRequestDto(prod.Id, 10_000, 3000, true)],
                "CASH",
                "Defective",
                $"b12-sret-{Guid.NewGuid():N}");
            Assert.True(sret.IsSuccess, sret.Error?.Message);

            var journalsAfterSret = (await accounting.ListJournalEntriesAsync()).Data!;
            var sretJe = journalsAfterSret.FirstOrDefault(j => j.SourceType == "SALES_RETURN");
            Assert.NotNull(sretJe);
            Assert.Equal(5000, sretJe!.TotalMinor); // $30 refund + $20 restored FIFO cost

            // 5. Purchase Return (1 unit @ $20.00) -> auto-posts PRET journal
            var grnItems = (await commerce.ListGrnItemsAsync()).Data!;
            var grnItem2 = grnItems.First(g => g.ProductId == prod.Id && g.AcceptedScaled == 50_000);
            var pret = await commerce.CreatePurchaseReturnAsync(
                grnItem2.GrnItemId, 10_000, 2000, "Damaged", $"b12-pret-{Guid.NewGuid():N}");
            Assert.True(pret.IsSuccess, pret.Error?.Message);

            var journalsAfterPret = (await accounting.ListJournalEntriesAsync()).Data!;
            var pretJe = journalsAfterPret.FirstOrDefault(j => j.SourceType == "PURCHASE_RETURN");
            Assert.NotNull(pretJe);
            Assert.Equal(2000, pretJe!.TotalMinor);

            // 6. Trial Balance must be perfectly balanced
            var tb = (await accounting.GetTrialBalanceAsync()).Data!;
            Assert.True(tb.IsBalanced);
            Assert.Equal(tb.TotalDebitMinor, tb.TotalCreditMinor);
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
