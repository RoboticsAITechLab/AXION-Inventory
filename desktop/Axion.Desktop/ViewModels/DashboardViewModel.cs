using System.Collections.ObjectModel;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Dashboard ViewModel powered by real SQLite Inventory and Sales metrics via Rust.
/// </summary>
public sealed partial class DashboardViewModel : ObservableObject
{
    private readonly InventoryService _inventory;
    private readonly CommerceService _commerce;
    private readonly BusinessConfigService? _config;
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
    [ObservableProperty] private string _todaySalesDisplay = ActiveCurrencyContext.FormatMinor(0);
    [ObservableProperty] private string _totalInvoicedDisplay = ActiveCurrencyContext.FormatMinor(0);
    [ObservableProperty] private string _totalCollectedDisplay = ActiveCurrencyContext.FormatMinor(0);
    [ObservableProperty] private string _totalOutstandingDisplay = ActiveCurrencyContext.FormatMinor(0);
    [ObservableProperty] private long _unpaidInvoicesCount;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private bool _isLoaded;

    public ObservableCollection<InventoryItemDto> LowStockItems { get; } = [];
    public ObservableCollection<StockMovementDto> RecentMovements { get; } = [];

    public bool HasLowStock => LowStockItems.Count > 0;
    public bool HasRecentMovements => RecentMovements.Count > 0;
    public string LowStockEmptyMessage => TotalActiveProducts == 0
        ? "No products added yet. Add products in the Products module to monitor stock alerts."
        : "All active products are currently above their reorder threshold.";

    public DashboardViewModel(InventoryService inventory, CommerceService commerce, BusinessConfigService? config = null)
    {
        _inventory = inventory;
        _commerce = commerce;
        _config = config;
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
        if (_config is not null)
        {
            await _config.GetRegionalSettingsAsync();
        }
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

        var todayStart = new DateTimeOffset(DateTime.Today).ToUnixTimeMilliseconds();
        var todayEnd = todayStart + 86_400_000L;
        var salesRes = await _commerce.GetSalesAnalyticsSummaryAsync(todayStart, todayEnd);
        if (salesRes.IsSuccess && salesRes.Data is { } s)
        {
            TodaySalesDisplay = s.TodaySalesDisplay;
            TotalInvoicedDisplay = s.TotalInvoicedDisplay;
            TotalCollectedDisplay = s.TotalCollectedDisplay;
            TotalOutstandingDisplay = s.TotalOutstandingDisplay;
            UnpaidInvoicesCount = s.UnpaidInvoiceCount;
        }

        IsLoaded = true;
        OnPropertyChanged(nameof(HasLowStock));
        OnPropertyChanged(nameof(HasRecentMovements));
        OnPropertyChanged(nameof(LowStockEmptyMessage));
    }
}
