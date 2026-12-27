using System.Collections.ObjectModel;
using System.Globalization;
using System.Windows;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// ViewModel for the redesigned Batch 02 Warehouse &amp; Operations module:
/// Warehouses, Stock Allocation, Guided Stock Transfers, and 3-Step Physical Stock Verification.
/// </summary>
public sealed partial class OperationsViewModel : ObservableObject
{
    private readonly OperationsService _ops;
    private readonly CatalogService _catalog;
    private readonly List<WarehouseStockDto> _allStock = [];

    public ObservableCollection<WarehouseDto> Warehouses { get; } = [];
    public ObservableCollection<WarehouseDto> ActiveWarehouses { get; } = [];
    public ObservableCollection<WarehouseStockDto> WarehouseStock { get; } = [];
    public ObservableCollection<WarehouseTransferDto> Transfers { get; } = [];
    public ObservableCollection<StockVerificationDto> Verifications { get; } = [];
    public ObservableCollection<StockVerificationItemDto> VerificationItems { get; } = [];
    public ObservableCollection<ProductDto> Products { get; } = [];

    [ObservableProperty] private bool _isBusy;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string _statusMessage = "Ready";

    // Top KPI Strip
    [ObservableProperty] private int _activeWarehouseCount;
    [ObservableProperty] private int _totalWarehouseCount;
    [ObservableProperty] private string _totalAllocatedDisplay = "0";
    [ObservableProperty] private string _totalUnallocatedDisplay = "0";
    [ObservableProperty] private int _openVerificationCount;

    // Tab 1: Add / Edit Warehouse
    [ObservableProperty] private string? _editingWarehouseId;
    [ObservableProperty] private bool _isEditingWarehouse;
    [ObservableProperty] private bool _editingWarehouseIsDefault;
    [ObservableProperty] private string _warehouseFormTitle = "Add New Warehouse";
    [ObservableProperty] private string _newWhCode = "";
    [ObservableProperty] private string _newWhName = "";
    [ObservableProperty] private string _newWhAddress = "";

    // Tab 2: Stock Allocation
    [ObservableProperty] private WarehouseDto? _allocWarehouse;
    [ObservableProperty] private ProductDto? _allocProduct;
    [ObservableProperty] private string _allocQtyText = "";
    [ObservableProperty] private string _allocBin = "";
    [ObservableProperty] private string _allocationSearch = "";

    // Tab 3: Stock Transfers
    [ObservableProperty] private WarehouseDto? _fromWarehouse;
    [ObservableProperty] private WarehouseDto? _toWarehouse;
    [ObservableProperty] private ProductDto? _transferProduct;
    [ObservableProperty] private string _transferQtyText = "";
    [ObservableProperty] private string _transferNotes = "";

    // Tab 4: Stock Verification
    [ObservableProperty] private WarehouseDto? _verificationWarehouse;
    [ObservableProperty] private string _newVerificationNotes = "";
    [ObservableProperty] private StockVerificationDto? _selectedVerification;
    [ObservableProperty] private ProductDto? _countProduct;
    [ObservableProperty] private string _countedQtyText = "";

    public bool HasNoWarehouses => Warehouses.Count == 0;
    public bool HasNoAllocations => WarehouseStock.Count == 0;
    public bool HasNoTransfers => Transfers.Count == 0;
    public bool HasNoVerifications => Verifications.Count == 0;
    public bool HasNoVerificationItems => VerificationItems.Count == 0;
    public bool IsCodeEditable => !EditingWarehouseIsDefault;

    public bool CanPostOrCancelVerification => SelectedVerification?.IsOpen == true && !IsBusy;

    public string SelectedVerificationSummary => SelectedVerification is null
        ? "No session selected. Start or select an OPEN session."
        : $"{SelectedVerification.DocNumber} ({SelectedVerification.WarehouseDisplay} · {SelectedVerification.Status}) — {SelectedVerification.ItemCount} item(s)";

    public string SelectedVerificationDiscrepancyText
    {
        get
        {
            if (SelectedVerification is null || VerificationItems.Count == 0)
            {
                return "No counted products recorded yet.";
            }
            var diffs = VerificationItems.Count(i => i.VarianceScaled != 0);
            return diffs == 0
                ? "All counted quantities match expected system stock."
                : $"{diffs} item(s) have stock variance ready for review.";
        }
    }

    public string TransferPreviewText
    {
        get
        {
            if (FromWarehouse is null || ToWarehouse is null || TransferProduct is null)
            {
                return "Select source warehouse, destination warehouse, product, and quantity to preview the transfer.";
            }
            if (FromWarehouse.Id == ToWarehouse.Id)
            {
                return "Source and destination warehouses must be different.";
            }
            if (!TryParseScaled(TransferQtyText, out var scaled) || scaled <= 0)
            {
                return $"Enter a positive quantity of {TransferProduct.Name} to move from {FromWarehouse.Code} to {ToWarehouse.Code}.";
            }
            var qtyText = (scaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
            var srcCurrent = _allStock.FirstOrDefault(s => s.WarehouseId == FromWarehouse.Id && s.ProductId == TransferProduct.Id)?.QuantityScaled ?? 0;
            var dstCurrent = _allStock.FirstOrDefault(s => s.WarehouseId == ToWarehouse.Id && s.ProductId == TransferProduct.Id)?.QuantityScaled ?? 0;
            var srcNext = (srcCurrent - scaled) / 10_000m;
            var dstNext = (dstCurrent + scaled) / 10_000m;
            return $"Preview: Move {qtyText} of {TransferProduct.Sku} from {FromWarehouse.Code} ({srcCurrent / 10_000m:0.####} -> {srcNext:0.####}) to {ToWarehouse.Code} ({dstCurrent / 10_000m:0.####} -> {dstNext:0.####}).";
        }
    }

    public OperationsViewModel(OperationsService ops, CatalogService catalog)
    {
        _ops = ops;
        _catalog = catalog;
        _ = RefreshAllAsync();
    }

    partial void OnAllocationSearchChanged(string value) => ApplyAllocationFilter();
    partial void OnFromWarehouseChanged(WarehouseDto? value) => OnPropertyChanged(nameof(TransferPreviewText));
    partial void OnToWarehouseChanged(WarehouseDto? value) => OnPropertyChanged(nameof(TransferPreviewText));
    partial void OnTransferProductChanged(ProductDto? value) => OnPropertyChanged(nameof(TransferPreviewText));
    partial void OnTransferQtyTextChanged(string value) => OnPropertyChanged(nameof(TransferPreviewText));
    partial void OnEditingWarehouseIsDefaultChanged(bool value) => OnPropertyChanged(nameof(IsCodeEditable));

    partial void OnSelectedVerificationChanged(StockVerificationDto? value)
    {
        OnPropertyChanged(nameof(CanPostOrCancelVerification));
        OnPropertyChanged(nameof(SelectedVerificationSummary));
        if (value is not null)
        {
            _ = LoadVerificationItemsAsync(value.Id);
        }
        else
        {
            VerificationItems.Clear();
            OnPropertyChanged(nameof(HasNoVerificationItems));
            OnPropertyChanged(nameof(SelectedVerificationDiscrepancyText));
        }
    }

    private static bool TryParseScaled(string text, out long scaled)
    {
        scaled = 0;
        if (decimal.TryParse(text.Trim(), NumberStyles.Number, CultureInfo.InvariantCulture, out var val) && val >= 0)
        {
            scaled = (long)Math.Round(val * 10_000m, MidpointRounding.AwayFromZero);
            return true;
        }
        return false;
    }

    private void ApplyAllocationFilter()
    {
        var q = AllocationSearch.Trim();
        WarehouseStock.Clear();
        IEnumerable<WarehouseStockDto> rows = _allStock;
        if (!string.IsNullOrEmpty(q))
        {
            rows = rows.Where(s =>
                s.WarehouseCode.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                s.Sku.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                s.ProductName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                (s.LocationBin?.Contains(q, StringComparison.OrdinalIgnoreCase) ?? false));
        }
        foreach (var s in rows)
        {
            WarehouseStock.Add(s);
        }
        OnPropertyChanged(nameof(HasNoAllocations));
    }

    private void UpdateKpis()
    {
        TotalWarehouseCount = Warehouses.Count;
        ActiveWarehouseCount = Warehouses.Count(w => w.IsActive);
        var allocatedTotal = _allStock.Sum(s => s.QuantityScaled);
        // Unallocated summed once per distinct product
        var unallocatedTotal = _allStock
            .GroupBy(s => s.ProductId)
            .Sum(g => Math.Max(0, g.First().UnallocatedScaled));
        TotalAllocatedDisplay = (allocatedTotal / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
        TotalUnallocatedDisplay = (unallocatedTotal / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
        OpenVerificationCount = Verifications.Count(v => v.IsOpen);
    }

    [RelayCommand]
    private async Task RefreshAllAsync()
    {
        if (IsBusy)
        {
            return;
        }
        IsBusy = true;
        try
        {
            var whRes = await _ops.ListWarehousesAsync();
            if (whRes.IsSuccess && whRes.Data is { } whs)
            {
                Warehouses.Clear();
                ActiveWarehouses.Clear();
                foreach (var w in whs)
                {
                    Warehouses.Add(w);
                    if (w.IsActive)
                    {
                        ActiveWarehouses.Add(w);
                    }
                }
                AllocWarehouse = ActiveWarehouses.FirstOrDefault(w => w.Id == AllocWarehouse?.Id) ?? ActiveWarehouses.FirstOrDefault();
                FromWarehouse = ActiveWarehouses.FirstOrDefault(w => w.Id == FromWarehouse?.Id) ?? ActiveWarehouses.FirstOrDefault();
                ToWarehouse = ActiveWarehouses.FirstOrDefault(w => w.Id == ToWarehouse?.Id) ?? ActiveWarehouses.Skip(1).FirstOrDefault();
                VerificationWarehouse = ActiveWarehouses.FirstOrDefault(w => w.Id == VerificationWarehouse?.Id) ?? ActiveWarehouses.FirstOrDefault();
            }

            var prodRes = await _catalog.ListProductsAsync(null, null, null, "active", "name", "asc", 1, 200);
            if (prodRes.IsSuccess && prodRes.Data is { } pd)
            {
                Products.Clear();
                foreach (var p in pd.Items) { Products.Add(p); }
                AllocProduct ??= Products.FirstOrDefault();
                TransferProduct ??= Products.FirstOrDefault();
                CountProduct ??= Products.FirstOrDefault();
            }

            var stockRes = await _ops.ListWarehouseStockAsync();
            _allStock.Clear();
            if (stockRes.IsSuccess && stockRes.Data is { } st)
            {
                _allStock.AddRange(st);
            }
            ApplyAllocationFilter();

            var trfRes = await _ops.ListTransfersAsync();
            Transfers.Clear();
            if (trfRes.IsSuccess && trfRes.Data is { } trfs)
            {
                foreach (var t in trfs) { Transfers.Add(t); }
            }

            var svRes = await _ops.ListVerificationsAsync();
            if (svRes.IsSuccess && svRes.Data is { } svs)
            {
                var prev = SelectedVerification?.Id;
                Verifications.Clear();
                foreach (var v in svs) { Verifications.Add(v); }
                SelectedVerification = Verifications.FirstOrDefault(v => v.Id == prev) ?? Verifications.FirstOrDefault();
            }

            UpdateKpis();
            OnPropertyChanged(nameof(HasNoWarehouses));
            OnPropertyChanged(nameof(HasNoTransfers));
            OnPropertyChanged(nameof(HasNoVerifications));
            OnPropertyChanged(nameof(TransferPreviewText));
            OnPropertyChanged(nameof(SelectedVerificationSummary));
            OnPropertyChanged(nameof(CanPostOrCancelVerification));
            StatusMessage = $"Operations refreshed at {DateTime.Now:HH:mm:ss}.";
        }
        finally
        {
            IsBusy = false;
            OnPropertyChanged(nameof(CanPostOrCancelVerification));
        }
    }

    private async Task LoadVerificationItemsAsync(string verificationId)
    {
        var res = await _ops.ListVerificationItemsAsync(verificationId);
        VerificationItems.Clear();
        if (res.IsSuccess && res.Data is { } items)
        {
            foreach (var i in items) { VerificationItems.Add(i); }
        }
        OnPropertyChanged(nameof(HasNoVerificationItems));
        OnPropertyChanged(nameof(SelectedVerificationDiscrepancyText));
    }

    // --- Tab 1: Warehouse Add / Edit / Toggle ---
    public void LoadWarehouseForEdit(WarehouseDto? warehouse)
    {
        if (warehouse is null)
        {
            return;
        }
        ErrorMessage = null;
        EditingWarehouseId = warehouse.Id;
        IsEditingWarehouse = true;
        EditingWarehouseIsDefault = warehouse.IsDefault;
        WarehouseFormTitle = $"Edit Warehouse — {warehouse.Code}";
        NewWhCode = warehouse.Code;
        NewWhName = warehouse.Name;
        NewWhAddress = warehouse.Address ?? "";
        StatusMessage = $"Editing warehouse {warehouse.Code}.";
    }

    [RelayCommand]
    private void ClearWarehouseForm()
    {
        EditingWarehouseId = null;
        IsEditingWarehouse = false;
        EditingWarehouseIsDefault = false;
        WarehouseFormTitle = "Add New Warehouse";
        NewWhCode = "";
        NewWhName = "";
        NewWhAddress = "";
        ErrorMessage = null;
    }

    [RelayCommand]
    private async Task SaveWarehouseAsync()
    {
        if (IsBusy)
        {
            return;
        }
        ErrorMessage = null;
        if (string.IsNullOrWhiteSpace(NewWhCode) || string.IsNullOrWhiteSpace(NewWhName))
        {
            ErrorMessage = "Warehouse code and warehouse name are required.";
            return;
        }

        IsBusy = true;
        try
        {
            var addr = string.IsNullOrWhiteSpace(NewWhAddress) ? null : NewWhAddress.Trim();
            var res = IsEditingWarehouse && !string.IsNullOrEmpty(EditingWarehouseId)
                ? await _ops.UpdateWarehouseAsync(EditingWarehouseId, NewWhCode.Trim(), NewWhName.Trim(), addr)
                : await _ops.CreateWarehouseAsync(NewWhCode.Trim(), NewWhName.Trim(), addr);

            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to save warehouse.";
                return;
            }
            var savedCode = res.Data?.Code ?? NewWhCode.Trim().ToUpperInvariant();
            StatusMessage = IsEditingWarehouse
                ? $"Updated warehouse '{savedCode}'."
                : $"Created warehouse '{savedCode}'.";
            ClearWarehouseForm();
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }

    public async Task ToggleWarehouseActiveAsync(WarehouseDto? warehouse)
    {
        if (warehouse is null || warehouse.IsDefault || IsBusy)
        {
            return;
        }
        ErrorMessage = null;
        var nextActive = !warehouse.IsActive;
        IsBusy = true;
        try
        {
            var res = await _ops.SetWarehouseActiveAsync(warehouse.Id, nextActive);
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to update warehouse status.";
                return;
            }
            StatusMessage = $"Warehouse '{warehouse.Code}' is now {(nextActive ? "Active" : "Inactive")}.";
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }

    // --- Tab 2: Stock Allocation ---
    [RelayCommand]
    private async Task AllocateStockAsync()
    {
        if (IsBusy)
        {
            return;
        }
        ErrorMessage = null;
        if (AllocWarehouse is null || AllocProduct is null || !TryParseScaled(AllocQtyText, out var scaled))
        {
            ErrorMessage = "Select an active warehouse, a product, and enter a valid non-negative quantity.";
            return;
        }
        IsBusy = true;
        try
        {
            var bin = string.IsNullOrWhiteSpace(AllocBin) ? null : AllocBin.Trim();
            var res = await _ops.SetWarehouseStockAsync(AllocWarehouse.Id, AllocProduct.Id, scaled, bin);
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Allocation failed.";
                return;
            }
            StatusMessage = $"Saved allocation for {AllocProduct.Sku} in {AllocWarehouse.Code}.";
            AllocQtyText = "";
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }

    // --- Tab 3: Stock Transfers ---
    [RelayCommand]
    private async Task TransferStockAsync()
    {
        if (IsBusy)
        {
            return;
        }
        ErrorMessage = null;
        if (FromWarehouse is null || ToWarehouse is null || TransferProduct is null)
        {
            ErrorMessage = "Select source warehouse, destination warehouse, and product.";
            return;
        }
        if (FromWarehouse.Id == ToWarehouse.Id)
        {
            ErrorMessage = "Source and destination warehouses must be different.";
            return;
        }
        if (!TryParseScaled(TransferQtyText, out var scaled) || scaled <= 0)
        {
            ErrorMessage = "Transfer quantity must be a positive number.";
            return;
        }

        var qtyLabel = (scaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
        var confirm = MessageBox.Show(
            $"Transfer {qtyLabel} unit(s) of '{TransferProduct.Name}' ({TransferProduct.Sku})\n\n" +
            $"From: {FromWarehouse.Code} ({FromWarehouse.Name})\n" +
            $"To: {ToWarehouse.Code} ({ToWarehouse.Name})\n\n" +
            "Both warehouse balances and FIFO cost layers will be updated atomically.",
            "Confirm Stock Transfer",
            MessageBoxButton.YesNo,
            MessageBoxImage.Question);
        if (confirm != MessageBoxResult.Yes)
        {
            return;
        }

        IsBusy = true;
        try
        {
            var notes = string.IsNullOrWhiteSpace(TransferNotes) ? "Warehouse transfer" : TransferNotes.Trim();
            var res = await _ops.TransferStockAsync(
                FromWarehouse.Id,
                ToWarehouse.Id,
                TransferProduct.Id,
                scaled,
                notes,
                $"ui-wh-{Guid.NewGuid():N}");
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Transfer failed.";
                return;
            }
            StatusMessage = $"Transfer {res.Data?.DocNumber} completed ({FromWarehouse.Code} -> {ToWarehouse.Code}).";
            TransferQtyText = "";
            TransferNotes = "";
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }

    // --- Tab 4: Stock Verification ---
    [RelayCommand]
    private async Task CreateVerificationAsync()
    {
        if (IsBusy)
        {
            return;
        }
        ErrorMessage = null;
        IsBusy = true;
        try
        {
            var notes = string.IsNullOrWhiteSpace(NewVerificationNotes) ? null : NewVerificationNotes.Trim();
            var res = await _ops.CreateVerificationAsync(VerificationWarehouse?.Id, notes);
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to create count session.";
                return;
            }
            StatusMessage = $"Opened stock count session {res.Data?.DocNumber}.";
            NewVerificationNotes = "";
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task RecordCountAsync()
    {
        if (IsBusy)
        {
            return;
        }
        ErrorMessage = null;
        if (SelectedVerification is null || !SelectedVerification.IsOpen)
        {
            ErrorMessage = "Select an OPEN stock count session first.";
            return;
        }
        if (CountProduct is null || !TryParseScaled(CountedQtyText, out var scaled))
        {
            ErrorMessage = "Select a product and enter a valid non-negative physical count.";
            return;
        }
        IsBusy = true;
        try
        {
            var res = await _ops.RecordCountAsync(SelectedVerification.Id, CountProduct.Id, scaled, null);
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to record count.";
                return;
            }
            StatusMessage = $"Count saved for {CountProduct.Sku} (variance: {res.Data?.VarianceDisplay}).";
            CountedQtyText = "";
            await LoadVerificationItemsAsync(SelectedVerification.Id);
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task PostVerificationAsync()
    {
        if (IsBusy || SelectedVerification is null || !SelectedVerification.IsOpen)
        {
            return;
        }
        ErrorMessage = null;
        var confirm = MessageBox.Show(
            $"Post stock adjustments for session '{SelectedVerification.DocNumber}'?\n\n" +
            $"{SelectedVerificationDiscrepancyText}\n" +
            "Approved variances will be written permanently to the stock ledger. This cannot be undone.",
            "Confirm Stock Adjustment Posting",
            MessageBoxButton.YesNo,
            MessageBoxImage.Warning);
        if (confirm != MessageBoxResult.Yes)
        {
            return;
        }

        IsBusy = true;
        try
        {
            var res = await _ops.PostVerificationAsync(SelectedVerification.Id);
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Posting failed.";
                return;
            }
            StatusMessage = $"Posted {SelectedVerification.DocNumber} ({res.Data} product(s) adjusted in ledger).";
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task CancelVerificationAsync()
    {
        if (IsBusy || SelectedVerification is null || !SelectedVerification.IsOpen)
        {
            return;
        }
        ErrorMessage = null;
        var confirm = MessageBox.Show(
            $"Cancel count session '{SelectedVerification.DocNumber}'?\n\nNo inventory quantities will be changed.",
            "Cancel Count Session",
            MessageBoxButton.YesNo,
            MessageBoxImage.Question);
        if (confirm != MessageBoxResult.Yes)
        {
            return;
        }

        IsBusy = true;
        try
        {
            var res = await _ops.CancelVerificationAsync(SelectedVerification.Id);
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to cancel session.";
                return;
            }
            StatusMessage = $"Cancelled count session {SelectedVerification.DocNumber}.";
        }
        finally
        {
            IsBusy = false;
        }
        await RefreshAllAsync();
    }
}
