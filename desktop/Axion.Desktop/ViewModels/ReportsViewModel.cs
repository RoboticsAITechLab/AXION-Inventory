using System.IO;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

public sealed partial class ReportsViewModel : ObservableObject
{
    private readonly CommerceService _commerce;
    private readonly InventoryService _inventory;
    private bool _initialized;

    [ObservableProperty] private ReportsSummaryDto? _summary;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;

    public ReportsViewModel(CommerceService commerce, InventoryService inventory)
    {
        _commerce = commerce;
        _inventory = inventory;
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

    public async Task ExportLowStockCsvAsync(string path)
    {
        ErrorMessage = null;
        var res = await _inventory.ListInventoryAsync(null, null, "low_stock", "name", "asc", 1, 200);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load low-stock items.";
            return;
        }
        var lines = new List<string> { "SKU,Product,Category,OnHand,ReorderLevel,Status" };
        foreach (var item in res.Data.Items)
        {
            lines.Add($"\"{item.Sku}\",\"{item.Name.Replace("\"", "\"\"")}\",\"{item.CategoryName ?? ""}\",\"{item.FormattedOnHand}\",\"{item.FormattedReorder}\",\"{item.StatusDisplay}\"");
        }
        await File.WriteAllLinesAsync(path, lines);
        StatusMessage = $"Exported {res.Data.Items.Count} low-stock item(s) to CSV.";
    }
}
