using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

public sealed class OperationsDtoTests
{
    [Fact]
    public void WarehouseDto_ProtectsDefaultWarehouse_AndFormatsSummary()
    {
        var main = new WarehouseDto
        {
            Id = "1",
            Code = "MAIN",
            Name = "Main Warehouse",
            Address = null,
            IsDefault = true,
            IsActive = true,
            ProductCount = 12,
            TotalQuantityScaled = 455_000
        };
        Assert.False(main.CanToggleActive);
        Assert.Equal("Protected", main.ToggleButtonLabel);
        Assert.Equal("Default", main.RoleLabel);
        Assert.Equal("Active", main.StatusLabel);
        Assert.Equal("—", main.AddressDisplay);
        Assert.Equal("45.5", main.TotalQuantityDisplay);

        var branch = new WarehouseDto
        {
            Id = "2",
            Code = "BR-1",
            Name = "Branch 1",
            IsDefault = false,
            IsActive = true
        };
        Assert.True(branch.CanToggleActive);
        Assert.Equal("Deactivate", branch.ToggleButtonLabel);
        branch.IsActive = false;
        Assert.Equal("Activate", branch.ToggleButtonLabel);
        Assert.Equal("Inactive", branch.StatusLabel);
    }

    [Fact]
    public void WarehouseStockDto_AndVerificationDto_FormatAccurately()
    {
        var stock = new WarehouseStockDto
        {
            WarehouseCode = "MAIN",
            Sku = "TEA-001",
            ProductName = "Tea",
            QuantityScaled = 80_000,
            GlobalOnHandScaled = 120_000,
            UnallocatedScaled = 20_000,
            LocationBin = "A-01"
        };
        Assert.Equal("8", stock.QuantityDisplay);
        Assert.Equal("12", stock.GlobalOnHandDisplay);
        Assert.Equal("2", stock.UnallocatedDisplay);
        Assert.Equal("A-01", stock.BinDisplay);

        var sv = new StockVerificationDto { DocNumber = "SV-00001", Status = "OPEN", WarehouseCode = "MAIN" };
        Assert.True(sv.IsOpen);
        Assert.Equal("MAIN", sv.WarehouseDisplay);
        sv.Status = "CANCELLED";
        Assert.False(sv.IsOpen);
    }
}
