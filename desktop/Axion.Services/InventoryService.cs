namespace Axion.Services;

/// <summary>
/// Async application service for Inventory Management sharing the single native engine session.
/// Never accesses SQLite directly.
/// </summary>
public sealed class InventoryService
{
    private readonly CatalogService _session;

    public InventoryService(CatalogService session)
    {
        _session = session;
    }

    public Task<CoreResult<InventoryOverviewDto>> GetOverviewAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<InventoryOverviewDto>(new { op = "get_inventory_overview" }, ct);

    public Task<CoreResult<InventoryPageDto>> ListInventoryAsync(
        string? search,
        string? categoryId,
        string status,
        string sortBy,
        string sortDir,
        uint page,
        uint pageSize,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<InventoryPageDto>(new
        {
            op = "list_inventory",
            search,
            category_id = categoryId,
            status,
            sort_by = sortBy,
            sort_dir = sortDir,
            page,
            page_size = pageSize
        }, ct);

    public Task<CoreResult<ProductStockDetailDto>> GetProductStockDetailAsync(string productId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ProductStockDetailDto>(new { op = "get_product_stock_detail", product_id = productId }, ct);

    public Task<CoreResult<StockMovementDto>> RecordOpeningStockAsync(
        string productId, long quantityScaled, string? reason, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockMovementDto>(new
        {
            op = "record_opening_stock",
            product_id = productId,
            quantity_scaled = quantityScaled,
            reason,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<StockMovementDto>> RecordStockInAsync(
        string productId, long quantityScaled, string reason, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockMovementDto>(new
        {
            op = "record_stock_in",
            product_id = productId,
            quantity_scaled = quantityScaled,
            reason,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<StockMovementDto>> RecordStockOutAsync(
        string productId, long quantityScaled, string reason, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockMovementDto>(new
        {
            op = "record_stock_out",
            product_id = productId,
            quantity_scaled = quantityScaled,
            reason,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<StockMovementDto>> RecordStockAdjustmentAsync(
        string productId, long signedDeltaScaled, string reason, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockMovementDto>(new
        {
            op = "record_stock_adjustment",
            product_id = productId,
            quantity_scaled = signedDeltaScaled,
            reason,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<StockMovementDto>> RecordDamagedGoodsAsync(
        string productId, long quantityScaled, string reason, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockMovementDto>(new
        {
            op = "record_damaged_goods",
            product_id = productId,
            quantity_scaled = quantityScaled,
            reason,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<StockMovementDto>> RecordExpiredGoodsAsync(
        string productId, long quantityScaled, string reason, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StockMovementDto>(new
        {
            op = "record_expired_goods",
            product_id = productId,
            quantity_scaled = quantityScaled,
            reason,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<MovementPageDto>> ListStockMovementsAsync(
        string? productId,
        string? movementType,
        string? search,
        long? fromTimestampMs,
        long? toTimestampMs,
        uint page,
        uint pageSize,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<MovementPageDto>(new
        {
            op = "list_stock_movements",
            product_id = productId,
            movement_type = movementType,
            search,
            from_timestamp_ms = fromTimestampMs,
            to_timestamp_ms = toTimestampMs,
            page,
            page_size = pageSize
        }, ct);

    public Task<CoreResult<ReconciliationReportDto>> ReconcileAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ReconciliationReportDto>(new { op = "reconcile_inventory" }, ct);
}
