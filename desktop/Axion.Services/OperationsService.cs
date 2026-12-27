namespace Axion.Services;

/// <summary>
/// Async application service for Multi-Warehouse Management, Inter-Warehouse Transfers,
/// and Physical Stock Verification (Cycle Counting).
/// </summary>
public sealed class OperationsService
{
    private readonly CatalogService _session;

    public OperationsService(CatalogService session)
    {
        _session = session;
    }

    public Task<CoreResult<List<WarehouseDto>>> ListWarehousesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<WarehouseDto>>(new { op = "list_warehouses" }, ct);

    public Task<CoreResult<WarehouseDto>> CreateWarehouseAsync(string code, string name, string? address, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<WarehouseDto>(new { op = "create_warehouse", code, name, address }, ct);

    public Task<CoreResult<WarehouseDto>> UpdateWarehouseAsync(string warehouseId, string code, string name, string? address, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<WarehouseDto>(new { op = "update_warehouse", warehouse_id = warehouseId, code, name, address }, ct);

    public Task<CoreResult<bool>> SetWarehouseActiveAsync(string warehouseId, bool isActive, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "set_warehouse_active", warehouse_id = warehouseId, is_active = isActive }, ct);

    public Task<CoreResult<List<WarehouseStockDto>>> ListWarehouseStockAsync(string? warehouseId = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<WarehouseStockDto>>(new { op = "list_warehouse_stock", warehouse_id = warehouseId }, ct);

    public Task<CoreResult<bool>> SetWarehouseStockAsync(string warehouseId, string productId, long quantityScaled, string? locationBin, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "set_warehouse_stock",
            warehouse_id = warehouseId,
            product_id = productId,
            quantity_scaled = quantityScaled,
            location_bin = locationBin
        }, ct);

    public Task<CoreResult<WarehouseTransferDto>> TransferStockAsync(
        string fromWarehouseId,
        string toWarehouseId,
        string productId,
        long quantityScaled,
        string? notes,
        string idempotencyKey,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<WarehouseTransferDto>(new
        {
            op = "transfer_warehouse_stock",
            from_warehouse_id = fromWarehouseId,
            to_warehouse_id = toWarehouseId,
            product_id = productId,
            quantity_scaled = quantityScaled,
            notes,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<List<WarehouseTransferDto>>> ListTransfersAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<WarehouseTransferDto>>(new { op = "list_warehouse_transfers" }, ct);

    public Task<CoreResult<StockVerificationDto>> CreateVerificationAsync(string? warehouseId, string? notes, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockVerificationDto>(new { op = "create_stock_verification", warehouse_id = warehouseId, notes }, ct);

    public Task<CoreResult<StockVerificationItemDto>> RecordCountAsync(string verificationId, string productId, long countedScaled, string? notes, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockVerificationItemDto>(new
        {
            op = "record_verification_count",
            verification_id = verificationId,
            product_id = productId,
            counted_scaled = countedScaled,
            notes
        }, ct);

    public Task<CoreResult<long>> PostVerificationAsync(string verificationId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<long>(new { op = "post_stock_verification", verification_id = verificationId }, ct);

    public Task<CoreResult<bool>> CancelVerificationAsync(string verificationId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "cancel_stock_verification", verification_id = verificationId }, ct);

    public Task<CoreResult<List<StockVerificationDto>>> ListVerificationsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<StockVerificationDto>>(new { op = "list_stock_verifications" }, ct);

    public Task<CoreResult<List<StockVerificationItemDto>>> ListVerificationItemsAsync(string verificationId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<StockVerificationItemDto>>(new { op = "list_verification_items", verification_id = verificationId }, ct);
}
