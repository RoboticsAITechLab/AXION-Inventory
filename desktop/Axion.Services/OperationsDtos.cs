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
    [JsonPropertyName("product_count")] public long ProductCount { get; set; }
    [JsonPropertyName("total_quantity_scaled")] public long TotalQuantityScaled { get; set; }

    public string DisplayLabel => $"{Code} — {Name}";
    public string StatusLabel => IsActive ? "Active" : "Inactive";
    public string RoleLabel => IsDefault ? "Default" : "";
    public string TotalQuantityDisplay => (TotalQuantityScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string AddressDisplay => string.IsNullOrWhiteSpace(Address) ? "—" : Address!;
    public string ToggleButtonLabel => IsDefault ? "Protected" : (IsActive ? "Deactivate" : "Activate");
    public bool CanToggleActive => !IsDefault;
}

public sealed class WarehouseStockDto
{
    [JsonPropertyName("warehouse_id")] public string WarehouseId { get; set; } = "";
    [JsonPropertyName("warehouse_code")] public string WarehouseCode { get; set; } = "";
    [JsonPropertyName("product_id")] public string ProductId { get; set; } = "";
    [JsonPropertyName("sku")] public string Sku { get; set; } = "";
    [JsonPropertyName("product_name")] public string ProductName { get; set; } = "";
    [JsonPropertyName("quantity_scaled")] public long QuantityScaled { get; set; }
    [JsonPropertyName("global_on_hand_scaled")] public long GlobalOnHandScaled { get; set; }
    [JsonPropertyName("unallocated_scaled")] public long UnallocatedScaled { get; set; }
    [JsonPropertyName("location_bin")] public string? LocationBin { get; set; }

    public string QuantityDisplay => (QuantityScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string GlobalOnHandDisplay => (GlobalOnHandScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string UnallocatedDisplay => (UnallocatedScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string BinDisplay => string.IsNullOrWhiteSpace(LocationBin) ? "—" : LocationBin!;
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
    [JsonPropertyName("warehouse_code")] public string? WarehouseCode { get; set; }
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("notes")] public string? Notes { get; set; }
    [JsonPropertyName("item_count")] public long ItemCount { get; set; }
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string WarehouseDisplay => string.IsNullOrWhiteSpace(WarehouseCode) ? "All" : WarehouseCode!;
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
    public bool IsOpen => string.Equals(Status, "OPEN", StringComparison.OrdinalIgnoreCase);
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
