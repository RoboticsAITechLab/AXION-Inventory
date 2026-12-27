using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;
using Axion.Interop;

namespace Axion.Services;

/// <summary>
/// Async application service facade over the Rust native engine for Product Management.
/// Never accesses SQLite directly.
/// </summary>
public sealed class CatalogService : IDisposable
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull
    };

    private readonly string _dbPath;
    private AxionEngineHandle? _handle;
    private readonly Lock _initLock = new();

    public CatalogService(string? customDbPath = null)
    {
        _dbPath = customDbPath ?? Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "AXION",
            "data",
            "axion.db");
    }

    public string DatabasePath => _dbPath;

    /// <summary>
    /// Active opaque session token injected automatically into every Phase 3–6 FFI command
    /// so Rust enforces RBAC without requiring duplicate token arguments in every service method.
    /// </summary>
    public string? ActiveSessionToken { get; set; }

    private AxionEngineHandle EnsureOpen()
    {
        lock (_initLock)
        {
            if (_handle is { IsInvalid: false, IsClosed: false })
            {
                return _handle;
            }
            _handle = CoreNativeBridge.OpenEngine(_dbPath);
            return _handle;
        }
    }

    private sealed record FfiEnvelope<T>(
        [property: JsonPropertyName("ok")] bool Ok,
        [property: JsonPropertyName("data")] T? Data,
        [property: JsonPropertyName("error")] CoreErrorDto? Error);

    internal Task<CoreResult<T>> ExecuteCommandAsync<T>(object command, CancellationToken ct = default) =>
        ExecuteAsync<T>(command, ct);

    private Task<CoreResult<T>> ExecuteAsync<T>(object command, CancellationToken ct = default)
    {
        return Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            try
            {
                var handle = EnsureOpen();
                var reqJson = JsonSerializer.Serialize(command, JsonOptions);
                if (!string.IsNullOrEmpty(ActiveSessionToken))
                {
                    var node = JsonNode.Parse(reqJson) as JsonObject;
                    if (node is not null && !node.ContainsKey("session_token"))
                    {
                        node["session_token"] = ActiveSessionToken;
                        reqJson = node.ToJsonString(JsonOptions);
                    }
                }
                var (_, respJson) = CoreNativeBridge.ExecuteJson(handle, reqJson);
                if (string.IsNullOrWhiteSpace(respJson))
                {
                    return CoreResult.Failure<T>("EMPTY_RESPONSE", "Native core returned an empty response.");
                }

                var env = JsonSerializer.Deserialize<FfiEnvelope<T>>(respJson, JsonOptions);
                if (env is null)
                {
                    return CoreResult.Failure<T>("DESERIALIZATION", "Failed to parse native core response.");
                }

                return env.Ok && env.Data is not null
                    ? CoreResult.Success(env.Data)
                    : CoreResult.Failure<T>(env.Error?.Code ?? "ERROR", env.Error?.Message ?? "Operation failed.");
            }
            catch (DllNotFoundException)
            {
                return CoreResult.Failure<T>("DLL_NOT_FOUND", "axion_core.dll was not found beside Axion.Desktop.exe.");
            }
            catch (Exception ex) when (ex is InvalidOperationException or BadImageFormatException or EntryPointNotFoundException)
            {
                return CoreResult.Failure<T>("ENGINE_ERROR", ex.Message);
            }
        }, ct);
    }

    public Task<CoreResult<BusinessDto>> GetBusinessContextAsync(CancellationToken ct = default) =>
        ExecuteAsync<BusinessDto>(new { op = "get_business_context" }, ct);

    public Task<CoreResult<List<UnitDto>>> ListUnitsAsync(CancellationToken ct = default) =>
        ExecuteAsync<List<UnitDto>>(new { op = "list_units" }, ct);

    public Task<CoreResult<UnitDto>> CreateUnitAsync(string code, string name, bool allowFractional, CancellationToken ct = default) =>
        ExecuteAsync<UnitDto>(new { op = "create_unit", code, name, allow_fractional = allowFractional }, ct);

    public Task<CoreResult<List<CategoryDto>>> ListCategoriesAsync(bool includeArchived = false, CancellationToken ct = default) =>
        ExecuteAsync<List<CategoryDto>>(new { op = "list_categories", include_archived = includeArchived }, ct);

    public Task<CoreResult<CategoryDto>> CreateCategoryAsync(string name, string? parentId = null, CancellationToken ct = default) =>
        ExecuteAsync<CategoryDto>(new { op = "create_category", name, parent_id = parentId }, ct);

    public Task<CoreResult<bool>> UpdateCategoryAsync(string id, string name, CancellationToken ct = default) =>
        ExecuteAsync<bool>(new { op = "update_category", id, name }, ct);

    public Task<CoreResult<bool>> ArchiveCategoryAsync(string id, CancellationToken ct = default) =>
        ExecuteAsync<bool>(new { op = "archive_category", id }, ct);

    public Task<CoreResult<bool>> RestoreCategoryAsync(string id, CancellationToken ct = default) =>
        ExecuteAsync<bool>(new { op = "restore_category", id }, ct);

    public Task<CoreResult<List<BrandDto>>> ListBrandsAsync(bool includeArchived = false, CancellationToken ct = default) =>
        ExecuteAsync<List<BrandDto>>(new { op = "list_brands", include_archived = includeArchived }, ct);

    public Task<CoreResult<BrandDto>> CreateBrandAsync(string name, CancellationToken ct = default) =>
        ExecuteAsync<BrandDto>(new { op = "create_brand", name }, ct);

    public Task<CoreResult<bool>> UpdateBrandAsync(string id, string name, CancellationToken ct = default) =>
        ExecuteAsync<bool>(new { op = "update_brand", id, name }, ct);

    public Task<CoreResult<bool>> ArchiveBrandAsync(string id, CancellationToken ct = default) =>
        ExecuteAsync<bool>(new { op = "archive_brand", id }, ct);

    public Task<CoreResult<ProductPageDto>> ListProductsAsync(
        string? search,
        string? categoryId,
        string? brandId,
        string status,
        string sortBy,
        string sortDir,
        uint page,
        uint pageSize,
        CancellationToken ct = default) =>
        ExecuteAsync<ProductPageDto>(new
        {
            op = "list_products",
            search,
            category_id = categoryId,
            brand_id = brandId,
            status,
            sort_by = sortBy,
            sort_dir = sortDir,
            page,
            page_size = pageSize
        }, ct);

    public Task<CoreResult<ProductDto>> CreateProductAsync(
        string? categoryId,
        string? brandId,
        string unitId,
        string sku,
        string? barcode,
        string name,
        string? description,
        string? imageRef,
        string currencyCode,
        long costPriceMinor,
        long salePriceMinor,
        long taxRateBps,
        long reorderLevelScaled,
        CancellationToken ct = default) =>
        ExecuteAsync<ProductDto>(new
        {
            op = "create_product",
            category_id = categoryId,
            brand_id = brandId,
            unit_id = unitId,
            sku,
            barcode,
            name,
            description,
            image_ref = imageRef,
            currency_code = currencyCode,
            cost_price_minor = costPriceMinor,
            sale_price_minor = salePriceMinor,
            tax_rate_bps = taxRateBps,
            reorder_level_scaled = reorderLevelScaled
        }, ct);

    public Task<CoreResult<ProductDto>> UpdateProductAsync(
        string id,
        string? categoryId,
        string? brandId,
        string unitId,
        string sku,
        string? barcode,
        string name,
        string? description,
        string? imageRef,
        string currencyCode,
        long costPriceMinor,
        long salePriceMinor,
        long taxRateBps,
        long reorderLevelScaled,
        CancellationToken ct = default) =>
        ExecuteAsync<ProductDto>(new
        {
            op = "update_product",
            id,
            category_id = categoryId,
            brand_id = brandId,
            unit_id = unitId,
            sku,
            barcode,
            name,
            description,
            image_ref = imageRef,
            currency_code = currencyCode,
            cost_price_minor = costPriceMinor,
            sale_price_minor = salePriceMinor,
            tax_rate_bps = taxRateBps,
            reorder_level_scaled = reorderLevelScaled
        }, ct);

    public Task<CoreResult<bool>> ArchiveProductAsync(string id, CancellationToken ct = default) =>
        ExecuteAsync<bool>(new { op = "archive_product", id }, ct);

    public Task<CoreResult<ProductDto>> RestoreProductAsync(string id, CancellationToken ct = default) =>
        ExecuteAsync<ProductDto>(new { op = "restore_product", id }, ct);

    public Task<CoreResult<bool>> DeleteProductAsync(string id, CancellationToken ct = default) =>
        ExecuteAsync<bool>(new { op = "delete_product", id }, ct);

    public void Dispose()
    {
        lock (_initLock)
        {
            _handle?.Dispose();
            _handle = null;
        }
    }
}
