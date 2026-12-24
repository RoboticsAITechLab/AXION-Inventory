using System.Collections.ObjectModel;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Dashboard ViewModel powered by real SQLite Inventory counts via Rust,
/// with honest empty states for unimplemented Sales &amp; Reports modules.
/// </summary>
public sealed partial class DashboardViewModel : ObservableObject
{
    private readonly InventoryService _inventory;
    private bool _initialized;

    [ObservableProperty] private long _totalActiveProducts;
    [ObservableProperty] private long _inStockProducts;
    [ObservableProperty] private long _lowStockProducts;
    [ObservableProperty] private long _outOfStockProducts;
    [ObservableProperty] private long _totalMovements;
    [ObservableProperty] private string _totalStockQuantityDisplay = "0";
    [ObservableProperty] private string _estimatedValuationDisplay = ActiveCurrencyContext.FormatMinor(0);
    [ObservableProperty] private long _warehouseCount;
    [ObservableProperty] private long _pendingVerifications;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private bool _isLoaded;

    public ObservableCollection<InventoryItemDto> LowStockItems { get; } = [];
    public ObservableCollection<StockMovementDto> RecentMovements { get; } = [];

    public bool HasLowStock => LowStockItems.Count > 0;
    public bool HasRecentMovements => RecentMovements.Count > 0;

    public DashboardViewModel(InventoryService inventory)
    {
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
        var ov = await _inventory.GetOverviewAsync();
        if (!ov.IsSuccess || ov.Data is null)
        {
            ErrorMessage = ov.Error?.Message ?? "Rust core engine unavailable.";
            return;
        }

        TotalActiveProducts = ov.Data.TotalActiveProducts;
        InStockProducts = ov.Data.InStockProducts;
        LowStockProducts = ov.Data.LowStockProducts;
        OutOfStockProducts = ov.Data.OutOfStockProducts;
        TotalMovements = ov.Data.TotalMovements;
        TotalStockQuantityDisplay = $"{ov.Data.TotalStockQuantityScaled / 10_000.0m:0.####}";
        EstimatedValuationDisplay = ActiveCurrencyContext.FormatMinor(ov.Data.EstimatedCostValueMinor);
        WarehouseCount = ov.Data.WarehouseCount;
        PendingVerifications = ov.Data.PendingVerifications;

        var low = await _inventory.ListInventoryAsync(null, null, "low_stock", "on_hand", "asc", 1, 5);
        LowStockItems.Clear();
        if (low.IsSuccess && low.Data is not null)
        {
            foreach (var i in low.Data.Items)
            {
                LowStockItems.Add(i);
            }
        }

        var moves = await _inventory.ListStockMovementsAsync(null, null, null, null, null, 1, 6);
        RecentMovements.Clear();
        if (moves.IsSuccess && moves.Data is not null)
        {
            foreach (var m in moves.Data.Items)
            {
                RecentMovements.Add(m);
            }
        }

        IsLoaded = true;
        OnPropertyChanged(nameof(HasLowStock));
        OnPropertyChanged(nameof(HasRecentMovements));
    }
}
