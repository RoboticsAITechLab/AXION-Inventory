using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

/// <summary>
/// Real FFI-backed tests for Batch 11: automatic GL posting for customer and
/// supplier payments (`auto_post_gl`), partial payments, CASH vs BANK accounts,
/// opt-out SKIPPED, manual idempotent retry, overpayment guard, and balanced TB.
/// </summary>
public sealed class Batch11PaymentAutoGlTests
{
    [Fact]
    public async Task Customer_And_Supplier_Payments_AutoPost_Settle_Ar_Ap_And_Respect_AutoPostGl()
    {
        var tempDir = Path.Combine(Path.GetTempPath(), $"axion-b11-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        var dbPath = Path.Combine(tempDir, "axion.db");

        using var catalog = new CatalogService(dbPath);
        try
        {
            var commerce = new CommerceService(catalog);
            var inventory = new InventoryService(catalog);
            var accounting = new AccountingService(catalog);

            var units = await catalog.ListUnitsAsync();
            var unitId = units.Data?.FirstOrDefault()?.Id ?? (await catalog.CreateUnitAsync("EA", "Each", false)).Data!.Id;
            var prod = (await catalog.CreateProductAsync(null, null, unitId, "B11-SKU", null, "B11 Item", null, null, "USD", 5000, 10000, 1800, 0)).Data!;
            await inventory.RecordOpeningStockAsync(prod.Id, 100_0000, "Init", $"b11-open-{Guid.NewGuid():N}");
            var cust = (await commerce.CreateCustomerAsync("B11-C1", "B11 Customer", "BUSINESS", null, null, 0)).Data!;
            var sup = (await commerce.CreateSupplierAsync("B11-S1", "B11 Supplier", "Sam", null, null)).Data!;

            // 1. Sales Invoice ($118.00) -> JE-00001
            var so = (await commerce.CreateSalesOrderAsync(cust.Id, "USD", 0, prod.Id, 10_000, 10_000, 0, 1800)).Data!;
            var sinv = (await commerce.IssueSalesInvoiceAsync(cust.Id, so.Id, "USD", so.TotalMinor, 0)).Data!;
            Assert.Equal("POSTED", sinv.GlPostStatus);

            // Partial Customer Payment #1: $50.00 CASH -> JE-00002 (Dr 1000, Cr 1200)
            var cp1 = await commerce.RecordSalesInvoicePaymentWithGlAsync(sinv.Id, "CASH", "USD", 5000, "CASH-1", $"cp1-{Guid.NewGuid():N}");
            Assert.True(cp1.IsSuccess, cp1.Error?.Message);
            Assert.Equal("PARTIALLY_PAID", cp1.Data!.InvoiceStatus);
            Assert.Equal("POSTED", cp1.Data.GlPostStatus);
            Assert.False(string.IsNullOrWhiteSpace(cp1.Data.PaymentId));
            Assert.False(string.IsNullOrWhiteSpace(cp1.Data.GlJournalDocNumber));

            // Idempotent retry on customer payment #1
            var cp1Retry = await accounting.PostSalesPaymentToGlAsync(cp1.Data.PaymentId!);
            Assert.True(cp1Retry.IsSuccess, cp1Retry.Error?.Message);
            Assert.Equal(cp1.Data.GlJournalDocNumber, cp1Retry.Data!.DocNumber);

            // Remaining Customer Payment #2: $68.00 BANK_TRANSFER -> JE-00003 (Dr 1010, Cr 1200)
            var cp2 = await commerce.RecordSalesInvoicePaymentWithGlAsync(sinv.Id, "BANK_TRANSFER", "USD", 6800, "UTR-1", $"cp2-{Guid.NewGuid():N}");
            Assert.True(cp2.IsSuccess, cp2.Error?.Message);
            Assert.Equal("PAID", cp2.Data!.InvoiceStatus);
            Assert.Equal("POSTED", cp2.Data.GlPostStatus);

            // Overpayment must be rejected
            var overpay = await commerce.RecordSalesInvoicePaymentWithGlAsync(sinv.Id, "CASH", "USD", 100, "OVER", $"over-{Guid.NewGuid():N}");
            Assert.False(overpay.IsSuccess);

            // 2. Purchase Invoice ($100.00) -> JE-00004
            var pinv = (await commerce.CreatePurchaseInvoiceAsync(sup.Id, null, "SUP-B11-1", "USD", 10000, 0)).Data!;
            Assert.Equal("POSTED", pinv.GlPostStatus);

            // Partial Supplier Payment #1: $40.00 BANK_TRANSFER -> JE-00005 (Dr 2000, Cr 1010)
            var sp1 = await commerce.RecordSupplierPaymentAsync(
                sup.Id, null, "BANK_TRANSFER", "USD", 4000, "WIRE-1", null, $"sp1-{Guid.NewGuid():N}",
                [new SupplierAllocationInputDto(pinv.Id, 4000)]);
            Assert.True(sp1.IsSuccess, sp1.Error?.Message);
            Assert.Equal("POSTED", sp1.Data!.GlPostStatus);
            Assert.False(string.IsNullOrWhiteSpace(sp1.Data.GlJournalDocNumber));

            // Idempotent retry on supplier payment #1
            var sp1Retry = await accounting.PostSupplierPaymentToGlAsync(sp1.Data.Id);
            Assert.True(sp1Retry.IsSuccess, sp1Retry.Error?.Message);
            Assert.Equal(sp1.Data.GlJournalDocNumber, sp1Retry.Data!.DocNumber);

            // 3. Disable auto_post_gl -> SKIPPED, then manual backfill -> POSTED
            await accounting.SaveAccountingSettingsAsync(false);
            var sp2 = await commerce.RecordSupplierPaymentAsync(
                sup.Id, null, "CASH", "USD", 6000, "CASH-SUP-2", null, $"sp2-{Guid.NewGuid():N}",
                [new SupplierAllocationInputDto(pinv.Id, 6000)]);
            Assert.True(sp2.IsSuccess, sp2.Error?.Message);
            Assert.Equal("SKIPPED", sp2.Data!.GlPostStatus);

            var sp2Backfill = await accounting.PostSupplierPaymentToGlAsync(sp2.Data.Id);
            Assert.True(sp2Backfill.IsSuccess, sp2Backfill.Error?.Message);
            Assert.Equal("POSTED", sp2Backfill.Data!.Status);

            // Trial balance check: total journals = 6, debits == credits
            var journals = (await accounting.ListJournalEntriesAsync()).Data!;
            Assert.Equal(6, journals.Count);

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
