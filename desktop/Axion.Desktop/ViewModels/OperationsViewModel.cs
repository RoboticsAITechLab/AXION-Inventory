using System.Collections.ObjectModel;
using System.Globalization;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// ViewModel for Multi-Warehouse Management, Inter-Warehouse Transfers, and Physical Stock Verification.
/// </summary>
public sealed partial class OperationsViewModel : ObservableObject
{
    private readonly OperationsService _ops;
    private readonly CatalogService _catalog;

    public ObservableCollection<WarehouseDto> Warehouses { get; } = [];
    public ObservableCollection<WarehouseDto> ActiveWarehouses { get; } = [];
    public ObservableCollection<WarehouseStockDto> WarehouseStock { get; } = [];
    public ObservableCollection<WarehouseTransferDto> Transfers { get; } = [];
    public ObservableCollection<StockVerificationDto> Verifications { get; } = [];
    public ObservableCollection<StockVerificationItemDto> VerificationItems { get; } = [];
    public ObservableCollection<ProductDto> Products { get; } = [];

    [ObservableProperty] private string _statusMessage = "Ready";

    // Create Warehouse
    [ObservableProperty] private string _newWhCode = "";
    [ObservableProperty] private string _newWhName = "";
    [ObservableProperty] private string _newWhAddress = "";

    // Transfer / Allocate
    [ObservableProperty] private WarehouseDto? _fromWarehouse;
    [ObservableProperty] private WarehouseDto? _toWarehouse;
    [ObservableProperty] private ProductDto? _selectedProduct;
    [ObservableProperty] private string _transferQtyText = "";
    [ObservableProperty] private string _transferBin = "";

    // Stock Verification
    [ObservableProperty] private string _newVerificationNotes = "";
    [ObservableProperty] private StockVerificationDto? _selectedVerification;
    [ObservableProperty] private string _countedQtyText = "";

    public OperationsViewModel(OperationsService ops, CatalogService catalog)
    {
        _ops = ops;
        _catalog = catalog;
        _ = RefreshAllAsync();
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

    [RelayCommand]
    private async Task RefreshAllAsync()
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
            FromWarehouse = ActiveWarehouses.FirstOrDefault(w => w.Id == FromWarehouse?.Id) ?? ActiveWarehouses.FirstOrDefault();
            ToWarehouse = ActiveWarehouses.FirstOrDefault(w => w.Id == ToWarehouse?.Id) ?? ActiveWarehouses.Skip(1).FirstOrDefault();
        }

        var prodRes = await _catalog.ListProductsAsync(null, null, null, "active", "name", "asc", 1, 200);
        if (prodRes.IsSuccess && prodRes.Data is { } pd)
        {
            Products.Clear();
            foreach (var p in pd.Items) { Products.Add(p); }
            SelectedProduct ??= Products.FirstOrDefault();
        }

        var stockRes = await _ops.ListWarehouseStockAsync();
        if (stockRes.IsSuccess && stockRes.Data is { } st)
        {
            WarehouseStock.Clear();
            foreach (var s in st) { WarehouseStock.Add(s); }
        }

        var trfRes = await _ops.ListTransfersAsync();
        if (trfRes.IsSuccess && trfRes.Data is { } trfs)
        {
            Transfers.Clear();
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

        StatusMessage = $"Operations refreshed at {DateTime.Now:HH:mm:ss}.";
    }

    partial void OnSelectedVerificationChanged(StockVerificationDto? value)
    {
        if (value is not null)
        {
            _ = LoadVerificationItemsAsync(value.Id);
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
    }

    [RelayCommand]
    private async Task CreateWarehouseAsync()
    {
        if (string.IsNullOrWhiteSpace(NewWhCode) || string.IsNullOrWhiteSpace(NewWhName))
        {
            StatusMessage = "Warehouse code and name are required.";
            return;
        }
        var res = await _ops.CreateWarehouseAsync(NewWhCode.Trim(), NewWhName.Trim(), string.IsNullOrWhiteSpace(NewWhAddress) ? null : NewWhAddress.Trim());
        StatusMessage = res.IsSuccess ? $"Created warehouse {res.Data?.Code}." : (res.Error?.Message ?? "Failed to create warehouse.");
        if (res.IsSuccess)
        {
            NewWhCode = "";
            NewWhName = "";
            NewWhAddress = "";
            await RefreshAllAsync();
        }
    }

    [RelayCommand]
    private async Task AllocateStockAsync()
    {
        if (FromWarehouse is null || SelectedProduct is null || !TryParseScaled(TransferQtyText, out var scaled))
        {
            StatusMessage = "Select warehouse, product, and valid quantity.";
            return;
        }
        var res = await _ops.SetWarehouseStockAsync(FromWarehouse.Id, SelectedProduct.Id, scaled, string.IsNullOrWhiteSpace(TransferBin) ? null : TransferBin.Trim());
        StatusMessage = res.IsSuccess ? "Warehouse allocation updated." : (res.Error?.Message ?? "Allocation failed.");
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task TransferStockAsync()
    {
        if (FromWarehouse is null || ToWarehouse is null || SelectedProduct is null || !TryParseScaled(TransferQtyText, out var scaled) || scaled <= 0)
        {
            StatusMessage = "Select source, destination, product, and positive quantity.";
            return;
        }
        var res = await _ops.TransferStockAsync(FromWarehouse.Id, ToWarehouse.Id, SelectedProduct.Id, scaled, "UI transfer", $"ui-wh-{Guid.NewGuid():N}");
        StatusMessage = res.IsSuccess ? $"Transfer {res.Data?.DocNumber} completed." : (res.Error?.Message ?? "Transfer failed.");
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task CreateVerificationAsync()
    {
        var res = await _ops.CreateVerificationAsync(FromWarehouse?.Id, string.IsNullOrWhiteSpace(NewVerificationNotes) ? null : NewVerificationNotes.Trim());
        StatusMessage = res.IsSuccess ? $"Opened stock verification {res.Data?.DocNumber}." : (res.Error?.Message ?? "Failed to create verification.");
        if (res.IsSuccess)
        {
            NewVerificationNotes = "";
            await RefreshAllAsync();
        }
    }

    [RelayCommand]
    private async Task RecordCountAsync()
    {
        if (SelectedVerification is null || SelectedProduct is null || !TryParseScaled(CountedQtyText, out var scaled))
        {
            StatusMessage = "Select verification session, product, and counted quantity.";
            return;
        }
        var res = await _ops.RecordCountAsync(SelectedVerification.Id, SelectedProduct.Id, scaled, null);
        StatusMessage = res.IsSuccess ? $"Count recorded (variance: {res.Data?.VarianceDisplay})." : (res.Error?.Message ?? "Failed to record count.");
        if (res.IsSuccess)
        {
            CountedQtyText = "";
            await LoadVerificationItemsAsync(SelectedVerification.Id);
            await RefreshAllAsync();
        }
    }

    [RelayCommand]
    private async Task PostVerificationAsync()
    {
        if (SelectedVerification is null)
        {
            StatusMessage = "Select a verification session to post.";
            return;
        }
        var res = await _ops.PostVerificationAsync(SelectedVerification.Id);
        StatusMessage = res.IsSuccess ? $"Posted verification ({res.Data} product(s) adjusted in ledger)." : (res.Error?.Message ?? "Posting failed.");
        await RefreshAllAsync();
    }

    public async Task ToggleWarehouseActiveAsync(WarehouseDto? warehouse)
    {
        if (warehouse is null)
        {
            return;
        }
        var nextActive = !warehouse.IsActive;
        var res = await _ops.SetWarehouseActiveAsync(warehouse.Id, nextActive);
        StatusMessage = res.IsSuccess
            ? $"Warehouse '{warehouse.Code}' is now {(nextActive ? "Active" : "Inactive")}."
            : (res.Error?.Message ?? "Failed to update warehouse status.");
        await RefreshAllAsync();
    }
}
