using System.Collections.ObjectModel;
using System.Globalization;
using System.Windows;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Supported manual stock operation modes in Phase 4.
/// </summary>
public enum StockMovementAction
{
    OpeningStock,
    StockIn,
    StockOut,
    Adjustment,
    Damaged,
    Expired
}

/// <summary>
/// Reusable ViewModel for Opening Stock, Stock-In, Stock-Out, Adjustment, Damaged, and Expired dialogs.
/// Generates a unique idempotency key per dialog session to prevent duplicate submissions.
/// </summary>
public sealed partial class StockMovementDialogViewModel : ObservableObject
{
    private readonly InventoryService _inventory;
    private readonly InventoryItemDto _item;
    private readonly StockMovementAction _action;
    private readonly string _idempotencyKey = Guid.NewGuid().ToString("N");
    private bool _isSubmitting;

    [ObservableProperty] private string _quantityText = string.Empty;
    [ObservableProperty] private string _reason = string.Empty;
    [ObservableProperty] private bool _isAdjustmentDecrease;
    [ObservableProperty] private string? _errorMessage;

    public StockMovementDialogViewModel(
        InventoryService inventory,
        InventoryItemDto item,
        StockMovementAction action)
    {
        _inventory = inventory;
        _item = item;
        _action = action;
    }

    public string Title => _action switch
    {
        StockMovementAction.OpeningStock => $"Opening Stock — {_item.Sku}",
        StockMovementAction.StockIn => $"Stock In — {_item.Sku}",
        StockMovementAction.StockOut => $"Stock Out — {_item.Sku}",
        StockMovementAction.Adjustment => $"Stock Adjustment — {_item.Sku}",
        StockMovementAction.Damaged => $"Record Damaged Goods — {_item.Sku}",
        StockMovementAction.Expired => $"Record Expired Goods — {_item.Sku}",
        _ => "Stock Movement"
    };

    public string ProductLabel => $"{_item.Name} ({_item.Sku})";
    public string CurrentStockText => _item.FormattedOnHand;
    public bool IsAdjustment => _action == StockMovementAction.Adjustment;
    public string ReasonLabel => _action == StockMovementAction.OpeningStock ? "Notes (optional)" : "Reason / Reference *";
    public string PolicyNote => _action == StockMovementAction.StockOut
        ? "Note: Negative-stock policy is unresolved (policy-neutral recording active)."
        : string.Empty;

    public string ResultingPreview
    {
        get
        {
            if (!TryParseScaled(QuantityText, out var qty) || qty <= 0)
            {
                return _item.FormattedOnHand;
            }
            var delta = _action switch
            {
                StockMovementAction.OpeningStock or StockMovementAction.StockIn => qty,
                StockMovementAction.StockOut or StockMovementAction.Damaged or StockMovementAction.Expired => -qty,
                StockMovementAction.Adjustment => IsAdjustmentDecrease ? -qty : qty,
                _ => 0
            };
            var next = _item.OnHandScaled + delta;
            return $"{next / 10_000.0m:0.####} {_item.UnitCode}";
        }
    }

    partial void OnQuantityTextChanged(string value) => OnPropertyChanged(nameof(ResultingPreview));
    partial void OnIsAdjustmentDecreaseChanged(bool value) => OnPropertyChanged(nameof(ResultingPreview));

    public async Task<bool> SubmitAsync()
    {
        if (_isSubmitting)
        {
            return false;
        }
        _isSubmitting = true;
        ErrorMessage = null;

        try
        {
            if (!TryParseScaled(QuantityText, out var qty) || qty <= 0)
            {
                ErrorMessage = "Enter a valid positive quantity (up to 4 decimal places).";
                return false;
            }

            if (_action != StockMovementAction.OpeningStock && string.IsNullOrWhiteSpace(Reason))
            {
                ErrorMessage = "A reason or reference is required.";
                return false;
            }

            CoreResult<StockMovementDto> res = _action switch
            {
                StockMovementAction.OpeningStock =>
                    await _inventory.RecordOpeningStockAsync(_item.ProductId, qty, string.IsNullOrWhiteSpace(Reason) ? null : Reason, _idempotencyKey),
                StockMovementAction.StockIn =>
                    await _inventory.RecordStockInAsync(_item.ProductId, qty, Reason, _idempotencyKey),
                StockMovementAction.StockOut =>
                    await _inventory.RecordStockOutAsync(_item.ProductId, qty, Reason, _idempotencyKey),
                StockMovementAction.Adjustment =>
                    await _inventory.RecordStockAdjustmentAsync(_item.ProductId, IsAdjustmentDecrease ? -qty : qty, Reason, _idempotencyKey),
                StockMovementAction.Damaged =>
                    await _inventory.RecordDamagedGoodsAsync(_item.ProductId, qty, Reason, _idempotencyKey),
                StockMovementAction.Expired =>
                    await _inventory.RecordExpiredGoodsAsync(_item.ProductId, qty, Reason, _idempotencyKey),
                _ => CoreResult.Failure<StockMovementDto>("INVALID_ACTION", "Unsupported movement action.")
            };

            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to record stock movement.";
                return false;
            }
            return true;
        }
        finally
        {
            _isSubmitting = false;
        }
    }

    private static bool TryParseScaled(string text, out long scaled)
    {
        scaled = 0;
        if (!decimal.TryParse(text.Trim(), NumberStyles.Number, CultureInfo.InvariantCulture, out var d))
        {
            return false;
        }
        scaled = (long)Math.Round(d * 10_000m, MidpointRounding.ToEven);
        return true;
    }
}

/// <summary>
/// Read-only product stock detail ViewModel.
/// </summary>
public sealed class ProductStockDetailsViewModel : ObservableObject
{
    public ProductStockDetailsViewModel(ProductStockDetailDto detail)
    {
        Item = detail.Item;
        RecentMovements = new ObservableCollection<StockMovementDto>(detail.RecentMovements);
    }

    public InventoryItemDto Item { get; }
    public ObservableCollection<StockMovementDto> RecentMovements { get; }
}

/// <summary>
/// Main Inventory Management ViewModel backed strictly by real Rust/SQLite data.
/// </summary>
public sealed partial class InventoryViewModel : ObservableObject
{
    private readonly InventoryService _inventory;
    private readonly CatalogService _catalog;
    private bool _initialized;

    [ObservableProperty] private bool _isBusy;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;

    // Overview metrics
    [ObservableProperty] private long _totalActiveProducts;
    [ObservableProperty] private long _inStockProducts;
    [ObservableProperty] private long _lowStockProducts;
    [ObservableProperty] private long _outOfStockProducts;
    [ObservableProperty] private long _totalMovements;

    // Catalogue filters
    [ObservableProperty] private string _searchText = string.Empty;
    [ObservableProperty] private string? _filterCategoryId;
    [ObservableProperty] private string _filterStatus = "all";
    [ObservableProperty] private string _sortBy = "name";
    [ObservableProperty] private uint _currentPage = 1;
    [ObservableProperty] private uint _pageSize = 25;
    [ObservableProperty] private long _totalCount;
    [ObservableProperty] private InventoryItemDto? _selectedItem;

    // History filters
    [ObservableProperty] private string _historySearchText = string.Empty;
    [ObservableProperty] private string? _historyMovementType;
    [ObservableProperty] private uint _historyPage = 1;
    [ObservableProperty] private long _historyTotalCount;

    public ObservableCollection<InventoryItemDto> Items { get; } = [];
    public ObservableCollection<StockMovementDto> Movements { get; } = [];
    public ObservableCollection<LookupOption> CategoryFilterOptions { get; } = [];

    public IReadOnlyList<LookupOption> StatusOptions { get; } =
    [
        new("all", "All Statuses"),
        new("in_stock", "In Stock"),
        new("low_stock", "Low Stock"),
        new("out_of_stock", "Out of Stock")
    ];

    public IReadOnlyList<LookupOption> SortOptions { get; } =
    [
        new("name", "Name"),
        new("sku", "SKU"),
        new("on_hand", "Current Stock"),
        new("last_movement", "Last Movement")
    ];

    public IReadOnlyList<LookupOption> MovementTypeOptions { get; } =
    [
        new(null, "All Types"),
        new("OPENING_STOCK", "Opening Stock"),
        new("STOCK_ADJUSTMENT", "Adjustment / In / Out"),
        new("DAMAGED_GOODS", "Damaged Goods"),
        new("EXPIRED_GOODS", "Expired Goods")
    ];

    public string PageSummary => TotalCount == 0
        ? "0 products"
        : $"Page {CurrentPage} of {Math.Max(1, (int)Math.Ceiling(TotalCount / (double)PageSize))} ({TotalCount} total)";

    public string HistoryPageSummary => HistoryTotalCount == 0
        ? "0 movements"
        : $"Page {HistoryPage} of {Math.Max(1, (int)Math.Ceiling(HistoryTotalCount / 25.0))} ({HistoryTotalCount} total)";

    public InventoryViewModel(InventoryService inventory, CatalogService catalog)
    {
        _inventory = inventory;
        _catalog = catalog;
    }

    public async Task EnsureLoadedAsync()
    {
        if (_initialized)
        {
            return;
        }
        _initialized = true;
        await ReloadAllAsync();
    }

    [RelayCommand]
    private async Task ReloadAllAsync()
    {
        IsBusy = true;
        ErrorMessage = null;
        try
        {
            var ov = await _inventory.GetOverviewAsync();
            if (!ov.IsSuccess || ov.Data is null)
            {
                ErrorMessage = ov.Error?.Message ?? "Failed to load inventory overview.";
                return;
            }
            TotalActiveProducts = ov.Data.TotalActiveProducts;
            InStockProducts = ov.Data.InStockProducts;
            LowStockProducts = ov.Data.LowStockProducts;
            OutOfStockProducts = ov.Data.OutOfStockProducts;
            TotalMovements = ov.Data.TotalMovements;

            var cats = await _catalog.ListCategoriesAsync(false);
            CategoryFilterOptions.Clear();
            CategoryFilterOptions.Add(new LookupOption(null, "All Categories"));
            if (cats.IsSuccess && cats.Data is not null)
            {
                foreach (var c in cats.Data)
                {
                    CategoryFilterOptions.Add(new LookupOption(c.Id, c.Name));
                }
            }

            await LoadCatalogueInternalAsync();
            await LoadHistoryInternalAsync();
        }
        finally
        {
            IsBusy = false;
        }
    }

    private async Task LoadCatalogueInternalAsync()
    {
        var res = await _inventory.ListInventoryAsync(
            string.IsNullOrWhiteSpace(SearchText) ? null : SearchText,
            FilterCategoryId,
            FilterStatus,
            SortBy,
            "asc",
            CurrentPage,
            PageSize);

        Items.Clear();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load inventory.";
            TotalCount = 0;
            return;
        }
        foreach (var item in res.Data.Items)
        {
            Items.Add(item);
        }
        TotalCount = res.Data.TotalCount;
        OnPropertyChanged(nameof(PageSummary));
    }

    private async Task LoadHistoryInternalAsync()
    {
        var res = await _inventory.ListStockMovementsAsync(
            null,
            string.IsNullOrWhiteSpace(HistoryMovementType) ? null : HistoryMovementType,
            string.IsNullOrWhiteSpace(HistorySearchText) ? null : HistorySearchText,
            null,
            null,
            HistoryPage,
            25);

        Movements.Clear();
        if (!res.IsSuccess || res.Data is null)
        {
            HistoryTotalCount = 0;
            return;
        }
        foreach (var m in res.Data.Items)
        {
            Movements.Add(m);
        }
        HistoryTotalCount = res.Data.TotalCount;
        OnPropertyChanged(nameof(HistoryPageSummary));
    }

    [RelayCommand]
    private async Task SearchCatalogueAsync()
    {
        CurrentPage = 1;
        IsBusy = true;
        ErrorMessage = null;
        try { await LoadCatalogueInternalAsync(); }
        finally { IsBusy = false; }
    }

    [RelayCommand]
    private async Task PreviousPageAsync()
    {
        if (CurrentPage <= 1)
        {
            return;
        }
        CurrentPage--;
        await LoadCatalogueInternalAsync();
    }

    [RelayCommand]
    private async Task NextPageAsync()
    {
        var max = (uint)Math.Max(1, (int)Math.Ceiling(TotalCount / (double)PageSize));
        if (CurrentPage >= max)
        {
            return;
        }
        CurrentPage++;
        await LoadCatalogueInternalAsync();
    }

    [RelayCommand]
    private async Task SearchHistoryAsync()
    {
        HistoryPage = 1;
        await LoadHistoryInternalAsync();
    }

    [RelayCommand]
    private async Task PreviousHistoryPageAsync()
    {
        if (HistoryPage <= 1)
        {
            return;
        }
        HistoryPage--;
        await LoadHistoryInternalAsync();
    }

    [RelayCommand]
    private async Task NextHistoryPageAsync()
    {
        var max = (uint)Math.Max(1, (int)Math.Ceiling(HistoryTotalCount / 25.0));
        if (HistoryPage >= max)
        {
            return;
        }
        HistoryPage++;
        await LoadHistoryInternalAsync();
    }

    [RelayCommand]
    private async Task ReconcileAsync()
    {
        ErrorMessage = null;
        var res = await _inventory.ReconcileAsync();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Reconciliation failed.";
            return;
        }
        StatusMessage = res.Data.Discrepancies.Count == 0
            ? $"Reconciliation OK: {res.Data.ProductsChecked} product(s) checked, 0 discrepancies."
            : $"Reconciliation WARNING: {res.Data.Discrepancies.Count} discrepancy(ies) detected across {res.Data.ProductsChecked} product(s).";
    }

    public StockMovementDialogViewModel CreateMovementDialogVm(InventoryItemDto item, StockMovementAction action) =>
        new(_inventory, item, action);

    public async Task<ProductStockDetailsViewModel?> LoadDetailsAsync(InventoryItemDto item)
    {
        var res = await _inventory.GetProductStockDetailAsync(item.ProductId);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load stock details.";
            return null;
        }
        return new ProductStockDetailsViewModel(res.Data);
    }

    // Batch 04 additive UX helpers: Reset Filters + UTF-8 CSV exports
    [RelayCommand]
    private async Task ResetCatalogueFiltersAsync()
    {
        SearchText = string.Empty;
        FilterCategoryId = null;
        FilterStatus = "all";
        SortBy = "name";
        CurrentPage = 1;
        await SearchCatalogueAsync();
    }

    [RelayCommand]
    private async Task ResetHistoryFiltersAsync()
    {
        HistorySearchText = string.Empty;
        HistoryMovementType = string.Empty;
        HistoryPage = 1;
        await SearchHistoryAsync();
    }

    public async Task ExportStockLevelsCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("Product,SKU,Barcode,Category,On Hand,Reorder,Status,Last Movement");
            foreach (var i in Items)
            {
                sb.AppendLine(
                    System.Globalization.CultureInfo.InvariantCulture,
                    $"{CsvEsc(i.Name)},{CsvEsc(i.Sku)},{CsvEsc(i.Barcode ?? "")},{CsvEsc(i.CategoryName ?? "")},{CsvEsc(i.FormattedOnHand)},{CsvEsc(i.FormattedReorder)},{CsvEsc(i.StatusDisplay)},{CsvEsc(i.LastMovementDisplay)}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {Items.Count} stock level row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            ErrorMessage = $"CSV export failed: {ex.Message}";
        }
    }

    public async Task ExportMovementsCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("Date/Time,Product,SKU,Type,Change,Resulting,Reason");
            foreach (var m in Movements)
            {
                sb.AppendLine(
                    System.Globalization.CultureInfo.InvariantCulture,
                    $"{CsvEsc(m.TimestampDisplay)},{CsvEsc(m.ProductName)},{CsvEsc(m.Sku)},{CsvEsc(m.MovementType)},{CsvEsc(m.FormattedDelta)},{CsvEsc(m.FormattedResulting)},{CsvEsc(m.Reason ?? "")}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {Movements.Count} stock movement row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            ErrorMessage = $"CSV export failed: {ex.Message}";
        }
    }

    private static string CsvEsc(string value)
    {
        if (value.Contains(',') || value.Contains('"') || value.Contains('\n') || value.Contains('\r'))
        {
            return $"\"{value.Replace("\"", "\"\"")}\"";
        }
        return value;
    }
}
