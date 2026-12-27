using System.Collections.ObjectModel;
using System.Globalization;
using System.Windows;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Filter option item for combo boxes (supports optional "All" / "None" entry with null Id).
/// </summary>
public sealed record LookupOption(string? Id, string Label);

/// <summary>
/// Product Details presentation ViewModel supporting safe deletion with backend guardrails.
/// </summary>
public sealed partial class ProductDetailsViewModel : ObservableObject
{
    private readonly CatalogService? _catalog;

    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private bool _isDeleting;

    public ProductDetailsViewModel(ProductDto product, ProductImageService imageService, CatalogService? catalog = null)
    {
        Product = product;
        _catalog = catalog;
        ImagePath = imageService.ResolvePath(product.ImageRef);
        HasImage = ImagePath is not null;
        ImageMissingMessage = !string.IsNullOrWhiteSpace(product.ImageRef) && !HasImage
            ? $"Image file '{product.ImageRef}' is missing or inaccessible on disk."
            : null;
        CreatedAtText = DateTimeOffset.FromUnixTimeMilliseconds(product.CreatedAt).ToLocalTime().ToString("g", CultureInfo.CurrentCulture);
        UpdatedAtText = DateTimeOffset.FromUnixTimeMilliseconds(product.UpdatedAt).ToLocalTime().ToString("g", CultureInfo.CurrentCulture);
    }

    public ProductDto Product { get; }
    public string? ImagePath { get; }
    public bool HasImage { get; }
    public bool ShowPlaceholder => !HasImage;
    public string? ImageMissingMessage { get; }
    public string CreatedAtText { get; }
    public string UpdatedAtText { get; }
    public bool CanDelete => _catalog is not null && !IsDeleting;

    public async Task<bool> DeleteProductAsync()
    {
        if (_catalog is null || IsDeleting)
        {
            return false;
        }
        IsDeleting = true;
        ErrorMessage = null;
        OnPropertyChanged(nameof(CanDelete));
        try
        {
            var res = await _catalog.DeleteProductAsync(Product.Id);
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to delete product.";
                return false;
            }
            return true;
        }
        finally
        {
            IsDeleting = false;
            OnPropertyChanged(nameof(CanDelete));
        }
    }
}

/// <summary>
/// Form ViewModel for creating or editing a product.
/// Domain validation is authoritative in Rust; client parsing only converts decimal input to integer minor units.
/// </summary>
public sealed partial class ProductFormViewModel : ObservableObject
{
    private readonly CatalogService _catalog;
    private readonly ProductImageService _images;
    private readonly string _currencyCode;
    private readonly ProductDto? _existing;
    private bool _isSaving;

    [ObservableProperty] private string _title;
    [ObservableProperty] private string _name = string.Empty;
    [ObservableProperty] private string _sku = string.Empty;
    [ObservableProperty] private string _barcode = string.Empty;
    [ObservableProperty] private string _description = string.Empty;
    [ObservableProperty] private string? _selectedCategoryId;
    [ObservableProperty] private string? _selectedBrandId;
    [ObservableProperty] private string? _selectedUnitId;
    [ObservableProperty] private string _costPriceText = "0.00";
    [ObservableProperty] private string _salePriceText = "0.00";
    [ObservableProperty] private string _taxPercentText = "0.00";
    [ObservableProperty] private string _reorderText = "0";
    [ObservableProperty] private string? _imageRef;
    [ObservableProperty] private string? _imagePreviewPath;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private bool _isDirty;

    public ObservableCollection<LookupOption> Categories { get; } = [];
    public ObservableCollection<LookupOption> Brands { get; } = [];
    public ObservableCollection<LookupOption> Units { get; } = [];

    public ProductFormViewModel(
        CatalogService catalog,
        ProductImageService images,
        string currencyCode,
        IEnumerable<CategoryDto> categories,
        IEnumerable<BrandDto> brands,
        IEnumerable<UnitDto> units,
        ProductDto? existing = null)
    {
        _catalog = catalog;
        _images = images;
        _currencyCode = currencyCode;
        _existing = existing;
        _title = existing is null ? "New Product" : $"Edit Product — {existing.Sku}";

        Categories.Add(new LookupOption(null, "(None)"));
        foreach (var c in categories)
        {
            Categories.Add(new LookupOption(c.Id, c.Name));
        }

        Brands.Add(new LookupOption(null, "(None)"));
        foreach (var b in brands)
        {
            Brands.Add(new LookupOption(b.Id, b.Name));
        }

        foreach (var u in units)
        {
            Units.Add(new LookupOption(u.Id, $"{u.Code} — {u.Name}"));
        }

        if (existing is not null)
        {
            _name = existing.Name;
            _sku = existing.Sku;
            _barcode = existing.Barcode ?? string.Empty;
            _description = existing.Description ?? string.Empty;
            _selectedCategoryId = existing.CategoryId;
            _selectedBrandId = existing.BrandId;
            _selectedUnitId = existing.UnitId;
            _costPriceText = (existing.CostPriceMinor / 100.0m).ToString("F2", CultureInfo.InvariantCulture);
            _salePriceText = (existing.SalePriceMinor / 100.0m).ToString("F2", CultureInfo.InvariantCulture);
            _taxPercentText = (existing.TaxRateBps / 100.0m).ToString("F2", CultureInfo.InvariantCulture);
            _reorderText = (existing.ReorderLevelScaled / 10_000.0m).ToString("0.####", CultureInfo.InvariantCulture);
            _imageRef = existing.ImageRef;
            _imagePreviewPath = images.ResolvePath(existing.ImageRef);
        }
        else if (Units.Count > 0)
        {
            _selectedUnitId = Units[0].Id;
        }

        PropertyChanged += (_, e) =>
        {
            if (e.PropertyName is not (nameof(IsDirty) or nameof(ErrorMessage) or nameof(ImagePreviewPath)))
            {
                IsDirty = true;
            }
        };
    }

    public string CurrencyCode => _currencyCode;

    public bool HasImagePreview => !string.IsNullOrWhiteSpace(ImagePreviewPath);
    public bool ShowImagePlaceholder => !HasImagePreview;
    public string? ImageMissingWarning => !string.IsNullOrWhiteSpace(ImageRef) && string.IsNullOrWhiteSpace(ImagePreviewPath)
        ? $"Image file '{ImageRef}' was not found on disk. Select a new image or click Remove."
        : null;

    partial void OnImagePreviewPathChanged(string? value)
    {
        OnPropertyChanged(nameof(HasImagePreview));
        OnPropertyChanged(nameof(ShowImagePlaceholder));
        OnPropertyChanged(nameof(ImageMissingWarning));
    }

    partial void OnImageRefChanged(string? value)
    {
        OnPropertyChanged(nameof(ImageMissingWarning));
    }

    public void SetImportedImage(string filePath)
    {
        try
        {
            var refName = _images.ImportImage(filePath);
            ImageRef = refName;
            ImagePreviewPath = _images.ResolvePath(refName);
            ErrorMessage = null;
        }
        catch (InvalidOperationException ex)
        {
            ErrorMessage = ex.Message;
        }
    }

    [RelayCommand]
    private void RemoveImage()
    {
        ImageRef = null;
        ImagePreviewPath = null;
    }

    public async Task<bool> SaveAsync()
    {
        if (_isSaving)
        {
            return false;
        }
        _isSaving = true;
        ErrorMessage = null;

        try
        {
            if (string.IsNullOrWhiteSpace(SelectedUnitId))
            {
                ErrorMessage = "Please select a unit of measurement.";
                return false;
            }
            if (!TryParseMinorUnits(CostPriceText, out var costMinor))
            {
                ErrorMessage = "Purchase cost must be a valid decimal amount.";
                return false;
            }
            if (costMinor < 0)
            {
                ErrorMessage = "Purchase cost cannot be negative.";
                return false;
            }
            if (!TryParseMinorUnits(SalePriceText, out var saleMinor))
            {
                ErrorMessage = "Selling price must be a valid decimal amount.";
                return false;
            }
            if (saleMinor < 0)
            {
                ErrorMessage = "Selling price cannot be negative.";
                return false;
            }
            if (!TryParseBps(TaxPercentText, out var taxBps))
            {
                ErrorMessage = "Tax rate must be a valid percentage (e.g., 18 or 5.5).";
                return false;
            }
            if (!TryParseScaledQty(ReorderText, out var reorderScaled))
            {
                ErrorMessage = "Reorder level must be a valid quantity (up to 4 decimal places).";
                return false;
            }

            var res = _existing is null
                ? await _catalog.CreateProductAsync(
                    SelectedCategoryId, SelectedBrandId, SelectedUnitId,
                    Sku, string.IsNullOrWhiteSpace(Barcode) ? null : Barcode,
                    Name, string.IsNullOrWhiteSpace(Description) ? null : Description,
                    ImageRef, _currencyCode, costMinor, saleMinor, taxBps, reorderScaled)
                : await _catalog.UpdateProductAsync(
                    _existing.Id,
                    SelectedCategoryId, SelectedBrandId, SelectedUnitId,
                    Sku, string.IsNullOrWhiteSpace(Barcode) ? null : Barcode,
                    Name, string.IsNullOrWhiteSpace(Description) ? null : Description,
                    ImageRef, _currencyCode, costMinor, saleMinor, taxBps, reorderScaled);

            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to save product.";
                return false;
            }

            IsDirty = false;
            return true;
        }
        finally
        {
            _isSaving = false;
        }
    }

    private static bool TryParseMinorUnits(string text, out long minor)
    {
        minor = 0;
        if (!decimal.TryParse(text.Trim(), NumberStyles.Number, CultureInfo.InvariantCulture, out var d))
        {
            return false;
        }
        minor = (long)Math.Round(d * 100m, MidpointRounding.ToEven);
        return true;
    }

    private static bool TryParseBps(string text, out long bps)
    {
        bps = 0;
        if (!decimal.TryParse(text.Trim(), NumberStyles.Number, CultureInfo.InvariantCulture, out var d))
        {
            return false;
        }
        bps = (long)Math.Round(d * 100m, MidpointRounding.ToEven);
        return true;
    }

    private static bool TryParseScaledQty(string text, out long scaled)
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
/// Full Product Management ViewModel owning catalogue search/filter/sort/pagination
/// plus Categories, Brands, and Units management.
/// </summary>
public sealed partial class ProductsViewModel : ObservableObject
{
    private readonly CatalogService _catalog;
    private readonly ProductImageService _images;
    private string _currencyCode = ActiveCurrencyContext.CurrencyCode;
    private bool _initialized;

    [ObservableProperty] private bool _isBusy;
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;

    // Catalogue filters & pagination
    [ObservableProperty] private string _searchText = string.Empty;
    [ObservableProperty] private string? _filterCategoryId;
    [ObservableProperty] private string? _filterBrandId;
    [ObservableProperty] private string _filterStatus = "active";
    [ObservableProperty] private string _sortBy = "name";
    [ObservableProperty] private string _sortDir = "asc";
    [ObservableProperty] private uint _currentPage = 1;
    [ObservableProperty] private uint _pageSize = 25;
    [ObservableProperty] private long _totalCount;
    [ObservableProperty] private ProductDto? _selectedProduct;

    // Classification inputs
    [ObservableProperty] private string _newCategoryName = string.Empty;
    [ObservableProperty] private string _editCategoryName = string.Empty;
    [ObservableProperty] private bool _showArchivedCategories;
    [ObservableProperty] private CategoryDto? _selectedCategory;
    [ObservableProperty] private string _newBrandName = string.Empty;
    [ObservableProperty] private BrandDto? _selectedBrand;
    [ObservableProperty] private string _newUnitCode = string.Empty;
    [ObservableProperty] private string _newUnitName = string.Empty;
    [ObservableProperty] private bool _newUnitAllowFractional;

    public bool CanArchiveSelectedProduct => SelectedProduct is not null && SelectedProduct.DeletedAt is null && SelectedProduct.IsActive;
    public bool CanRestoreSelectedProduct => SelectedProduct is not null && (SelectedProduct.DeletedAt is not null || !SelectedProduct.IsActive);
    public bool CanEditSelectedCategory => SelectedCategory is not null && SelectedCategory.DeletedAt is null && SelectedCategory.IsActive;
    public bool CanArchiveSelectedCategory => SelectedCategory is not null && SelectedCategory.DeletedAt is null && SelectedCategory.IsActive;
    public bool CanRestoreSelectedCategory => SelectedCategory is not null && (SelectedCategory.DeletedAt is not null || !SelectedCategory.IsActive);

    public string EmptyStateMessage => string.IsNullOrWhiteSpace(SearchText)
        ? (FilterStatus == "archived" ? "No archived products found." : "No products found. Click '+ New Product' to add your first item.")
        : $"No products matched '{SearchText.Trim()}'. Try a different name, SKU, or barcode, or click Reset.";

    partial void OnSelectedProductChanged(ProductDto? value)
    {
        OnPropertyChanged(nameof(CanArchiveSelectedProduct));
        OnPropertyChanged(nameof(CanRestoreSelectedProduct));
    }

    partial void OnSelectedCategoryChanged(CategoryDto? value)
    {
        EditCategoryName = value?.Name ?? string.Empty;
        OnPropertyChanged(nameof(CanEditSelectedCategory));
        OnPropertyChanged(nameof(CanArchiveSelectedCategory));
        OnPropertyChanged(nameof(CanRestoreSelectedCategory));
    }

    partial void OnShowArchivedCategoriesChanged(bool value)
    {
        _ = LoadLookupsOnlyAsync();
    }

    public ObservableCollection<ProductDto> Products { get; } = [];
    public ObservableCollection<CategoryDto> Categories { get; } = [];
    public ObservableCollection<BrandDto> Brands { get; } = [];
    public ObservableCollection<UnitDto> Units { get; } = [];
    public ObservableCollection<LookupOption> CategoryFilterOptions { get; } = [];
    public ObservableCollection<LookupOption> BrandFilterOptions { get; } = [];

    public IReadOnlyList<LookupOption> StatusOptions { get; } =
    [
        new("active", "Active"),
        new("archived", "Archived"),
        new("all", "All")
    ];

    public IReadOnlyList<LookupOption> SortOptions { get; } =
    [
        new("name", "Name"),
        new("sku", "SKU"),
        new("sale_price", "Selling Price"),
        new("updated_at", "Last Updated")
    ];

    public string PageSummary => TotalCount == 0
        ? "0 products"
        : $"Page {CurrentPage} of {Math.Max(1, (int)Math.Ceiling(TotalCount / (double)PageSize))} ({TotalCount} total)";

    public bool IsEmpty => !IsBusy && Products.Count == 0 && string.IsNullOrEmpty(ErrorMessage);

    public ProductsViewModel(CatalogService catalog, ProductImageService images)
    {
        _catalog = catalog;
        _images = images;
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
        ErrorMessage = null;
        IsBusy = true;
        try
        {
            var biz = await _catalog.GetBusinessContextAsync();
            if (!biz.IsSuccess || biz.Data is null)
            {
                ErrorMessage = biz.Error?.Message ?? "Unable to connect to Rust core engine.";
                return;
            }
            _currencyCode = biz.Data.CurrencyCode;

            await LoadLookupsInternalAsync();
            await LoadProductsInternalAsync();
        }
        finally
        {
            IsBusy = false;
            OnPropertyChanged(nameof(IsEmpty));
            OnPropertyChanged(nameof(PageSummary));
        }
    }

    private async Task LoadLookupsOnlyAsync()
    {
        await LoadLookupsInternalAsync();
    }

    private async Task LoadLookupsInternalAsync()
    {
        var cats = await _catalog.ListCategoriesAsync(includeArchived: ShowArchivedCategories);
        if (cats.IsSuccess && cats.Data is not null)
        {
            Categories.Clear();
            CategoryFilterOptions.Clear();
            CategoryFilterOptions.Add(new LookupOption(null, "All Categories"));
            foreach (var c in cats.Data)
            {
                Categories.Add(c);
                if (c.DeletedAt is null && c.IsActive)
                {
                    CategoryFilterOptions.Add(new LookupOption(c.Id, c.Name));
                }
            }
        }

        var brands = await _catalog.ListBrandsAsync(includeArchived: false);
        if (brands.IsSuccess && brands.Data is not null)
        {
            Brands.Clear();
            BrandFilterOptions.Clear();
            BrandFilterOptions.Add(new LookupOption(null, "All Brands"));
            foreach (var b in brands.Data)
            {
                Brands.Add(b);
                BrandFilterOptions.Add(new LookupOption(b.Id, b.Name));
            }
        }

        var units = await _catalog.ListUnitsAsync();
        if (units.IsSuccess && units.Data is not null)
        {
            Units.Clear();
            foreach (var u in units.Data)
            {
                Units.Add(u);
            }
        }
    }

    private async Task LoadProductsInternalAsync()
    {
        var res = await _catalog.ListProductsAsync(
            string.IsNullOrWhiteSpace(SearchText) ? null : SearchText,
            FilterCategoryId,
            FilterBrandId,
            FilterStatus,
            SortBy,
            SortDir,
            CurrentPage,
            PageSize);

        Products.Clear();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to load products.";
            TotalCount = 0;
            return;
        }

        foreach (var p in res.Data.Items)
        {
            Products.Add(p);
        }
        TotalCount = res.Data.TotalCount;
        OnPropertyChanged(nameof(PageSummary));
        OnPropertyChanged(nameof(IsEmpty));
    }

    [RelayCommand]
    private async Task SearchAsync()
    {
        if (IsBusy)
        {
            return;
        }
        CurrentPage = 1;
        IsBusy = true;
        ErrorMessage = null;
        try
        {
            await LoadProductsInternalAsync();
        }
        finally
        {
            IsBusy = false;
            OnPropertyChanged(nameof(IsEmpty));
            OnPropertyChanged(nameof(EmptyStateMessage));
        }
    }

    [RelayCommand]
    private async Task ResetFiltersAsync()
    {
        SearchText = string.Empty;
        FilterCategoryId = null;
        FilterBrandId = null;
        FilterStatus = "active";
        SortBy = "name";
        SortDir = "asc";
        CurrentPage = 1;
        await SearchAsync();
    }

    [RelayCommand]
    private async Task PreviousPageAsync()
    {
        if (CurrentPage <= 1)
        {
            return;
        }
        CurrentPage--;
        await LoadProductsPageOnlyAsync();
    }

    [RelayCommand]
    private async Task NextPageAsync()
    {
        var maxPage = (uint)Math.Max(1, (int)Math.Ceiling(TotalCount / (double)PageSize));
        if (CurrentPage >= maxPage)
        {
            return;
        }
        CurrentPage++;
        await LoadProductsPageOnlyAsync();
    }

    private async Task LoadProductsPageOnlyAsync()
    {
        IsBusy = true;
        ErrorMessage = null;
        try
        {
            await LoadProductsInternalAsync();
        }
        finally
        {
            IsBusy = false;
            OnPropertyChanged(nameof(IsEmpty));
        }
    }

    public ProductFormViewModel CreateFormViewModel(ProductDto? existing = null) =>
        new(_catalog, _images, _currencyCode, Categories.Where(c => c.DeletedAt is null && c.IsActive), Brands, Units, existing);

    public ProductDetailsViewModel CreateDetailsViewModel(ProductDto product) =>
        new(product, _images, _catalog);

    [RelayCommand]
    private async Task ArchiveSelectedProductAsync()
    {
        if (SelectedProduct is null)
        {
            return;
        }
        var confirm = MessageBox.Show(
            $"Archive product '{SelectedProduct.Name}' ({SelectedProduct.Sku})?\n\nArchived products are hidden from active listings while preserving historical records.",
            "Confirm Archive Product",
            MessageBoxButton.YesNo,
            MessageBoxImage.Warning);
        if (confirm != MessageBoxResult.Yes)
        {
            return;
        }

        var res = await _catalog.ArchiveProductAsync(SelectedProduct.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to archive product.";
            return;
        }
        StatusMessage = $"Archived {SelectedProduct.Sku}.";
        await SearchAsync();
    }

    [RelayCommand]
    private async Task RestoreSelectedProductAsync()
    {
        if (SelectedProduct is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _catalog.RestoreProductAsync(SelectedProduct.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to restore product.";
            return;
        }
        StatusMessage = $"Restored {SelectedProduct.Sku} to Active catalogue.";
        await SearchAsync();
    }

    [RelayCommand]
    private async Task AddCategoryAsync()
    {
        ErrorMessage = null;
        var res = await _catalog.CreateCategoryAsync(NewCategoryName);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        NewCategoryName = string.Empty;
        StatusMessage = "Category created.";
        await LoadLookupsInternalAsync();
    }

    [RelayCommand]
    private async Task UpdateSelectedCategoryAsync()
    {
        if (SelectedCategory is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _catalog.UpdateCategoryAsync(SelectedCategory.Id, EditCategoryName);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to update category.";
            return;
        }
        StatusMessage = "Category updated.";
        await LoadLookupsInternalAsync();
        await SearchAsync();
    }

    [RelayCommand]
    private async Task ArchiveSelectedCategoryAsync()
    {
        if (SelectedCategory is null)
        {
            return;
        }
        var confirm = MessageBox.Show(
            $"Archive category '{SelectedCategory.Name}'?\n\nCategories referenced by active products cannot be archived.",
            "Confirm Archive Category",
            MessageBoxButton.YesNo,
            MessageBoxImage.Warning);
        if (confirm != MessageBoxResult.Yes)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _catalog.ArchiveCategoryAsync(SelectedCategory.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = "Category archived.";
        await LoadLookupsInternalAsync();
    }

    [RelayCommand]
    private async Task RestoreSelectedCategoryAsync()
    {
        if (SelectedCategory is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _catalog.RestoreCategoryAsync(SelectedCategory.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to restore category.";
            return;
        }
        StatusMessage = "Category restored.";
        await LoadLookupsInternalAsync();
    }

    [RelayCommand]
    private async Task AddBrandAsync()
    {
        ErrorMessage = null;
        var res = await _catalog.CreateBrandAsync(NewBrandName);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        NewBrandName = string.Empty;
        StatusMessage = "Brand created.";
        await LoadLookupsInternalAsync();
    }

    [RelayCommand]
    private async Task ArchiveSelectedBrandAsync()
    {
        if (SelectedBrand is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _catalog.ArchiveBrandAsync(SelectedBrand.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = "Brand archived.";
        await LoadLookupsInternalAsync();
    }

    [RelayCommand]
    private async Task AddUnitAsync()
    {
        ErrorMessage = null;
        var res = await _catalog.CreateUnitAsync(NewUnitCode, NewUnitName, NewUnitAllowFractional);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        NewUnitCode = string.Empty;
        NewUnitName = string.Empty;
        NewUnitAllowFractional = false;
        StatusMessage = "Unit added.";
        await LoadLookupsInternalAsync();
    }
}
