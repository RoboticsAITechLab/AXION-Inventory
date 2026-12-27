using System.Text.Json.Serialization;

namespace Axion.Services;

/// <summary>
/// Active business metadata returned by the Rust core engine.
/// </summary>
public sealed record BusinessDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("currency_code")] string CurrencyCode);

/// <summary>
/// Unit of measurement DTO.
/// </summary>
public sealed record UnitDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("code")] string Code,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("allow_fractional")] bool AllowFractional);

/// <summary>
/// Product category DTO.
/// </summary>
public sealed record CategoryDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("parent_id")] string? ParentId,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("version")] long Version,
    [property: JsonPropertyName("deleted_at")] long? DeletedAt)
{
    public string StatusLabel => DeletedAt is null && IsActive ? "Active" : "Archived";
}

/// <summary>
/// Product brand DTO.
/// </summary>
public sealed record BrandDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("version")] long Version,
    [property: JsonPropertyName("deleted_at")] long? DeletedAt);

/// <summary>
/// Product record DTO matching Rust `axion-ffi` responses.
/// </summary>
public sealed record ProductDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("category_id")] string? CategoryId,
    [property: JsonPropertyName("category_name")] string? CategoryName,
    [property: JsonPropertyName("brand_id")] string? BrandId,
    [property: JsonPropertyName("brand_name")] string? BrandName,
    [property: JsonPropertyName("unit_id")] string UnitId,
    [property: JsonPropertyName("unit_code")] string UnitCode,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("barcode")] string? Barcode,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("description")] string? Description,
    [property: JsonPropertyName("image_ref")] string? ImageRef,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("cost_price_minor")] long CostPriceMinor,
    [property: JsonPropertyName("sale_price_minor")] long SalePriceMinor,
    [property: JsonPropertyName("tax_rate_bps")] long TaxRateBps,
    [property: JsonPropertyName("reorder_level_scaled")] long ReorderLevelScaled,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("version")] long Version,
    [property: JsonPropertyName("created_at")] long CreatedAt,
    [property: JsonPropertyName("updated_at")] long UpdatedAt,
    [property: JsonPropertyName("deleted_at")] long? DeletedAt)
{
    public string FormattedCostPrice => $"{CurrencyCode} {CostPriceMinor / 100.0m:F2}";
    public string FormattedSalePrice => $"{CurrencyCode} {SalePriceMinor / 100.0m:F2}";
    public string FormattedTaxRate => $"{TaxRateBps / 100.0m:F2}%";
    public string FormattedReorder => $"{ReorderLevelScaled / 10_000.0m:0.####} {UnitCode}";
    public string StatusLabel => DeletedAt is null && IsActive ? "Active" : "Archived";
}

/// <summary>
/// Paginated product listing DTO.
/// </summary>
public sealed record ProductPageDto(
    [property: JsonPropertyName("items")] IReadOnlyList<ProductDto> Items,
    [property: JsonPropertyName("total_count")] long TotalCount,
    [property: JsonPropertyName("page")] uint Page,
    [property: JsonPropertyName("page_size")] uint PageSize);

/// <summary>
/// Structured error returned by the Rust core FFI envelope.
/// </summary>
public sealed record CoreErrorDto(
    [property: JsonPropertyName("code")] string Code,
    [property: JsonPropertyName("message")] string Message);

/// <summary>
/// Generic result wrapper for service calls into Rust core.
/// </summary>
public sealed record CoreResult<T>(bool IsSuccess, T? Data, CoreErrorDto? Error);

/// <summary>
/// Factory helpers for <see cref="CoreResult{T}"/>.
/// </summary>
public static class CoreResult
{
    public static CoreResult<T> Success<T>(T data) => new(true, data, null);
    public static CoreResult<T> Failure<T>(string code, string message) =>
        new(false, default, new CoreErrorDto(code, message));
}
