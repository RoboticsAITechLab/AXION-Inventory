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
    private bool _initialized;

    [ObservableProperty] private ReportsSummaryDto? _summary;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;

    public ReportsViewModel(CommerceService commerce, InventoryService inventory, OperationsService operations)
    {
        _commerce = commerce;
        _inventory = inventory;
        _operations = operations;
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

    private static string Escape(string s) => s.Replace("\"", "\"\"");
}
