using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services;

public sealed class WarehouseDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("address")] public string? Address { get; set; }
    [JsonPropertyName("is_default")] public bool IsDefault { get; set; }
    [JsonPropertyName("is_active")] public bool IsActive { get; set; }

    public string DisplayLabel => $"{Code} — {Name}";
}

public sealed class WarehouseStockDto
{
    [JsonPropertyName("warehouse_id")] public string WarehouseId { get; set; } = "";
    [JsonPropertyName("warehouse_code")] public string WarehouseCode { get; set; } = "";
    [JsonPropertyName("product_id")] public string ProductId { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("product_name")] public string ProductName { get; set; } = "";
    [JsonPropertyName("quantity_scaled")] public long QuantityScaled { get; set; }
    [JsonPropertyName("location_bin")] public string? LocationBin { get; set; }

    public string QuantityDisplay => (QuantityScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
}

public sealed class WarehouseTransferDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("doc_number")] public string DocNumber { get; set; } = "";
    [JsonPropertyName("from_warehouse_code")] public string FromWarehouseCode { get; set; } = "";
    [JsonPropertyName("to_warehouse_code")] public string ToWarehouseCode { get; set; } = "";
    [JsonPropertyName("product_name")] public string ProductName { get; set; } = "";
    [JsonPropertyName("quantity_scaled")] public long QuantityScaled { get; set; }
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string QuantityDisplay => (QuantityScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public sealed class StockVerificationDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("doc_number")] public string DocNumber { get; set; } = "";
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("notes")] public string? Notes { get; set; }
    [JsonPropertyName("item_count")] public long ItemCount { get; set; }
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public sealed class StockVerificationItemDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("product_id")] public string ProductId { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("product_name")] public string ProductName { get; set; } = "";
    [JsonPropertyName("expected_scaled")] public long ExpectedScaled { get; set; }
    [JsonPropertyName("counted_scaled")] public long CountedScaled { get; set; }
    [JsonPropertyName("variance_scaled")] public long VarianceScaled { get; set; }

    public string ExpectedDisplay => (ExpectedScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string CountedDisplay => (CountedScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string VarianceDisplay => (VarianceScaled / 10_000m).ToString("+0.####;-0.####;0", CultureInfo.InvariantCulture);
}
