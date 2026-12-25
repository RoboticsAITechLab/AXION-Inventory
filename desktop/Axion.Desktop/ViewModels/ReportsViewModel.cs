using System.Globalization;
using System.IO;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

public sealed partial class ReportsViewModel : ObservableObject
{
    private readonly CommerceService _commerce;
    private readonly InventoryService _inventory;
    private readonly OperationsService _operations;
    private readonly AccountingService _accounting;
    private bool _initialized;

    [ObservableProperty] private ReportsSummaryDto? _summary;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;

    public ReportsViewModel(CommerceService commerce, InventoryService inventory, OperationsService operations, AccountingService accounting)
    {
        _commerce = commerce;
        _inventory = inventory;
        _operations = operations;
        _accounting = accounting;
    }

    public async Task EnsureLoadedAsync()
    {
        if (_initialized)
        {
            return;
        }
        _initialized = true;
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task RefreshAsync()
    {
        ErrorMessage = null;
        var res = await _commerce.GetReportsSummaryAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load report summary.";
            return;
        }
        Summary = res.Data;
    }

    public Task ExportLowStockCsvAsync(string path) => ExportInventoryStatusCsvAsync(path, "low_stock", "Low-Stock");
    public Task ExportOutOfStockCsvAsync(string path) => ExportInventoryStatusCsvAsync(path, "out_of_stock", "Out-of-Stock");
    public Task ExportStockSummaryCsvAsync(string path) => ExportInventoryStatusCsvAsync(path, "all", "Stock Summary");

    private async Task ExportInventoryStatusCsvAsync(string path, string statusFilter, string label)
    {
        ErrorMessage = null;
        var res = await _inventory.ListInventoryAsync(null, null, statusFilter, "name", "asc", 1, 200);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? $"Failed to load {label} items.";
            return;
        }
        var lines = new List<string> { "SKU,Product,Category,OnHand,ReorderLevel,Status" };
        foreach (var item in res.Data.Items)
        {
            lines.Add($"\"{Escape(item.Sku)}\",\"{Escape(item.Name)}\",\"{Escape(item.CategoryName ?? "")}\",\"{Escape(item.FormattedOnHand)}\",\"{Escape(item.FormattedReorder)}\",\"{Escape(item.StatusDisplay)}\"");
        }
        await File.WriteAllLinesAsync(path, lines);
        StatusMessage = $"Exported {res.Data.Items.Count} {label} row(s) to CSV.";
    }

    public async Task ExportMovementsCsvAsync(string path, string? movementType, string label)
    {
        ErrorMessage = null;
        var res = await _inventory.ListStockMovementsAsync(null, movementType, null, null, null, 1, 200);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? $"Failed to load {label}.";
            return;
        }
        var lines = new List<string> { "Timestamp,SKU,Product,Type,Delta,Resulting,Source,Reason" };
        foreach (var m in res.Data.Items)
        {
            lines.Add($"\"{Escape(m.TimestampDisplay)}\",\"{Escape(m.Sku)}\",\"{Escape(m.ProductName)}\",\"{Escape(m.MovementType)}\",\"{Escape(m.FormattedDelta)}\",\"{Escape(m.FormattedResulting)}\",\"{Escape(m.SourceDocumentType)}\",\"{Escape(m.Reason ?? "")}\"");
        }
        await File.WriteAllLinesAsync(path, lines);
        StatusMessage = $"Exported {res.Data.Items.Count} {label} row(s) to CSV.";
    }

    public async Task ExportWarehouseStockCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _operations.ListWarehouseStockAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load warehouse stock.";
            return;
        }
        var lines = new List<string> { "Warehouse,SKU,Product,Quantity,Bin" };
        foreach (var row in res.Data)
        {
            lines.Add($"\"{Escape(row.WarehouseCode)}\",\"{Escape(row.Sku)}\",\"{Escape(row.ProductName)}\",\"{Escape(row.QuantityDisplay)}\",\"{Escape(row.LocationBin ?? "")}\"");
        }
        await File.WriteAllLinesAsync(path, lines);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} warehouse stock row(s) to CSV.";
    }

    public async Task ExportDiscrepancyCsvAsync(string path)
    {
        ErrorMessage = null;
        var sessionsRes = await _operations.ListVerificationsAsync();
        if (!sessionsRes.IsSuccess || sessionsRes.Data is null)
        {
            ErrorMessage = sessionsRes.Error?.Message ?? "Failed to load verification sessions.";
            return;
        }
        var lines = new List<string> { "SessionDoc,Status,SKU,Product,Expected,Counted,Variance" };
        var rowCount = 0;
        foreach (var s in sessionsRes.Data)
        {
            var itemsRes = await _operations.ListVerificationItemsAsync(s.Id);
            if (!itemsRes.IsSuccess || itemsRes.Data is null)
            {
                continue;
            }
            foreach (var i in itemsRes.Data)
            {
                lines.Add($"\"{Escape(s.DocNumber)}\",\"{Escape(s.Status)}\",\"{Escape(i.Sku)}\",\"{Escape(i.ProductName)}\",\"{Escape(i.ExpectedDisplay)}\",\"{Escape(i.CountedDisplay)}\",\"{Escape(i.VarianceDisplay)}\"");
                rowCount++;
            }
        }
        await File.WriteAllLinesAsync(path, lines);
        StatusMessage = $"Exported {rowCount.ToString(CultureInfo.InvariantCulture)} physical stock discrepancy row(s) to CSV.";
    }

    public async Task ExportValuationCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _accounting.GetInventoryValuationLayersAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load inventory valuation layers.";
            return;
        }
        var lines = new List<string>
        {
            "SKU,Product,WarehouseScope,ValuationMethod,LayerReference,ReceivedDate,ReceivedQty,RemainingQty,UnitCost,RemainingLayerValue,Currency"
        };
        foreach (var l in res.Data)
        {
            lines.Add(string.Join(",",
                $"\"{Escape(l.Sku)}\"",
                $"\"{Escape(l.Name)}\"",
                $"\"{Escape(l.WarehouseScope)}\"",
                "\"FIFO\"",
                $"\"{Escape(l.SourceRef)}\"",
                $"\"{Escape(l.ReceivedDateDisplay)}\"",
                $"\"{Escape(l.QtyReceivedDisplay)}\"",
                $"\"{Escape(l.QtyRemainingDisplay)}\"",
                $"\"{Escape(l.UnitCostDisplay)}\"",
                $"\"{Escape(l.RemainingValueDisplay)}\"",
                $"\"{Escape(l.CurrencyCode)}\""));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} FIFO cost layer(s) to CSV.";
    }

    public async Task ExportFifoTransfersCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _accounting.GetFifoLayerTransfersAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load FIFO layer transfers.";
            return;
        }
        var lines = new List<string>
        {
            "TransferRef,FromWarehouse,ToWarehouse,SKU,Product,SourceLayerId,DestLayerId,TransferredQty,UnitCost,Currency,TransferDate,SourceMovementRef"
        };
        foreach (var r in res.Data)
        {
            lines.Add(string.Join(",",
                CsvCell(r.TransferDocNo),
                CsvCell(r.FromWarehouseCode),
                CsvCell(r.ToWarehouseCode),
                CsvCell(r.Sku),
                CsvCell(r.ProductName),
                CsvCell(r.SourceLayerId),
                CsvCell(r.DestLayerId),
                CsvCell(r.QtyDisplay),
                CsvCell(r.UnitCostDisplay),
                CsvCell(r.CurrencyCode),
                CsvCell(r.DateDisplay),
                CsvCell(r.SourceMovementRef)));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} FIFO layer transfer(s) to CSV.";
    }

    public async Task ExportFifoConsumptionsCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _accounting.GetFifoLayerConsumptionsAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load FIFO layer consumptions.";
            return;
        }
        var lines = new List<string>
        {
            "ConsumptionId,FulfilmentDoc,SalesOrder,SKU,Product,Warehouse,LayerId,ConsumedQty,UnitCost,COGS,Currency,ConsumptionDate"
        };
        foreach (var r in res.Data)
        {
            lines.Add(string.Join(",",
                CsvCell(r.ConsumptionId),
                CsvCell(r.FulfilmentDocNo),
                CsvCell(r.SoDocNo),
                CsvCell(r.Sku),
                CsvCell(r.ProductName),
                CsvCell(r.WarehouseCode),
                CsvCell(r.LayerId),
                CsvCell(r.QtyDisplay),
                CsvCell(r.UnitCostDisplay),
                CsvCell(r.CogsDisplay),
                CsvCell(r.CurrencyCode),
                CsvCell(r.DateDisplay)));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} FIFO layer consumption(s) to CSV.";
    }

    public async Task ExportFifoReturnsCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _accounting.GetFifoLayerReturnsAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load FIFO layer returns.";
            return;
        }
        var lines = new List<string>
        {
            "ReturnDoc,FulfilmentDoc,Customer,SKU,Product,LayerId,Warehouse,ReturnedQty,RestockStatus,RestoredQty,RestoredCost,Currency,ReturnDate"
        };
        foreach (var r in res.Data)
        {
            lines.Add(string.Join(",",
                CsvCell(r.ReturnDocNo),
                CsvCell(r.FulfilmentDocNo),
                CsvCell(r.CustomerName),
                CsvCell(r.Sku),
                CsvCell(r.ProductName),
                CsvCell(r.LayerId),
                CsvCell(r.WarehouseCode),
                CsvCell(r.ReturnedQtyDisplay),
                CsvCell(r.RestockedDisplay),
                CsvCell(r.RestoredQtyDisplay),
                CsvCell(r.RestoredCostDisplay),
                CsvCell(r.CurrencyCode),
                CsvCell(r.DateDisplay)));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} FIFO layer return(s) to CSV.";
    }

    private static string CsvCell(string s) => $"\"{Escape(s)}\"";
    private static string Escape(string s) => s.Replace("\"", "\"\"");

    public async Task ExportSupplierDirectoryCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _commerce.GetSupplierDirectoryReportAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load supplier directory.";
            return;
        }
        var lines = new List<string> { "SupplierCode,Name,Contact,Phone,Email,Status,POCount,TotalPOValue,OutstandingPOCount" };
        foreach (var r in res.Data)
        {
            lines.Add(string.Join(",",
                CsvCell(r.SupplierCode), CsvCell(r.Name), CsvCell(r.ContactName), CsvCell(r.Phone),
                CsvCell(r.Email), CsvCell(r.StatusDisplay), CsvCell(r.PoCount.ToString(CultureInfo.InvariantCulture)),
                CsvCell(r.TotalPoDisplay), CsvCell(r.OutstandingPoCount.ToString(CultureInfo.InvariantCulture))));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} supplier directory row(s) to CSV.";
    }

    public async Task ExportPoSummaryCsvAsync(string path, bool outstandingOnly, string label)
    {
        ErrorMessage = null;
        var res = await _commerce.GetPurchaseOrderSummaryReportAsync(outstandingOnly);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? $"Failed to load {label}.";
            return;
        }
        var lines = new List<string> { "PODoc,Supplier,Status,Currency,OrderedQty,ReceivedQty,OutstandingQty,TotalValue,CreatedDate" };
        foreach (var r in res.Data)
        {
            lines.Add(string.Join(",",
                CsvCell(r.DocNumber), CsvCell(r.SupplierName), CsvCell(r.Status), CsvCell(r.CurrencyCode),
                CsvCell(r.OrderedDisplay), CsvCell(r.ReceivedDisplay), CsvCell(r.OutstandingDisplay),
                CsvCell(r.TotalDisplay), CsvCell(r.DateDisplay)));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} {label} row(s) to CSV.";
    }

    public async Task ExportGrnHistoryCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _commerce.GetGoodsReceiptHistoryReportAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load goods receipt history.";
            return;
        }
        var lines = new List<string> { "GRNDoc,PODoc,Supplier,Warehouse,SKU,Product,AcceptedQty,RejectedQty,DeliveryDate" };
        foreach (var r in res.Data)
        {
            lines.Add(string.Join(",",
                CsvCell(r.GrnDocNo), CsvCell(r.PoDocNo), CsvCell(r.SupplierName), CsvCell(r.WarehouseCode),
                CsvCell(r.Sku), CsvCell(r.ProductName), CsvCell(r.AcceptedDisplay), CsvCell(r.RejectedDisplay),
                CsvCell(r.DateDisplay)));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} goods receipt row(s) to CSV.";
    }

    public async Task ExportPurchasePriceHistoryCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _commerce.GetPurchasePriceHistoryReportAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load purchase price history.";
            return;
        }
        var lines = new List<string> { "ReceivedDate,GRNDoc,Supplier,SKU,Product,ReceivedQty,UnitCost,TotalCost,Currency" };
        foreach (var r in res.Data)
        {
            lines.Add(string.Join(",",
                CsvCell(r.DateDisplay), CsvCell(r.GrnDocNo), CsvCell(r.SupplierName), CsvCell(r.Sku),
                CsvCell(r.ProductName), CsvCell(r.QtyDisplay), CsvCell(r.UnitCostDisplay), CsvCell(r.TotalCostDisplay),
                CsvCell(r.CurrencyCode)));
        }
        await File.WriteAllLinesAsync(path, lines, System.Text.Encoding.UTF8);
        StatusMessage = $"Exported {res.Data.Count.ToString(CultureInfo.InvariantCulture)} purchase price history row(s) to CSV.";
    }
}
