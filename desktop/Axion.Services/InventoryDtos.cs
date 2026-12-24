using System.Text.Json.Serialization;

namespace Axion.Services;

/// <summary>
/// Real database-backed inventory overview metrics including cost-basis valuation.
/// </summary>
public sealed record InventoryOverviewDto(
    [property: JsonPropertyName("total_active_products")] long TotalActiveProducts,
    [property: JsonPropertyName("in_stock_products")] long InStockProducts,
    [property: JsonPropertyName("low_stock_products")] long LowStockProducts,
    [property: JsonPropertyName("out_of_stock_products")] long OutOfStockProducts,
    [property: JsonPropertyName("total_movements")] long TotalMovements,
    [property: JsonPropertyName("total_stock_quantity_scaled")] long TotalStockQuantityScaled = 0,
    [property: JsonPropertyName("estimated_cost_value_minor")] long EstimatedCostValueMinor = 0,
    [property: JsonPropertyName("warehouse_count")] long WarehouseCount = 0,
    [property: JsonPropertyName("pending_verifications")] long PendingVerifications = 0);

/// <summary>
/// Inventory catalogue row DTO.
/// </summary>
public sealed record InventoryItemDto(
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("barcode")] string? Barcode,
    [property: JsonPropertyName("category_name")] string? CategoryName,
    [property: JsonPropertyName("unit_code")] string UnitCode,
    [property: JsonPropertyName("on_hand_scaled")] long OnHandScaled,
    [property: JsonPropertyName("reorder_level_scaled")] long ReorderLevelScaled,
    [property: JsonPropertyName("stock_status")] string StockStatus,
    [property: JsonPropertyName("last_movement_at")] long? LastMovementAt)
{
    public string FormattedOnHand => $"{OnHandScaled / 10_000.0m:0.####} {UnitCode}";
    public string FormattedReorder => $"{ReorderLevelScaled / 10_000.0m:0.####} {UnitCode}";
    public string StatusDisplay => StockStatus switch
    {
        "IN_STOCK" => "In Stock",
        "LOW_STOCK" => "Low Stock",
        "OUT_OF_STOCK" => "Out of Stock",
        _ => StockStatus
    };
    public string LastMovementDisplay => LastMovementAt.HasValue
        ? DateTimeOffset.FromUnixTimeMilliseconds(LastMovementAt.Value).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture)
        : "—";
}

/// <summary>
/// Paginated inventory catalogue result DTO.
/// </summary>
public sealed record InventoryPageDto(
    [property: JsonPropertyName("items")] IReadOnlyList<InventoryItemDto> Items,
    [property: JsonPropertyName("total_count")] long TotalCount,
    [property: JsonPropertyName("page")] uint Page,
    [property: JsonPropertyName("page_size")] uint PageSize);

/// <summary>
/// Immutable stock movement history row DTO.
/// </summary>
public sealed record StockMovementDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("unit_code")] string UnitCode,
    [property: JsonPropertyName("movement_type")] string MovementType,
    [property: JsonPropertyName("quantity_delta_scaled")] long QuantityDeltaScaled,
    [property: JsonPropertyName("previous_quantity_scaled")] long? PreviousQuantityScaled,
    [property: JsonPropertyName("resulting_quantity_scaled")] long? ResultingQuantityScaled,
    [property: JsonPropertyName("source_document_type")] string SourceDocumentType,
    [property: JsonPropertyName("reason")] string? Reason,
    [property: JsonPropertyName("created_at")] long CreatedAt,
    [property: JsonPropertyName("was_idempotent_replay")] bool WasIdempotentReplay)
{
    public string FormattedDelta => $"{(QuantityDeltaScaled >= 0 ? "+" : "")}{QuantityDeltaScaled / 10_000.0m:0.####} {UnitCode}";
    public string FormattedResulting => ResultingQuantityScaled.HasValue
        ? $"{ResultingQuantityScaled.Value / 10_000.0m:0.####} {UnitCode}"
        : "—";
    public string TimestampDisplay =>
        DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

/// <summary>
/// Paginated stock movement history DTO.
/// </summary>
public sealed record MovementPageDto(
    [property: JsonPropertyName("items")] IReadOnlyList<StockMovementDto> Items,
    [property: JsonPropertyName("total_count")] long TotalCount,
    [property: JsonPropertyName("page")] uint Page,
    [property: JsonPropertyName("page_size")] uint PageSize);

/// <summary>
/// Product stock details DTO including recent movements.
/// </summary>
public sealed record ProductStockDetailDto(
    [property: JsonPropertyName("item")] InventoryItemDto Item,
    [property: JsonPropertyName("recent_movements")] IReadOnlyList<StockMovementDto> RecentMovements);

/// <summary>
/// Single ledger vs balance reconciliation discrepancy DTO.
/// </summary>
public sealed record ReconciliationDiscrepancyDto(
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("stored_balance_scaled")] long StoredBalanceScaled,
    [property: JsonPropertyName("ledger_balance_scaled")] long LedgerBalanceScaled,
    [property: JsonPropertyName("difference_scaled")] long DifferenceScaled);

/// <summary>
/// Read-only reconciliation report DTO.
/// </summary>
public sealed record ReconciliationReportDto(
    [property: JsonPropertyName("products_checked")] long ProductsChecked,
    [property: JsonPropertyName("discrepancies")] IReadOnlyList<ReconciliationDiscrepancyDto> Discrepancies);
