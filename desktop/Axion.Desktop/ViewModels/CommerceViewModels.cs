using System.Collections.ObjectModel;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

public sealed partial class SuppliersViewModel : ObservableObject
{
    private readonly CommerceService _commerce;
    private readonly CatalogService _catalog;
    private bool _initialized;

    [ObservableProperty] private string _searchText = string.Empty;
    [ObservableProperty] private string? _editingSupplierId;
    [ObservableProperty] private string _newCode = string.Empty;
    [ObservableProperty] private string _newName = string.Empty;
    [ObservableProperty] private string _legalName = string.Empty;
    [ObservableProperty] private string _newContact = string.Empty;
    [ObservableProperty] private string _newPhone = string.Empty;
    [ObservableProperty] private string _email = string.Empty;
    [ObservableProperty] private string _website = string.Empty;
    [ObservableProperty] private string _taxIdentifier = string.Empty;
    [ObservableProperty] private string _billingAddress = string.Empty;
    [ObservableProperty] private string _shippingAddress = string.Empty;
    [ObservableProperty] private string _city = string.Empty;
    [ObservableProperty] private string _stateProvince = string.Empty;
    [ObservableProperty] private string _country = string.Empty;
    [ObservableProperty] private string _postalCode = string.Empty;
    [ObservableProperty] private string _currencyCode = ActiveCurrencyContext.CurrencyCode;
    [ObservableProperty] private string _paymentTermsText = "0";
    [ObservableProperty] private string _creditLimitText = "0.00";
    [ObservableProperty] private string _leadTimeText = "0";
    [ObservableProperty] private string _notes = string.Empty;
    [ObservableProperty] private SupplierDto? _selectedSupplier;

    // Supplier Product Catalogue state
    [ObservableProperty] private string _catalogueSearchText = string.Empty;
    [ObservableProperty] private string? _selectedCatSupplierId;
    [ObservableProperty] private string? _selectedCatProductId;
    [ObservableProperty] private string _catSupplierSku = string.Empty;
    [ObservableProperty] private string _catMoqText = "1";
    [ObservableProperty] private string _catLeadTimeText = "0";
    [ObservableProperty] private string _catCurrencyCode = ActiveCurrencyContext.CurrencyCode;
    [ObservableProperty] private bool _catIsPreferred;
    [ObservableProperty] private string _catNotes = string.Empty;
    [ObservableProperty] private SupplierProductDto? _selectedSupplierProduct;

    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;

    public ObservableCollection<SupplierDto> Suppliers { get; } = [];
    public ObservableCollection<SupplierProductDto> SupplierProducts { get; } = [];
    public ObservableCollection<LookupOption> SupplierOptions { get; } = [];
    public ObservableCollection<LookupOption> ProductOptions { get; } = [];

    public SuppliersViewModel(CommerceService commerce, CatalogService catalog)
    {
        _commerce = commerce;
        _catalog = catalog;
    }

    public async Task EnsureLoadedAsync()
    {
        if (_initialized)
        {
            return;
        }
        _initialized = true;
        await RefreshAsync();
    }

    partial void OnSelectedSupplierChanged(SupplierDto? value)
    {
        if (value is not null)
        {
            _ = LoadSupplierProfileAsync(value.Id);
        }
    }

    partial void OnSelectedSupplierProductChanged(SupplierProductDto? value)
    {
        if (value is null)
        {
            return;
        }
        SelectedCatSupplierId = value.SupplierId;
        SelectedCatProductId = value.ProductId;
        CatSupplierSku = value.SupplierSku ?? string.Empty;
        CatMoqText = value.MoqDisplay;
        CatLeadTimeText = value.LeadTimeDays.ToString(System.Globalization.CultureInfo.InvariantCulture);
        CatCurrencyCode = value.CurrencyCode;
        CatIsPreferred = value.IsPreferred;
        CatNotes = value.Notes ?? string.Empty;
    }

    private async Task LoadSupplierProfileAsync(string supplierId)
    {
        var res = await _commerce.GetSupplierProfileAsync(supplierId);
        if (!res.IsSuccess || res.Data is not { } p)
        {
            return;
        }
        EditingSupplierId = p.Id;
        NewCode = p.SupplierCode ?? string.Empty;
        NewName = p.Name;
        LegalName = p.LegalName ?? string.Empty;
        NewContact = p.ContactName ?? string.Empty;
        NewPhone = p.Phone ?? string.Empty;
        Email = p.Email ?? string.Empty;
        Website = p.Website ?? string.Empty;
        TaxIdentifier = p.TaxIdentifier ?? string.Empty;
        BillingAddress = p.BillingAddress ?? string.Empty;
        ShippingAddress = p.ShippingAddress ?? string.Empty;
        City = p.City ?? string.Empty;
        StateProvince = p.State ?? string.Empty;
        Country = p.Country ?? string.Empty;
        PostalCode = p.PostalCode ?? string.Empty;
        CurrencyCode = p.CurrencyCode ?? ActiveCurrencyContext.CurrencyCode;
        PaymentTermsText = p.PaymentTermsDays.ToString(System.Globalization.CultureInfo.InvariantCulture);
        CreditLimitText = (p.CreditLimitMinor / 100.0m).ToString("F2", System.Globalization.CultureInfo.InvariantCulture);
        LeadTimeText = p.LeadTimeDays.ToString(System.Globalization.CultureInfo.InvariantCulture);
        Notes = p.Notes ?? string.Empty;
    }

    [RelayCommand]
    private void NewProfile()
    {
        EditingSupplierId = null;
        SelectedSupplier = null;
        NewCode = NewName = LegalName = NewContact = NewPhone = Email = Website = TaxIdentifier = string.Empty;
        BillingAddress = ShippingAddress = City = StateProvince = Country = PostalCode = Notes = string.Empty;
        CurrencyCode = ActiveCurrencyContext.CurrencyCode;
        PaymentTermsText = LeadTimeText = "0";
        CreditLimitText = "0.00";
        ErrorMessage = null;
        StatusMessage = "Ready to create a new supplier profile.";
    }

    [RelayCommand]
    private async Task RefreshAsync()
    {
        ErrorMessage = null;
        var res = await _commerce.ListSuppliersAsync(string.IsNullOrWhiteSpace(SearchText) ? null : SearchText);
        Suppliers.Clear();
        SupplierOptions.Clear();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        foreach (var s in res.Data)
        {
            Suppliers.Add(s);
            SupplierOptions.Add(new LookupOption(s.Id, s.Name));
        }
        SelectedCatSupplierId ??= SupplierOptions.FirstOrDefault()?.Id;

        var prodRes = await _catalog.ListProductsAsync(null, null, null, "active", "name", "asc", 1, 200);
        ProductOptions.Clear();
        if (prodRes.IsSuccess && prodRes.Data is not null)
        {
            foreach (var p in prodRes.Data.Items)
            {
                ProductOptions.Add(new LookupOption(p.Id, $"{p.Sku} — {p.Name}"));
            }
            SelectedCatProductId ??= ProductOptions.FirstOrDefault()?.Id;
        }

        await RefreshCatalogueAsync();
    }

    [RelayCommand]
    private async Task RefreshCatalogueAsync()
    {
        var catRes = await _commerce.ListSupplierProductsAsync(
            null,
            string.IsNullOrWhiteSpace(CatalogueSearchText) ? null : CatalogueSearchText);
        SupplierProducts.Clear();
        if (catRes.IsSuccess && catRes.Data is not null)
        {
            foreach (var row in catRes.Data)
            {
                SupplierProducts.Add(row);
            }
        }
    }

    [RelayCommand]
    private async Task AddSupplierAsync()
    {
        ErrorMessage = null;
        StatusMessage = null;
        if (!long.TryParse(PaymentTermsText, out var terms) || terms < 0 ||
            !decimal.TryParse(CreditLimitText, out var credit) || credit < 0 ||
            !long.TryParse(LeadTimeText, out var lead) || lead < 0)
        {
            ErrorMessage = "Payment terms, credit limit, and lead time must be valid non-negative numbers.";
            return;
        }
        var creditMinor = (long)Math.Round(credit * 100m);
        if (EditingSupplierId is null)
        {
            var res = await _commerce.CreateSupplierProfileAsync(new
            {
                op = "create_supplier_profile",
                supplier_code = string.IsNullOrWhiteSpace(NewCode) ? null : NewCode.Trim(),
                name = NewName,
                legal_name = NullIfEmpty(LegalName),
                contact_name = NullIfEmpty(NewContact),
                phone = NullIfEmpty(NewPhone),
                email = NullIfEmpty(Email),
                website = NullIfEmpty(Website),
                tax_identifier = NullIfEmpty(TaxIdentifier),
                billing_address = NullIfEmpty(BillingAddress),
                shipping_address = NullIfEmpty(ShippingAddress),
                city = NullIfEmpty(City),
                state = NullIfEmpty(StateProvince),
                country = NullIfEmpty(Country),
                postal_code = NullIfEmpty(PostalCode),
                payment_terms_days = terms,
                currency_code = NullIfEmpty(CurrencyCode),
                credit_limit_minor = creditMinor,
                lead_time_days = lead,
                notes = NullIfEmpty(Notes)
            });
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message;
                return;
            }
            StatusMessage = $"Supplier '{res.Data?.Name}' created.";
        }
        else
        {
            var res = await _commerce.UpdateSupplierProfileAsync(new
            {
                op = "update_supplier_profile",
                supplier_id = EditingSupplierId,
                supplier_code = string.IsNullOrWhiteSpace(NewCode) ? null : NewCode.Trim(),
                name = NewName,
                legal_name = NullIfEmpty(LegalName),
                contact_name = NullIfEmpty(NewContact),
                phone = NullIfEmpty(NewPhone),
                email = NullIfEmpty(Email),
                website = NullIfEmpty(Website),
                tax_identifier = NullIfEmpty(TaxIdentifier),
                billing_address = NullIfEmpty(BillingAddress),
                shipping_address = NullIfEmpty(ShippingAddress),
                city = NullIfEmpty(City),
                state = NullIfEmpty(StateProvince),
                country = NullIfEmpty(Country),
                postal_code = NullIfEmpty(PostalCode),
                payment_terms_days = terms,
                currency_code = NullIfEmpty(CurrencyCode),
                credit_limit_minor = creditMinor,
                lead_time_days = lead,
                notes = NullIfEmpty(Notes)
            });
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message;
                return;
            }
            StatusMessage = $"Supplier '{res.Data?.Name}' updated.";
        }
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task AddSupplierProductAsync()
    {
        ErrorMessage = null;
        StatusMessage = null;
        if (string.IsNullOrWhiteSpace(SelectedCatSupplierId) || string.IsNullOrWhiteSpace(SelectedCatProductId))
        {
            ErrorMessage = "Select both a supplier and a product.";
            return;
        }
        if (!decimal.TryParse(CatMoqText, out var moq) || moq <= 0 ||
            !long.TryParse(CatLeadTimeText, out var lead) || lead < 0)
        {
            ErrorMessage = "Enter a positive MOQ and non-negative lead time.";
            return;
        }
        var res = await _commerce.CreateSupplierProductAsync(
            SelectedCatSupplierId,
            SelectedCatProductId,
            NullIfEmpty(CatSupplierSku),
            (long)Math.Round(moq * 10_000m),
            lead,
            string.IsNullOrWhiteSpace(CatCurrencyCode) ? ActiveCurrencyContext.CurrencyCode : CatCurrencyCode.Trim(),
            CatIsPreferred,
            NullIfEmpty(CatNotes));
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = "Supplier-product mapping added (last price seeded from actual completed GRNs).";
        await RefreshCatalogueAsync();
    }

    [RelayCommand]
    private async Task UpdateSupplierProductAsync()
    {
        if (SelectedSupplierProduct is null)
        {
            return;
        }
        ErrorMessage = null;
        StatusMessage = null;
        if (!decimal.TryParse(CatMoqText, out var moq) || moq <= 0 ||
            !long.TryParse(CatLeadTimeText, out var lead) || lead < 0)
        {
            ErrorMessage = "Enter a positive MOQ and non-negative lead time.";
            return;
        }
        var res = await _commerce.UpdateSupplierProductAsync(
            SelectedSupplierProduct.Id,
            SelectedSupplierProduct.SupplierId,
            SelectedSupplierProduct.ProductId,
            NullIfEmpty(CatSupplierSku),
            (long)Math.Round(moq * 10_000m),
            lead,
            string.IsNullOrWhiteSpace(CatCurrencyCode) ? ActiveCurrencyContext.CurrencyCode : CatCurrencyCode.Trim(),
            CatIsPreferred,
            NullIfEmpty(CatNotes));
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = "Supplier-product mapping updated (GRN price history preserved).";
        await RefreshCatalogueAsync();
    }

    [RelayCommand]
    private async Task DeleteSupplierProductAsync()
    {
        if (SelectedSupplierProduct is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.DeleteSupplierProductAsync(SelectedSupplierProduct.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = "Supplier-product mapping removed (historical PO/GRN/FIFO records preserved).";
        await RefreshCatalogueAsync();
    }

    private static string? NullIfEmpty(string? s) => string.IsNullOrWhiteSpace(s) ? null : s.Trim();

    [RelayCommand]
    private async Task ResetSearchAsync()
    {
        SearchText = string.Empty;
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task ResetCatalogueSearchAsync()
    {
        CatalogueSearchText = string.Empty;
        await RefreshCatalogueAsync();
    }

    [RelayCommand]
    private async Task ArchiveSelectedAsync()
    {
        if (SelectedSupplier is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.ArchiveSupplierAsync(SelectedSupplier.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = "Supplier archived.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task ActivateSelectedAsync()
    {
        if (SelectedSupplier is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.SetSupplierActiveAsync(SelectedSupplier.Id, true);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Activated supplier '{SelectedSupplier.Name}'.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task DeactivateSelectedAsync()
    {
        if (SelectedSupplier is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.SetSupplierActiveAsync(SelectedSupplier.Id, false);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Deactivated supplier '{SelectedSupplier.Name}'. Historical records preserved.";
        await RefreshAsync();
    }
}

public sealed partial class CustomersViewModel : ObservableObject
{
    private readonly CommerceService _commerce;
    private bool _initialized;

    [ObservableProperty] private string _searchText = string.Empty;
    [ObservableProperty] private string _newCode = string.Empty;
    [ObservableProperty] private string _newName = string.Empty;
    [ObservableProperty] private string _newPhone = string.Empty;
    [ObservableProperty] private string _newType = "INDIVIDUAL";
    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;

    // Batch 07 CRM extended profile & dashboard state (strictly additive)
    [ObservableProperty] private string? _editingCustomerId;
    [ObservableProperty] private CustomerDto? _selectedCustomer;
    [ObservableProperty] private CustomerDashboardDto? _dashboard;
    [ObservableProperty] private string _email = string.Empty;
    [ObservableProperty] private string _taxIdentifier = string.Empty;
    [ObservableProperty] private string _creditLimitText = "0.00";
    [ObservableProperty] private string? _selectedGroupId;
    [ObservableProperty] private string _companyName = string.Empty;
    [ObservableProperty] private string _contactPerson = string.Empty;
    [ObservableProperty] private string _billingAddress = string.Empty;
    [ObservableProperty] private string _shippingAddress = string.Empty;
    [ObservableProperty] private string _paymentTermsText = "0";
    [ObservableProperty] private string _preferredCurrency = ActiveCurrencyContext.CurrencyCode;
    [ObservableProperty] private string _discountPercentText = "0";
    [ObservableProperty] private string _notes = string.Empty;

    // Customer Groups state
    [ObservableProperty] private string _newGroupName = string.Empty;
    [ObservableProperty] private string _newGroupDescription = string.Empty;
    [ObservableProperty] private string _newGroupDiscountText = "0";
    [ObservableProperty] private CustomerGroupDto? _selectedGroup;

    // CRM Activities state
    [ObservableProperty] private string? _activityCustomerId;
    [ObservableProperty] private string _activityType = "FOLLOW_UP";
    [ObservableProperty] private string _activityPriority = "MEDIUM";
    [ObservableProperty] private string _activitySubject = string.Empty;
    [ObservableProperty] private string _activityDescription = string.Empty;
    [ObservableProperty] private string _activityStatusFilter = "ALL";
    [ObservableProperty] private CrmActivityDto? _selectedActivity;

    // Batch 07 Gap Closure: Customer SKU Pricing Matrix state
    [ObservableProperty] private string? _priceCustomerId;
    [ObservableProperty] private string? _priceProductId;
    [ObservableProperty] private string _pricingType = "FIXED_PRICE";
    [ObservableProperty] private string _priceFixedText = "0.00";
    [ObservableProperty] private string _priceDiscountText = "0";
    [ObservableProperty] private CustomerSkuPriceDto? _selectedSkuPrice;

    public ObservableCollection<CustomerDto> Customers { get; } = [];
    public ObservableCollection<CustomerGroupDto> CustomerGroups { get; } = [];
    public ObservableCollection<CustomerTransactionDto> CustomerTransactions { get; } = [];
    public ObservableCollection<CustomerReceivableDto> CustomerReceivables { get; } = [];
    public ObservableCollection<CrmActivityDto> CrmActivities { get; } = [];
    public ObservableCollection<CustomerSkuPriceDto> SkuPrices { get; } = [];
    public ObservableCollection<LookupOption> CustomerOptions { get; } = [];
    public ObservableCollection<LookupOption> ProductOptions { get; } = [];

    public IReadOnlyList<string> CustomerTypes { get; } = ["INDIVIDUAL", "BUSINESS"];
    public IReadOnlyList<string> PricingTypes { get; } = ["FIXED_PRICE", "DISCOUNT_PERCENT"];
    public IReadOnlyList<string> ActivityTypes { get; } = ["NOTE", "CALL", "MEETING", "TASK", "FOLLOW_UP"];
    public IReadOnlyList<string> ActivityPriorities { get; } = ["LOW", "MEDIUM", "HIGH"];
    public IReadOnlyList<string> ActivityStatusFilters { get; } = ["ALL", "OPEN", "COMPLETED", "CANCELLED"];

    public CustomersViewModel(CommerceService commerce) => _commerce = commerce;

    public async Task EnsureLoadedAsync()
    {
        if (_initialized)
        {
            return;
        }
        _initialized = true;
        await RefreshAsync();
    }

    partial void OnSelectedCustomerChanged(CustomerDto? value)
    {
        CustomerTransactions.Clear();
        if (value is null)
        {
            return;
        }
        ActivityCustomerId = value.Id;
        _ = LoadCustomerDetailAsync(value.Id);
    }

    partial void OnActivityStatusFilterChanged(string value) => _ = RefreshActivitiesAsync();

    private async Task LoadCustomerDetailAsync(string customerId)
    {
        var pRes = await _commerce.GetCustomerProfileAsync(customerId);
        if (pRes.IsSuccess && pRes.Data is { } p)
        {
            EditingCustomerId = p.Id;
            NewCode = p.CustomerCode ?? string.Empty;
            NewType = p.CustomerType;
            NewName = p.Name;
            NewPhone = p.Phone ?? string.Empty;
            Email = p.Email ?? string.Empty;
            TaxIdentifier = p.TaxIdentifier ?? string.Empty;
            CreditLimitText = (p.CreditLimitMinor / 100.0m).ToString("F2", System.Globalization.CultureInfo.InvariantCulture);
            SelectedGroupId = p.GroupId;
            CompanyName = p.CompanyName ?? string.Empty;
            ContactPerson = p.ContactPerson ?? string.Empty;
            BillingAddress = p.BillingAddress ?? string.Empty;
            ShippingAddress = p.ShippingAddress ?? string.Empty;
            PaymentTermsText = p.PaymentTermsDays.ToString(System.Globalization.CultureInfo.InvariantCulture);
            PreferredCurrency = p.PreferredCurrency ?? ActiveCurrencyContext.CurrencyCode;
            DiscountPercentText = (p.DefaultDiscountBps / 100.0m).ToString("0.##", System.Globalization.CultureInfo.InvariantCulture);
            Notes = p.Notes ?? string.Empty;
        }

        var txRes = await _commerce.ListCustomerTransactionsAsync(customerId);
        CustomerTransactions.Clear();
        if (txRes.IsSuccess && txRes.Data is not null)
        {
            foreach (var tx in txRes.Data)
            {
                CustomerTransactions.Add(tx);
            }
        }
    }

    [RelayCommand]
    private void NewProfile()
    {
        EditingCustomerId = null;
        SelectedCustomer = null;
        NewCode = NewName = NewPhone = Email = TaxIdentifier = string.Empty;
        CompanyName = ContactPerson = BillingAddress = ShippingAddress = Notes = string.Empty;
        NewType = "INDIVIDUAL";
        CreditLimitText = "0.00";
        PaymentTermsText = "0";
        DiscountPercentText = "0";
        PreferredCurrency = ActiveCurrencyContext.CurrencyCode;
        SelectedGroupId = null;
        ErrorMessage = null;
        StatusMessage = "Ready to create a new customer.";
    }

    [RelayCommand]
    private async Task ResetSearchAsync()
    {
        SearchText = string.Empty;
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task RefreshAsync()
    {
        ErrorMessage = null;
        var res = await _commerce.ListCustomersAsync(string.IsNullOrWhiteSpace(SearchText) ? null : SearchText);
        Customers.Clear();
        CustomerOptions.Clear();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        foreach (var c in res.Data)
        {
            Customers.Add(c);
            CustomerOptions.Add(new LookupOption(c.Id, c.Name));
        }
        ActivityCustomerId ??= CustomerOptions.FirstOrDefault()?.Id;
        PriceCustomerId ??= CustomerOptions.FirstOrDefault()?.Id;

        var prodRes = await _commerce.ListActiveProductsPageAsync();
        ProductOptions.Clear();
        if (prodRes.IsSuccess && prodRes.Data is not null)
        {
            foreach (var p in prodRes.Data.Items)
            {
                ProductOptions.Add(new LookupOption(p.Id, $"{p.Sku} — {p.Name}"));
            }
            PriceProductId ??= ProductOptions.FirstOrDefault()?.Id;
        }

        var priceRes = await _commerce.ListCustomerSkuPricesAsync(null, true);
        SkuPrices.Clear();
        if (priceRes.IsSuccess && priceRes.Data is not null)
        {
            foreach (var sp in priceRes.Data)
            {
                SkuPrices.Add(sp);
            }
        }

        var dashRes = await _commerce.GetCustomerDashboardSummaryAsync();
        if (dashRes.IsSuccess && dashRes.Data is not null)
        {
            Dashboard = dashRes.Data;
        }

        var grpRes = await _commerce.ListCustomerGroupsAsync();
        CustomerGroups.Clear();
        if (grpRes.IsSuccess && grpRes.Data is not null)
        {
            foreach (var g in grpRes.Data)
            {
                CustomerGroups.Add(g);
            }
        }

        var recRes = await _commerce.ListCustomerReceivablesAsync();
        CustomerReceivables.Clear();
        if (recRes.IsSuccess && recRes.Data is not null)
        {
            foreach (var r in recRes.Data)
            {
                CustomerReceivables.Add(r);
            }
        }

        await RefreshActivitiesAsync();
    }

    [RelayCommand]
    private async Task RefreshActivitiesAsync()
    {
        var filter = ActivityStatusFilter == "ALL" ? null : ActivityStatusFilter;
        var res = await _commerce.ListCrmActivitiesAsync(null, filter);
        CrmActivities.Clear();
        if (res.IsSuccess && res.Data is not null)
        {
            foreach (var a in res.Data)
            {
                CrmActivities.Add(a);
            }
        }
    }

    [RelayCommand]
    private async Task AddCustomerAsync()
    {
        ErrorMessage = null;
        StatusMessage = null;
        if (!decimal.TryParse(CreditLimitText, out var credit) || credit < 0 ||
            !long.TryParse(PaymentTermsText, out var terms) || terms < 0 ||
            !decimal.TryParse(DiscountPercentText, out var disc) || disc < 0 || disc > 100)
        {
            ErrorMessage = "Enter valid non-negative credit limit, payment terms, and discount (0–100%).";
            return;
        }
        var creditMinor = (long)Math.Round(credit * 100m);
        var discBps = (long)Math.Round(disc * 100m);

        if (EditingCustomerId is null)
        {
            var res = await _commerce.CreateCustomerAsync(
                string.IsNullOrWhiteSpace(NewCode) ? null : NewCode.Trim(),
                NewType,
                NewName,
                NullIfEmpty(NewPhone),
                NullIfEmpty(Email),
                creditMinor);
            if (!res.IsSuccess || res.Data is null)
            {
                ErrorMessage = res.Error?.Message;
                return;
            }
            await _commerce.UpdateCustomerProfileAsync(new
            {
                op = "update_customer_profile",
                customer_id = res.Data.Id,
                customer_code = NullIfEmpty(NewCode),
                customer_type = NewType,
                name = NewName.Trim(),
                phone = NullIfEmpty(NewPhone),
                email = NullIfEmpty(Email),
                tax_identifier = NullIfEmpty(TaxIdentifier),
                credit_limit_minor = creditMinor,
                group_id = SelectedGroupId,
                company_name = NullIfEmpty(CompanyName),
                contact_person = NullIfEmpty(ContactPerson),
                billing_address = NullIfEmpty(BillingAddress),
                shipping_address = NullIfEmpty(ShippingAddress),
                payment_terms_days = terms,
                preferred_currency = NullIfEmpty(PreferredCurrency),
                default_discount_bps = discBps,
                notes = NullIfEmpty(Notes)
            });
            StatusMessage = $"Customer '{res.Data.Name}' created.";
            NewProfile();
        }
        else
        {
            var res = await _commerce.UpdateCustomerProfileAsync(new
            {
                op = "update_customer_profile",
                customer_id = EditingCustomerId,
                customer_code = NullIfEmpty(NewCode),
                customer_type = NewType,
                name = NewName.Trim(),
                phone = NullIfEmpty(NewPhone),
                email = NullIfEmpty(Email),
                tax_identifier = NullIfEmpty(TaxIdentifier),
                credit_limit_minor = creditMinor,
                group_id = SelectedGroupId,
                company_name = NullIfEmpty(CompanyName),
                contact_person = NullIfEmpty(ContactPerson),
                billing_address = NullIfEmpty(BillingAddress),
                shipping_address = NullIfEmpty(ShippingAddress),
                payment_terms_days = terms,
                preferred_currency = NullIfEmpty(PreferredCurrency),
                default_discount_bps = discBps,
                notes = NullIfEmpty(Notes)
            });
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message;
                return;
            }
            StatusMessage = $"Customer '{res.Data?.Name}' updated.";
        }
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task ArchiveSelectedAsync()
    {
        if (SelectedCustomer is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.ArchiveCustomerAsync(SelectedCustomer.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Archived '{SelectedCustomer.Name}' (historical records preserved).";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task RestoreSelectedAsync()
    {
        if (SelectedCustomer is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.RestoreCustomerAsync(SelectedCustomer.Id);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Restored '{SelectedCustomer.Name}'.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task CreateGroupAsync()
    {
        ErrorMessage = null;
        if (!decimal.TryParse(NewGroupDiscountText, out var disc) || disc < 0 || disc > 100)
        {
            ErrorMessage = "Group discount must be between 0 and 100%.";
            return;
        }
        var res = await _commerce.CreateCustomerGroupAsync(
            NewGroupName,
            NullIfEmpty(NewGroupDescription),
            (long)Math.Round(disc * 100m));
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        NewGroupName = NewGroupDescription = string.Empty;
        NewGroupDiscountText = "0";
        StatusMessage = $"Created customer group '{res.Data.Name}'.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task CreateActivityAsync()
    {
        ErrorMessage = null;
        if (string.IsNullOrWhiteSpace(ActivityCustomerId))
        {
            ErrorMessage = "Select a customer for this CRM activity.";
            return;
        }
        var res = await _commerce.CreateCrmActivityAsync(
            ActivityCustomerId,
            ActivityType,
            ActivitySubject,
            NullIfEmpty(ActivityDescription),
            null,
            ActivityPriority);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        ActivitySubject = ActivityDescription = string.Empty;
        StatusMessage = "CRM activity recorded.";
        await RefreshAsync();
    }

    [RelayCommand]
    private Task CompleteActivityAsync() => ChangeActivityStatusAsync("COMPLETED");

    [RelayCommand]
    private Task CancelActivityAsync() => ChangeActivityStatusAsync("CANCELLED");

    [RelayCommand]
    private async Task CreateSkuPriceAsync()
    {
        ErrorMessage = null;
        StatusMessage = null;
        if (string.IsNullOrWhiteSpace(PriceCustomerId) || string.IsNullOrWhiteSpace(PriceProductId))
        {
            ErrorMessage = "Select both a customer and a product/SKU.";
            return;
        }
        long? fixedMinor = null;
        long discBps = 0;
        if (PricingType == "FIXED_PRICE")
        {
            if (!decimal.TryParse(PriceFixedText, out var fp) || fp < 0)
            {
                ErrorMessage = "Enter a valid non-negative fixed override price.";
                return;
            }
            fixedMinor = (long)Math.Round(fp * 100m);
        }
        else
        {
            if (!decimal.TryParse(PriceDiscountText, out var dp) || dp < 0 || dp > 100)
            {
                ErrorMessage = "Discount percentage must be between 0 and 100%.";
                return;
            }
            discBps = (long)Math.Round(dp * 100m);
        }

        var res = await _commerce.CreateCustomerSkuPriceAsync(
            PriceCustomerId,
            PriceProductId,
            PricingType,
            fixedMinor,
            discBps,
            ActiveCurrencyContext.CurrencyCode);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Saved pricing rule for {res.Data?.Sku} ({res.Data?.CustomerName}).";
        await RefreshAsync();
    }

    [RelayCommand]
    private Task DeactivateSkuPriceAsync() => SetSkuPriceActiveAsync(false);

    [RelayCommand]
    private Task ActivateSkuPriceAsync() => SetSkuPriceActiveAsync(true);

    private async Task SetSkuPriceActiveAsync(bool isActive)
    {
        if (SelectedSkuPrice is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.SetCustomerSkuPriceActiveAsync(SelectedSkuPrice.Id, isActive);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Pricing rule {(isActive ? "activated" : "deactivated")}.";
        await RefreshAsync();
    }

    private async Task ChangeActivityStatusAsync(string status)
    {
        if (SelectedActivity is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.UpdateCrmActivityStatusAsync(SelectedActivity.Id, status);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Activity marked {status}.";
        await RefreshAsync();
    }

    public async Task ExportReceivablesCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("Code,Customer,Group,Invoices,Invoiced,Paid,Outstanding,Credit Limit,Available,Utilization,Status");
            foreach (var r in CustomerReceivables)
            {
                sb.AppendLine(System.Globalization.CultureInfo.InvariantCulture,
                    $"{CsvEsc(r.CodeDisplay)},{CsvEsc(r.CustomerName)},{CsvEsc(r.GroupDisplay)},{r.InvoiceCount},{CsvEsc(r.FormattedInvoiced)},{CsvEsc(r.FormattedPaid)},{CsvEsc(r.FormattedOutstanding)},{CsvEsc(r.FormattedLimit)},{CsvEsc(r.FormattedAvailable)},{CsvEsc(r.UtilizationDisplay)},{r.CreditStatus}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {CustomerReceivables.Count} customer receivable row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            ErrorMessage = $"CSV export failed: {ex.Message}";
        }
    }

    private static string? NullIfEmpty(string? s) => string.IsNullOrWhiteSpace(s) ? null : s.Trim();

    private static string CsvEsc(string value)
    {
        if (value.Contains(',') || value.Contains('"') || value.Contains('\n') || value.Contains('\r'))
        {
            return $"\"{value.Replace("\"", "\"\"")}\"";
        }
        return value;
    }
}

public sealed partial class PurchasesViewModel : ObservableObject
{
    private readonly CommerceService _commerce;
    private readonly CatalogService _catalog;
    private readonly BusinessConfigService _businessConfig;
    private bool _initialized;

    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;
    [ObservableProperty] private string? _selectedSupplierId;
    [ObservableProperty] private string? _selectedProductId;
    [ObservableProperty] private string? _selectedTaxProfileId = "";
    [ObservableProperty] private string _taxBreakdownPreview = string.Empty;
    [ObservableProperty] private bool _isManualTaxEditable = true;
    [ObservableProperty] private string _orderQtyText = "1";
    [ObservableProperty] private string _unitCostText = "0.00";
    [ObservableProperty] private string _discountPercentText = "0";
    [ObservableProperty] private string _taxPercentText = "0";

    partial void OnSelectedTaxProfileIdChanged(string? value)
    {
        var profile = TaxProfiles.FirstOrDefault(p => p.Id == (value ?? "") && !string.IsNullOrEmpty(p.Id));
        IsManualTaxEditable = profile is null;
        if (profile is not null)
        {
            TaxPercentText = (profile.TotalRateBps / 100.0m).ToString("0.##", System.Globalization.CultureInfo.InvariantCulture);
        }
        _ = UpdateTaxPreviewAsync();
    }

    partial void OnOrderQtyTextChanged(string value) => _ = UpdateTaxPreviewAsync();
    partial void OnUnitCostTextChanged(string value) => _ = UpdateTaxPreviewAsync();
    partial void OnDiscountPercentTextChanged(string value) => _ = UpdateTaxPreviewAsync();

    private async Task UpdateTaxPreviewAsync()
    {
        var profile = TaxProfiles.FirstOrDefault(p => p.Id == (SelectedTaxProfileId ?? "") && !string.IsNullOrEmpty(p.Id));
        if (profile is null)
        {
            TaxBreakdownPreview = string.Empty;
            return;
        }
        if (!decimal.TryParse(OrderQtyText, out var qty) || qty <= 0 ||
            !decimal.TryParse(UnitCostText, out var cost) || cost < 0 ||
            !decimal.TryParse(DiscountPercentText, out var discount) || discount < 0 || discount > 100)
        {
            TaxBreakdownPreview = $"{profile.SummaryDisplay} ({profile.PricingModeDisplay})";
            return;
        }
        var qtyScaled = (long)Math.Round(qty * 10_000m);
        var unitMinor = (long)Math.Round(cost * 100m);
        var discBps = (long)Math.Round(discount * 100m);
        var grossMinor = (long)(((Int128)qtyScaled * unitMinor + 5_000) / 10_000);
        var discMinor = (long)(((Int128)grossMinor * discBps + 5_000) / 10_000);
        var netMinor = Math.Max(0, grossMinor - discMinor);

        var res = await _businessConfig.CalculateTaxPreviewAsync(profile.Id, netMinor, ActiveCurrencyContext.CurrencyCode);
        if (!res.IsSuccess || res.Data is null)
        {
            TaxBreakdownPreview = $"{profile.SummaryDisplay} ({profile.PricingModeDisplay})";
            return;
        }
        var calc = res.Data;
        if (calc.IsExempt)
        {
            TaxBreakdownPreview = $"Exempt (0%) — Net: {ActiveCurrencyContext.FormatMinor(calc.TaxableMinor)}";
            return;
        }
        var parts = calc.Components.Select(c =>
            $"{c.Code} {c.RateBps / 100.0m:0.##}%: {ActiveCurrencyContext.FormatMinor(c.TaxMinor)}");
        var mode = calc.IsInclusive ? "Inclusive" : "Exclusive";
        TaxBreakdownPreview = $"{string.Join(" + ", parts)} = {ActiveCurrencyContext.FormatMinor(calc.TotalTaxMinor)} ({mode}) | Total: {ActiveCurrencyContext.FormatMinor(calc.TotalMinor)}";
    }
    [ObservableProperty] private PurchaseOrderDto? _selectedOrder;
    [ObservableProperty] private string _reqQtyText = "1";
    [ObservableProperty] private string _reqJustification = string.Empty;
    [ObservableProperty] private RequisitionDto? _selectedRequisition;
    [ObservableProperty] private GrnItemDto? _selectedGrnItem;
    [ObservableProperty] private string _returnQtyText = "1";
    [ObservableProperty] private string _returnReason = string.Empty;
    public ObservableCollection<LookupOption> EligiblePurchaseReturnInvoices { get; } = [];
    [ObservableProperty] private string? _selectedPurchaseReturnInvoiceId;
    public ObservableCollection<LookupOption> PurchaseOrderOptions { get; } = [];
    [ObservableProperty] private string? _selectedInvoicePoId;
    [ObservableProperty] private string _supInvNo = string.Empty;
    [ObservableProperty] private string _supInvTotalText = "0.00";

    // Batch 06 search/filter & summary KPIs (strictly additive)
    [ObservableProperty] private string _poSearchText = string.Empty;
    [ObservableProperty] private string _grnSearchText = string.Empty;
    [ObservableProperty] private string _pinvoiceSearchText = string.Empty;
    [ObservableProperty] private int _totalOrdersCount;
    [ObservableProperty] private int _pendingOrdersCount;
    [ObservableProperty] private string _totalPoValueDisplay = "0.00";
    [ObservableProperty] private string _outstandingInvDisplay = "0.00";
    [ObservableProperty] private string _unallocatedCreditDisplay = "0.00";
    [ObservableProperty] private string _netPayableDisplay = "0.00";

    private readonly List<PurchaseOrderDto> _allOrders = [];
    private readonly List<GrnItemDto> _allGrnItems = [];
    private readonly List<PurchaseInvoiceDto> _allPurchaseInvoices = [];

    partial void OnPoSearchTextChanged(string value) => ApplyPoFilter();
    partial void OnGrnSearchTextChanged(string value) => ApplyGrnFilter();
    partial void OnPinvoiceSearchTextChanged(string value) => ApplyPinvoiceFilter();

    private void ApplyPoFilter()
    {
        var q = PoSearchText.Trim();
        Orders.Clear();
        foreach (var po in _allOrders)
        {
            if (q.Length == 0 ||
                po.DocNumber.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                po.SupplierName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                po.Status.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                Orders.Add(po);
            }
        }
    }

    private void ApplyGrnFilter()
    {
        var q = GrnSearchText.Trim();
        GrnItems.Clear();
        foreach (var g in _allGrnItems)
        {
            if (q.Length == 0 ||
                g.GrnNumber.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                g.ProductName.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                GrnItems.Add(g);
            }
        }
    }

    private void ApplyPinvoiceFilter()
    {
        var q = PinvoiceSearchText.Trim();
        PurchaseInvoices.Clear();
        foreach (var p in _allPurchaseInvoices)
        {
            if (q.Length == 0 ||
                p.DocNumber.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                p.SupplierInvoiceNo.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                p.SupplierName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                p.MatchStatus.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                PurchaseInvoices.Add(p);
            }
        }
    }

    [RelayCommand]
    private void ResetPoSearch()
    {
        PoSearchText = string.Empty;
        ApplyPoFilter();
    }

    [RelayCommand]
    private void ResetGrnSearch()
    {
        GrnSearchText = string.Empty;
        ApplyGrnFilter();
    }

    [RelayCommand]
    private void ResetPinvoiceSearch()
    {
        PinvoiceSearchText = string.Empty;
        ApplyPinvoiceFilter();
    }

    public ObservableCollection<PurchaseOrderDto> Orders { get; } = [];
    public ObservableCollection<RequisitionDto> Requisitions { get; } = [];
    public ObservableCollection<GrnItemDto> GrnItems { get; } = [];
    public ObservableCollection<PurchaseInvoiceDto> PurchaseInvoices { get; } = [];
    public ObservableCollection<LookupOption> SupplierOptions { get; } = [];
    public ObservableCollection<LookupOption> ProductOptions { get; } = [];
    public ObservableCollection<TaxProfileDto> TaxProfiles { get; } = [];

    // Batch 06 Gap Closure: Supplier Payments, Allocations & Payables
    [ObservableProperty] private string? _paySupplierId;
    [ObservableProperty] private string _payAmountText = "0.00";
    [ObservableProperty] private string _payMethod = "BANK_TRANSFER";
    [ObservableProperty] private string _payReferenceText = string.Empty;
    [ObservableProperty] private string _payNotesText = string.Empty;
    [ObservableProperty] private string? _payInvoiceId;
    [ObservableProperty] private string _payAllocationAmountText = "0.00";
    [ObservableProperty] private string _reverseReasonText = string.Empty;
    [ObservableProperty] private string _paySearchText = string.Empty;
    [ObservableProperty] private SupplierPaymentDto? _selectedSupplierPayment;

    public ObservableCollection<SupplierPaymentDto> SupplierPayments { get; } = [];
    public ObservableCollection<SupplierPaymentAllocationDto> SelectedPaymentAllocations { get; } = [];
    public ObservableCollection<SupplierPayableDto> SupplierPayables { get; } = [];
    public IReadOnlyList<string> SupplierPaymentMethods { get; } = ["CASH", "BANK_TRANSFER", "CARD", "UPI", "CHEQUE", "OTHER"];
    private readonly List<SupplierPaymentDto> _allSupplierPayments = [];

    partial void OnPaySearchTextChanged(string value) => ApplyPayFilter();

    private void ApplyPayFilter()
    {
        var q = PaySearchText.Trim();
        SupplierPayments.Clear();
        foreach (var p in _allSupplierPayments)
        {
            if (q.Length == 0 ||
                p.DocNumber.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                p.SupplierName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                p.Method.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                p.Status.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                (p.ReferenceNo?.Contains(q, StringComparison.OrdinalIgnoreCase) == true))
            {
                SupplierPayments.Add(p);
            }
        }
    }

    [RelayCommand]
    private void ResetPaySearch()
    {
        PaySearchText = string.Empty;
        ApplyPayFilter();
    }

    partial void OnSelectedSupplierPaymentChanged(SupplierPaymentDto? value)
    {
        SelectedPaymentAllocations.Clear();
        if (value is null)
        {
            return;
        }
        PayAllocationAmountText = (value.UnallocatedMinor / 100.0m).ToString("F2", System.Globalization.CultureInfo.InvariantCulture);
        _ = LoadPaymentAllocationsAsync(value.Id);
    }

    private async Task LoadPaymentAllocationsAsync(string paymentId)
    {
        var res = await _commerce.ListSupplierPaymentAllocationsAsync(paymentId);
        SelectedPaymentAllocations.Clear();
        if (res.IsSuccess && res.Data is not null)
        {
            foreach (var a in res.Data)
            {
                SelectedPaymentAllocations.Add(a);
            }
        }
    }

    public Task<CoreResult<List<PoItemDto>>> LoadPoItemsAsync(string poId) =>
        _commerce.ListPoItemsAsync(poId);

    public Task<CoreResult<List<WarehouseDto>>> LoadWarehousesAsync() =>
        _commerce.ListWarehousesAsync();

    public async Task<CoreResult<long>> SaveDraftPoLinesAsync(string poId, IReadOnlyList<PoLineEditDto> lines)
    {
        var res = await _commerce.UpdateDraftPurchaseOrderAsync(poId, 0, null, lines);
        if (res.IsSuccess)
        {
            StatusMessage = $"Updated PO lines (New total: {ActiveCurrencyContext.FormatMinor(res.Data)}).";
            await RefreshAsync();
        }
        else
        {
            ErrorMessage = res.Error?.Message ?? "Failed to update PO lines.";
        }
        return res;
    }

    public async Task<bool> ReceivePartialGrnAsync(
        string poId,
        string warehouseId,
        string? deliveryRef,
        IReadOnlyList<(string PoItemId, string ProductId, long AcceptedScaled, long RejectedScaled, long UnitCostMinor)> lines)
    {
        ErrorMessage = null;
        StatusMessage = null;
        var lastGrn = string.Empty;
        foreach (var l in lines)
        {
            var res = await _commerce.ReceivePoGoodsToWarehouseAsync(
                poId,
                l.PoItemId,
                warehouseId,
                l.ProductId,
                l.AcceptedScaled,
                l.RejectedScaled,
                l.UnitCostMinor,
                deliveryRef,
                Guid.NewGuid().ToString("N"));
            if (!res.IsSuccess)
            {
                ErrorMessage = res.Error?.Message ?? "Partial GRN failed.";
                await RefreshAsync();
                return false;
            }
            lastGrn = res.Data ?? lastGrn;
        }
        StatusMessage = $"Received {lines.Count} line(s) ({lastGrn}); warehouse stock & FIFO layers updated.";
        await RefreshAsync();
        return true;
    }

    [RelayCommand]
    private async Task RecordSupplierPaymentAsync()
    {
        ErrorMessage = null;
        StatusMessage = null;
        if (string.IsNullOrWhiteSpace(PaySupplierId))
        {
            ErrorMessage = "Select a supplier for this payment.";
            return;
        }
        if (!decimal.TryParse(PayAmountText, out var amt) || amt <= 0)
        {
            ErrorMessage = "Enter a valid positive payment amount.";
            return;
        }
        var amountMinor = (long)Math.Round(amt * 100m);
        var allocs = new List<SupplierAllocationInputDto>();
        if (!string.IsNullOrWhiteSpace(PayInvoiceId))
        {
            allocs.Add(new SupplierAllocationInputDto(PayInvoiceId, amountMinor));
        }
        var res = await _commerce.RecordSupplierPaymentAsync(
            PaySupplierId,
            null,
            PayMethod,
            ActiveCurrencyContext.CurrencyCode,
            amountMinor,
            string.IsNullOrWhiteSpace(PayReferenceText) ? null : PayReferenceText.Trim(),
            string.IsNullOrWhiteSpace(PayNotesText) ? null : PayNotesText.Trim(),
            Guid.NewGuid().ToString("N"),
            allocs);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Supplier payment failed.";
            return;
        }
        PayReferenceText = string.Empty;
        PayNotesText = string.Empty;
        PayInvoiceId = null;
        var glSuffix = res.Data.GlPostStatus switch
        {
            "POSTED" => $" | GL: {res.Data.GlJournalDocNumber} (POSTED)",
            "SKIPPED" => " | GL: skipped (auto-post disabled)",
            "FAILED" => $" | GL FAILED: {res.Data.GlError}",
            _ => string.Empty
        };
        if (res.Data.GlPostStatus == "FAILED")
        {
            ErrorMessage = $"Supplier payment {res.Data.DocNumber} recorded, but GL posting failed: {res.Data.GlError}";
        }
        StatusMessage = $"Recorded supplier payment {res.Data.DocNumber}{glSuffix}.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task AllocatePaymentToInvoiceAsync()
    {
        if (SelectedSupplierPayment is null)
        {
            return;
        }
        ErrorMessage = null;
        StatusMessage = null;
        if (string.IsNullOrWhiteSpace(PayInvoiceId))
        {
            ErrorMessage = "Select a supplier invoice to allocate to.";
            return;
        }
        if (!decimal.TryParse(PayAllocationAmountText, out var amt) || amt <= 0)
        {
            ErrorMessage = "Enter a valid positive allocation amount.";
            return;
        }
        var res = await _commerce.AllocateSupplierPaymentAsync(
            SelectedSupplierPayment.Id,
            [new SupplierAllocationInputDto(PayInvoiceId, (long)Math.Round(amt * 100m))]);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message ?? "Allocation failed.";
            return;
        }
        StatusMessage = $"Allocated payment {SelectedSupplierPayment.DocNumber} successfully.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task ReverseSelectedPaymentAsync()
    {
        if (SelectedSupplierPayment is null)
        {
            return;
        }
        ErrorMessage = null;
        StatusMessage = null;
        if (string.IsNullOrWhiteSpace(ReverseReasonText))
        {
            ErrorMessage = "Enter a reversal reason before reversing a payment.";
            return;
        }
        var res = await _commerce.ReverseSupplierPaymentAsync(SelectedSupplierPayment.Id, ReverseReasonText.Trim());
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message ?? "Payment reversal failed.";
            return;
        }
        ReverseReasonText = string.Empty;
        StatusMessage = $"Reversed payment {res.Data}; invoice balances restored.";
        await RefreshAsync();
    }

    public async Task<CoreResult<(Axion.Services.Documents.PurchaseOrderDocument Doc, Axion.Services.Documents.DocumentBusinessInfo Biz, IReadOnlyList<Axion.Services.Documents.DocumentTaxLine> Taxes)>> LoadPoDocumentAsync(string poId)
    {
        var poRes = await _commerce.GetPurchaseOrderDocumentAsync(poId);
        if (!poRes.IsSuccess || poRes.Data is null)
        {
            return CoreResult.Failure<(Axion.Services.Documents.PurchaseOrderDocument, Axion.Services.Documents.DocumentBusinessInfo, IReadOnlyList<Axion.Services.Documents.DocumentTaxLine>)>(
                poRes.Error?.Code ?? "ERROR", poRes.Error?.Message ?? "Could not load purchase order document.");
        }
        var cfg = new BusinessConfigService(_catalog);
        var profile = (await cfg.GetBusinessProfileAsync()).Data;
        var taxesList = (await cfg.ListTaxProfilesAsync()).Data;
        var activeTax = taxesList?.FirstOrDefault(t => t.IsDefault) ?? taxesList?.FirstOrDefault(t => t.IsActive);
        var biz = Axion.Services.Documents.DocumentBusinessInfo.FromProfileAndSettings(profile, UiSettingsService.Load());
        var taxLines = Axion.Services.Documents.DocumentTaxBreakdownBuilder.Build(poRes.Data.TaxMinor, activeTax);
        return CoreResult.Success((poRes.Data, biz, taxLines));
    }

    public PurchasesViewModel(CommerceService commerce, CatalogService catalog, BusinessConfigService? businessConfig = null)
    {
        _commerce = commerce;
        _catalog = catalog;
        _businessConfig = businessConfig ?? new BusinessConfigService(catalog);
    }

    public async Task EnsureLoadedAsync()
    {
        if (_initialized)
        {
            return;
        }
        _initialized = true;
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task RefreshAsync()
    {
        ErrorMessage = null;
        var supRes = await _commerce.ListSuppliersAsync();
        SupplierOptions.Clear();
        if (supRes.IsSuccess && supRes.Data is not null)
        {
            foreach (var s in supRes.Data)
            {
                SupplierOptions.Add(new LookupOption(s.Id, s.Name));
            }
            SelectedSupplierId ??= SupplierOptions.FirstOrDefault()?.Id;
        }

        var prodRes = await _catalog.ListProductsAsync(null, null, null, "active", "name", "asc", 1, 100);
        ProductOptions.Clear();
        if (prodRes.IsSuccess && prodRes.Data is not null)
        {
            foreach (var p in prodRes.Data.Items)
            {
                ProductOptions.Add(new LookupOption(p.Id, $"{p.Sku} — {p.Name}"));
            }
            SelectedProductId ??= ProductOptions.FirstOrDefault()?.Id;
        }

        await LoadTaxProfilesAsync();

        var res = await _commerce.ListPurchaseOrdersAsync();
        _allOrders.Clear();
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message;
            ApplyPoFilter();
            return;
        }
        _allOrders.AddRange(res.Data);
        ApplyPoFilter();
        TotalOrdersCount = _allOrders.Count;
        PendingOrdersCount = _allOrders.Count(p =>
            !string.Equals(p.Status, "COMPLETED", StringComparison.OrdinalIgnoreCase) &&
            !string.Equals(p.Status, "CANCELLED", StringComparison.OrdinalIgnoreCase) &&
            !string.Equals(p.Status, "RECEIVED", StringComparison.OrdinalIgnoreCase));
        var poTotalMinor = _allOrders
            .Where(p => !string.Equals(p.Status, "CANCELLED", StringComparison.OrdinalIgnoreCase))
            .Sum(p => p.TotalMinor);
        TotalPoValueDisplay = ActiveCurrencyContext.FormatMinor(poTotalMinor);

        var reqRes = await _commerce.ListRequisitionsAsync();
        Requisitions.Clear();
        if (reqRes.IsSuccess && reqRes.Data is not null)
        {
            foreach (var r in reqRes.Data)
            {
                Requisitions.Add(r);
            }
        }

        var grnRes = await _commerce.ListGrnItemsAsync();
        _allGrnItems.Clear();
        if (grnRes.IsSuccess && grnRes.Data is not null)
        {
            _allGrnItems.AddRange(grnRes.Data);
        }
        ApplyGrnFilter();

        var pinvRes = await _commerce.ListPurchaseInvoicesAsync();
        _allPurchaseInvoices.Clear();
        if (pinvRes.IsSuccess && pinvRes.Data is not null)
        {
            _allPurchaseInvoices.AddRange(pinvRes.Data);
        }
        RefreshEligiblePurchaseReturnInvoices(SelectedGrnItem);
        PurchaseOrderOptions.Clear();
        foreach (var o in _allOrders)
        {
            PurchaseOrderOptions.Add(new LookupOption(o.Id, $"{o.DocNumber} — {o.SupplierName} — {o.FormattedTotal}"));
        }
        ApplyPinvoiceFilter();
        var invDueMinor = _allPurchaseInvoices.Sum(p => Math.Max(0, p.TotalMinor - p.PaidMinor));
        OutstandingInvDisplay = ActiveCurrencyContext.FormatMinor(invDueMinor);

        PaySupplierId ??= SupplierOptions.FirstOrDefault()?.Id;
        var payRes = await _commerce.ListSupplierPaymentsAsync();
        _allSupplierPayments.Clear();
        if (payRes.IsSuccess && payRes.Data is not null)
        {
            _allSupplierPayments.AddRange(payRes.Data);
        }
        ApplyPayFilter();

        var apRes = await _commerce.ListSupplierPayablesAsync();
        SupplierPayables.Clear();
        if (apRes.IsSuccess && apRes.Data is not null)
        {
            foreach (var ap in apRes.Data)
            {
                SupplierPayables.Add(ap);
            }
        }
        UnallocatedCreditDisplay = ActiveCurrencyContext.FormatMinor(SupplierPayables.Sum(ap => ap.UnallocatedPaymentsMinor));
        NetPayableDisplay = ActiveCurrencyContext.FormatMinor(SupplierPayables.Sum(ap => ap.NetPayableMinor));
    }

    [RelayCommand]
    private async Task CreateRequisitionAsync()
    {
        ErrorMessage = null;
        if (string.IsNullOrWhiteSpace(SelectedProductId) || !decimal.TryParse(ReqQtyText, out var q) || q <= 0)
        {
            ErrorMessage = "Select a product and enter a valid positive quantity.";
            return;
        }
        var res = await _commerce.CreateRequisitionAsync(SelectedProductId, (long)Math.Round(q * 10_000m), string.IsNullOrWhiteSpace(ReqJustification) ? null : ReqJustification);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        ReqJustification = string.Empty;
        StatusMessage = $"Created requisition {res.Data.DocNumber}.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task ApproveRequisitionAsync()
    {
        if (SelectedRequisition is null)
        {
            return;
        }
        var res = await _commerce.UpdateRequisitionStatusAsync(SelectedRequisition.Id, "APPROVED");
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Approved {SelectedRequisition.DocNumber}.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task RejectRequisitionAsync()
    {
        if (SelectedRequisition is null)
        {
            return;
        }
        var res = await _commerce.UpdateRequisitionStatusAsync(SelectedRequisition.Id, "REJECTED");
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        StatusMessage = $"Rejected {SelectedRequisition.DocNumber}.";
        await RefreshAsync();
    }

    partial void OnSelectedGrnItemChanged(GrnItemDto? value)
    {
        RefreshEligiblePurchaseReturnInvoices(value);
    }

    private void RefreshEligiblePurchaseReturnInvoices(GrnItemDto? grnItem)
    {
        EligiblePurchaseReturnInvoices.Clear();
        if (grnItem is null || string.IsNullOrWhiteSpace(grnItem.PoId))
        {
            SelectedPurchaseReturnInvoiceId = null;
            return;
        }
        var eligiblePinvs = _allPurchaseInvoices
            .Where(i => string.Equals(i.PoId, grnItem.PoId, StringComparison.OrdinalIgnoreCase) &&
                        !string.Equals(i.Status, "CANCELLED", StringComparison.OrdinalIgnoreCase))
            .Select(i => new LookupOption(i.Id, $"{i.DocNumber} ({i.SupplierInvoiceNo}) — {i.FormattedTotal}"))
            .ToList();
        foreach (var opt in eligiblePinvs)
        {
            EligiblePurchaseReturnInvoices.Add(opt);
        }
        SelectedPurchaseReturnInvoiceId = eligiblePinvs.Count == 1 ? eligiblePinvs[0].Id : null;
    }

    [RelayCommand]
    private async Task CreatePurchaseReturnAsync()
    {
        if (SelectedGrnItem is null)
        {
            return;
        }
        ErrorMessage = null;
        if (!decimal.TryParse(ReturnQtyText, out var q) || q <= 0 || string.IsNullOrWhiteSpace(ReturnReason))
        {
            ErrorMessage = "Enter a valid positive return quantity and reason.";
            return;
        }
        var res = await _commerce.CreatePurchaseReturnWithGlAsync(
            SelectedGrnItem.GrnItemId,
            (long)Math.Round(q * 10_000m),
            0,
            ReturnReason,
            Guid.NewGuid().ToString("N"),
            SelectedPurchaseReturnInvoiceId);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        ReturnReason = string.Empty;
        var glSuffix = res.Data.GlPostStatus switch
        {
            "POSTED" => $" | GL: {res.Data.GlJournalDocNumber} (POSTED)",
            "SKIPPED" => " | GL: skipped (auto-post disabled)",
            "FAILED" => $" | GL FAILED: {res.Data.GlError}",
            _ => string.Empty
        };
        StatusMessage = $"Recorded purchase return {res.Data.DocNumber}; stock deducted.{glSuffix}";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task CreatePurchaseInvoiceAsync()
    {
        ErrorMessage = null;
        if (string.IsNullOrWhiteSpace(SelectedSupplierId) || string.IsNullOrWhiteSpace(SupInvNo) ||
            !decimal.TryParse(SupInvTotalText, out var total) || total < 0)
        {
            ErrorMessage = "Select supplier, enter invoice #, and valid total.";
            return;
        }
        var res = await _commerce.CreatePurchaseInvoiceAsync(
            SelectedSupplierId,
            SelectedInvoicePoId ?? SelectedOrder?.Id,
            SupInvNo,
            ActiveCurrencyContext.CurrencyCode,
            (long)Math.Round(total * 100m),
            0);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message;
            return;
        }
        SupInvNo = string.Empty;
        var glSuffix = res.Data.GlPostStatus switch
        {
            "POSTED" => $" | GL: {res.Data.GlJournalDocNumber} (POSTED)",
            "SKIPPED" => " | GL: skipped (auto-post disabled)",
            "FAILED" => $" | GL FAILED: {res.Data.GlError}",
            _ => string.Empty
        };
        if (res.Data.GlPostStatus == "FAILED")
        {
            ErrorMessage = $"Invoice {res.Data.DocNumber} created, but GL posting failed: {res.Data.GlError}";
        }
        StatusMessage = $"Recorded {res.Data.DocNumber} — 3-Way Match: {res.Data.MatchStatus}{glSuffix}.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task CreateOrderAsync()
    {
        ErrorMessage = null;
        StatusMessage = null;
        if (string.IsNullOrWhiteSpace(SelectedSupplierId) || string.IsNullOrWhiteSpace(SelectedProductId))
        {
            ErrorMessage = "Select both a supplier and a product.";
            return;
        }
        if (!decimal.TryParse(OrderQtyText, out var qty) || qty <= 0 ||
            !decimal.TryParse(UnitCostText, out var cost) || cost < 0 ||
            !decimal.TryParse(DiscountPercentText, out var discount) || discount < 0 || discount > 100 ||
            !decimal.TryParse(TaxPercentText, out var tax) || tax < 0)
        {
            ErrorMessage = "Enter valid numeric quantity, cost, discount (0–100%), and tax %.";
            return;
        }
        var selectedTaxProfile = TaxProfiles.FirstOrDefault(p => p.Id == (SelectedTaxProfileId ?? "") && !string.IsNullOrEmpty(p.Id));

        var res = await _commerce.CreatePurchaseOrderAsync(
            SelectedSupplierId,
            ActiveCurrencyContext.CurrencyCode,
            0,
            null,
            SelectedProductId,
            (long)Math.Round(qty * 10_000m),
            (long)Math.Round(cost * 100m),
            (long)Math.Round(discount * 100m),
            selectedTaxProfile is not null ? selectedTaxProfile.TotalRateBps : (long)Math.Round(tax * 100m));
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to create purchase order.";
            return;
        }
        var breakdownNote = string.Empty;
        if (selectedTaxProfile is not null)
        {
            var itemsRes = await _commerce.ListPoItemsAsync(res.Data.Id);
            var firstLine = itemsRes.IsSuccess ? itemsRes.Data?.FirstOrDefault() : null;
            if (firstLine is not null)
            {
                var qtyScaled = (long)Math.Round(qty * 10_000m);
                var unitMinor = (long)Math.Round(cost * 100m);
                var discBps = (long)Math.Round(discount * 100m);
                var grossMinor = (long)(((Int128)qtyScaled * unitMinor + 5_000) / 10_000);
                var discMinor = (long)(((Int128)grossMinor * discBps + 5_000) / 10_000);
                var netMinor = Math.Max(0, grossMinor - discMinor);
                var snapRes = await _businessConfig.SnapshotTaxBreakdownAsync(
                    "PURCHASE_ORDER", res.Data.Id, firstLine.Id, selectedTaxProfile.Id, netMinor, ActiveCurrencyContext.CurrencyCode);
                if (snapRes.IsSuccess && snapRes.Data is not null)
                {
                    breakdownNote = $" [{selectedTaxProfile.SummaryDisplay}]";
                }
            }
        }
        StatusMessage = $"Created {res.Data.DocNumber} (Total: {ActiveCurrencyContext.FormatMinor(res.Data.TotalMinor)}){breakdownNote}.";
        await RefreshAsync();
    }

    private async Task LoadTaxProfilesAsync()
    {
        var prevId = SelectedTaxProfileId;
        TaxProfiles.Clear();
        TaxProfiles.Add(new TaxProfileDto { Id = "", Name = "Manual / Flat Tax %", IsActive = true });
        var tpRes = await _businessConfig.ListTaxProfilesAsync();
        if (tpRes.IsSuccess && tpRes.Data is not null)
        {
            foreach (var tp in tpRes.Data.Where(t => t.IsActive))
            {
                TaxProfiles.Add(tp);
            }
        }
        if (!string.IsNullOrEmpty(prevId) && TaxProfiles.Any(t => t.Id == prevId))
        {
            SelectedTaxProfileId = prevId;
        }
        else
        {
            var defaultProfile = TaxProfiles.FirstOrDefault(t => t.IsDefault && !string.IsNullOrEmpty(t.Id));
            SelectedTaxProfileId = defaultProfile?.Id ?? "";
        }
        await UpdateTaxPreviewAsync();
    }

    [RelayCommand]
    private Task MarkPoSentAsync() => TransitionSelectedPoAsync("SENT");

    [RelayCommand]
    private Task CompletePoAsync() => TransitionSelectedPoAsync("COMPLETED");

    [RelayCommand]
    private Task CancelPoAsync() => TransitionSelectedPoAsync("CANCELLED");

    private async Task TransitionSelectedPoAsync(string targetStatus)
    {
        if (SelectedOrder is null)
        {
            return;
        }
        ErrorMessage = null;
        StatusMessage = null;
        var res = await _commerce.TransitionPoStatusAsync(SelectedOrder.Id, targetStatus);
        if (!res.IsSuccess)
        {
            ErrorMessage = res.Error?.Message ?? $"Cannot transition {SelectedOrder.DocNumber} to {targetStatus}.";
            return;
        }
        StatusMessage = $"PO {SelectedOrder.DocNumber} transitioned to {res.Data}.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task ReceiveFullSelectedOrderAsync()
    {
        if (SelectedOrder is null)
        {
            return;
        }
        ErrorMessage = null;
        StatusMessage = null;
        var itemsRes = await _commerce.ListPoItemsAsync(SelectedOrder.Id);
        if (!itemsRes.IsSuccess || itemsRes.Data is null || itemsRes.Data.Count == 0)
        {
            ErrorMessage = itemsRes.Error?.Message ?? "No items found on selected PO.";
            return;
        }
        var remainingLines = itemsRes.Data.Where(i => i.RemainingScaled > 0).ToList();
        if (remainingLines.Count == 0)
        {
            ErrorMessage = "Selected PO is already fully received.";
            return;
        }
        var lastGrnRef = string.Empty;
        foreach (var line in remainingLines)
        {
            var grnRes = await _commerce.ReceivePoGoodsAsync(
                SelectedOrder.Id,
                line.Id,
                line.ProductId,
                line.RemainingScaled,
                0,
                line.UnitCostMinor,
                null,
                Guid.NewGuid().ToString("N"));
            if (!grnRes.IsSuccess)
            {
                ErrorMessage = grnRes.Error?.Message ?? $"Failed to receive goods for {line.Sku}.";
                await RefreshAsync();
                return;
            }
            lastGrnRef = grnRes.Data ?? lastGrnRef;
        }
        StatusMessage = $"Goods received for {remainingLines.Count} line(s) ({lastGrnRef}); stock ledger updated.";
        await RefreshAsync();
    }
}

public sealed partial class SalesViewModel : ObservableObject
{
    private readonly CommerceService _commerce;
    private readonly CatalogService _catalog;
    private readonly BusinessConfigService _businessConfig;
    private bool _initialized;

    [ObservableProperty] private string? _errorMessage;
    [ObservableProperty] private string? _statusMessage;
    [ObservableProperty] private string? _selectedCustomerId;
    [ObservableProperty] private string? _selectedProductId;
    [ObservableProperty] private string? _selectedTaxProfileId = "";
    [ObservableProperty] private string _taxBreakdownPreview = string.Empty;
    [ObservableProperty] private bool _isManualTaxEditable = true;

    partial void OnSelectedTaxProfileIdChanged(string? value)
    {
        var profile = TaxProfiles.FirstOrDefault(p => p.Id == (value ?? "") && !string.IsNullOrEmpty(p.Id));
        IsManualTaxEditable = profile is null;
        if (profile is not null)
        {
            TaxPercentText = (profile.TotalRateBps / 100.0m).ToString("0.##", System.Globalization.CultureInfo.InvariantCulture);
        }
        _ = UpdateTaxPreviewAsync();
    }

    partial void OnOrderQtyTextChanged(string value) => _ = UpdateTaxPreviewAsync();
    partial void OnUnitPriceTextChanged(string value) => _ = UpdateTaxPreviewAsync();
    partial void OnDiscountPercentTextChanged(string value) => _ = UpdateTaxPreviewAsync();

    private async Task UpdateTaxPreviewAsync()
    {
        var profile = TaxProfiles.FirstOrDefault(p => p.Id == (SelectedTaxProfileId ?? "") && !string.IsNullOrEmpty(p.Id));
        if (profile is null)
        {
            TaxBreakdownPreview = string.Empty;
            return;
        }
        if (!decimal.TryParse(OrderQtyText, out var qty) || qty <= 0 ||
            !decimal.TryParse(UnitPriceText, out var price) || price < 0 ||
            !decimal.TryParse(DiscountPercentText, out var discount) || discount < 0 || discount > 100)
        {
            TaxBreakdownPreview = $"{profile.SummaryDisplay} ({profile.PricingModeDisplay})";
            return;
        }
        var qtyScaled = (long)Math.Round(qty * 10_000m);
        var unitMinor = (long)Math.Round(price * 100m);
        var discBps = (long)Math.Round(discount * 100m);
        var grossMinor = (long)(((Int128)qtyScaled * unitMinor + 5_000) / 10_000);
        var discMinor = (long)(((Int128)grossMinor * discBps + 5_000) / 10_000);
        var netMinor = Math.Max(0, grossMinor - discMinor);

        var res = await _businessConfig.CalculateTaxPreviewAsync(profile.Id, netMinor, ActiveCurrencyContext.CurrencyCode);
        if (!res.IsSuccess || res.Data is null)
        {
            TaxBreakdownPreview = $"{profile.SummaryDisplay} ({profile.PricingModeDisplay})";
            return;
        }
        var calc = res.Data;
        if (calc.IsExempt)
        {
            TaxBreakdownPreview = $"Exempt (0%) — Net: {ActiveCurrencyContext.FormatMinor(calc.TaxableMinor)}";
            return;
        }
        var parts = calc.Components.Select(c =>
            $"{c.Code} {c.RateBps / 100.0m:0.##}%: {ActiveCurrencyContext.FormatMinor(c.TaxMinor)}");
        var mode = calc.IsInclusive ? "Inclusive" : "Exclusive";
        TaxBreakdownPreview = $"{string.Join(" + ", parts)} = {ActiveCurrencyContext.FormatMinor(calc.TotalTaxMinor)} ({mode}) | Total: {ActiveCurrencyContext.FormatMinor(calc.TotalMinor)}";
    }

    private async Task LoadTaxProfilesAsync()
    {
        var prevId = SelectedTaxProfileId;
        TaxProfiles.Clear();
        TaxProfiles.Add(new TaxProfileDto { Id = "", Name = "Manual / Flat Tax %", IsActive = true });
        var tpRes = await _businessConfig.ListTaxProfilesAsync();
        if (tpRes.IsSuccess && tpRes.Data is not null)
        {
            foreach (var tp in tpRes.Data.Where(t => t.IsActive))
            {
                TaxProfiles.Add(tp);
            }
        }
        if (!string.IsNullOrEmpty(prevId) && TaxProfiles.Any(t => t.Id == prevId))
        {
            SelectedTaxProfileId = prevId;
        }
        else
        {
            var defaultProfile = TaxProfiles.FirstOrDefault(t => t.IsDefault && !string.IsNullOrEmpty(t.Id));
            SelectedTaxProfileId = defaultProfile?.Id ?? "";
        }
        await UpdateTaxPreviewAsync();
    }

    partial void OnSelectedCustomerIdChanged(string? value) => _ = TryAutoResolveSalesPriceAsync();
    partial void OnSelectedProductIdChanged(string? value) => _ = TryAutoResolveSalesPriceAsync();

    private async Task TryAutoResolveSalesPriceAsync()
    {
        if (string.IsNullOrWhiteSpace(SelectedProductId))
        {
            return;
        }
        var res = await _commerce.ResolveCustomerProductPriceAsync(SelectedCustomerId, SelectedProductId);
        if (!res.IsSuccess || res.Data is not { } resolved)
        {
            return;
        }
        UnitPriceText = (resolved.UnitPriceMinor / 100.0m).ToString("F2", System.Globalization.CultureInfo.InvariantCulture);
        DiscountPercentText = (resolved.DiscountBps / 100.0m).ToString("0.##", System.Globalization.CultureInfo.InvariantCulture);
        if (resolved.Source != "STANDARD_PRICE")
        {
            StatusMessage = $"Applied {resolved.Source}: {resolved.CurrencyCode} {UnitPriceText} ({DiscountPercentText}% off).";
        }
    }
    [ObservableProperty] private string _orderQtyText = "1";
    [ObservableProperty] private string _unitPriceText = "0.00";
    [ObservableProperty] private string _discountPercentText = "0";
    [ObservableProperty] private string _taxPercentText = "0";
    [ObservableProperty] private SalesOrderDto? _selectedOrder;
    [ObservableProperty] private SalesInvoiceDto? _selectedInvoice;
    [ObservableProperty] private SalesAnalyticsSummaryDto? _salesAnalytics;
    [ObservableProperty] private SalesOrderDetailDto? _selectedOrderDetail;

    // Batch 03.1 Enterprise Sales Insights & Reports (strictly additive)
    [ObservableProperty] private EnterpriseSalesInsightsDto? _enterpriseInsights;
    [ObservableProperty] private string _insightsPeriodLabel = "All Time";
    [ObservableProperty] private string _orderSearchText = "";
    [ObservableProperty] private string _invoiceSearchText = "";

    private readonly List<SalesOrderDto> _allOrders = [];
    private readonly List<SalesInvoiceDto> _allInvoices = [];

    partial void OnOrderSearchTextChanged(string value) => ApplyOrderFilter();
    partial void OnInvoiceSearchTextChanged(string value) => ApplyInvoiceFilter();

    private void ApplyOrderFilter()
    {
        var q = OrderSearchText.Trim();
        Orders.Clear();
        foreach (var so in _allOrders)
        {
            if (q.Length == 0 ||
                so.DocNumber.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                so.CustomerDisplay.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                so.Status.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                Orders.Add(so);
            }
        }
    }

    private void ApplyInvoiceFilter()
    {
        var q = InvoiceSearchText.Trim();
        Invoices.Clear();
        foreach (var inv in _allInvoices)
        {
            if (q.Length == 0 ||
                inv.DocNumber.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                inv.CustomerDisplay.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                inv.Status.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                Invoices.Add(inv);
            }
        }
    }

    [RelayCommand]
    private void ResetOrderSearch()
    {
        OrderSearchText = string.Empty;
        ApplyOrderFilter();
    }

    [RelayCommand]
    private void ResetInvoiceSearch()
    {
        InvoiceSearchText = string.Empty;
        ApplyInvoiceFilter();
    }

    public ObservableCollection<SalesProductReportDto> ProductReportRows { get; } = [];
    public ObservableCollection<SalesCustomerReportDto> CustomerReportRows { get; } = [];

    private static (long FromMs, long ToMs) ResolvePeriodRange(string period)
    {
        var now = DateTimeOffset.UtcNow;
        var toMs = now.AddDays(1).ToUnixTimeMilliseconds();
        var fromMs = period switch
        {
            "7 Days" => now.AddDays(-7).ToUnixTimeMilliseconds(),
            "30 Days" => now.AddDays(-30).ToUnixTimeMilliseconds(),
            _ => 0L
        };
        return (fromMs, toMs);
    }

    [RelayCommand]
    private async Task LoadInsightsForPeriodAsync(string? period)
    {
        var selected = string.IsNullOrWhiteSpace(period) ? InsightsPeriodLabel : period!;
        InsightsPeriodLabel = selected;
        var (fromMs, toMs) = ResolvePeriodRange(selected);

        var insRes = await _commerce.GetEnterpriseSalesInsightsAsync(fromMs, toMs);
        if (insRes.IsSuccess && insRes.Data is not null)
        {
            EnterpriseInsights = insRes.Data;
        }

        var prodRes = await _commerce.GetSalesByProductReportAsync(fromMs, toMs);
        ProductReportRows.Clear();
        if (prodRes.IsSuccess && prodRes.Data is not null)
        {
            foreach (var r in prodRes.Data) { ProductReportRows.Add(r); }
        }

        var custRes = await _commerce.GetSalesByCustomerReportAsync(fromMs, toMs);
        CustomerReportRows.Clear();
        if (custRes.IsSuccess && custRes.Data is not null)
        {
            foreach (var r in custRes.Data) { CustomerReportRows.Add(r); }
        }
    }

    public async Task ExportProductSalesCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("SKU,Product,Qty Sold,Revenue,Tax,Invoices");
            foreach (var r in ProductReportRows)
            {
                sb.AppendLine(System.Globalization.CultureInfo.InvariantCulture, $"{CsvEsc(r.Sku)},{CsvEsc(r.ProductName)},{r.QtyDisplay},{CsvEsc(r.RevenueDisplay)},{CsvEsc(r.TaxDisplay)},{r.InvoiceCount}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {ProductReportRows.Count} product sales row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            ErrorMessage = $"CSV export failed: {ex.Message}";
        }
    }

    public async Task ExportCustomerSalesCsvAsync(string path)
    {
        try
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("Customer,Invoices,Invoiced,Paid,Outstanding");
            foreach (var r in CustomerReportRows)
            {
                sb.AppendLine(System.Globalization.CultureInfo.InvariantCulture, $"{CsvEsc(r.CustomerName)},{r.InvoiceCount},{CsvEsc(r.InvoicedDisplay)},{CsvEsc(r.PaidDisplay)},{CsvEsc(r.OutstandingDisplay)}");
            }
            await System.IO.File.WriteAllTextAsync(path, sb.ToString(), System.Text.Encoding.UTF8);
            StatusMessage = $"Exported {CustomerReportRows.Count} customer sales row(s) to CSV.";
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            ErrorMessage = $"CSV export failed: {ex.Message}";
        }
    }

    private static string CsvEsc(string value)
    {
        if (value.Contains(',') || value.Contains('"') || value.Contains('\n') || value.Contains('\r'))
        {
            return $"\"{value.Replace("\"", "\"\"")}\"";
        }
        return value;
    }

    public ObservableCollection<SalesInvoicePaymentDto> SelectedInvoicePayments { get; } = [];

    partial void OnSelectedOrderChanged(SalesOrderDto? value)
    {
        if (value is null)
        {
            SelectedOrderDetail = null;
            return;
        }
        _ = LoadOrderDetailAsync(value.Id);
    }

    partial void OnSelectedInvoiceChanged(SalesInvoiceDto? value)
    {
        SelectedInvoicePayments.Clear();
        if (value is null)
        {
            return;
        }
        var dueMinor = Math.Max(0, value.TotalMinor - value.PaidMinor);
        PaymentAmountText = (dueMinor / 100.0m).ToString("F2", System.Globalization.CultureInfo.InvariantCulture);
        _ = LoadInvoicePaymentsAsync(value.Id);
    }

    private async Task LoadOrderDetailAsync(string soId)
    {
        var res = await _commerce.GetSalesOrderDetailAsync(soId);
        SelectedOrderDetail = res.IsSuccess ? res.Data : null;
    }

    private async Task LoadInvoicePaymentsAsync(string invoiceId)
    {
        var res = await _commerce.ListSalesInvoicePaymentsAsync(invoiceId);
        SelectedInvoicePayments.Clear();
        if (res.IsSuccess && res.Data is not null)
        {
            foreach (var p in res.Data)
            {
                SelectedInvoicePayments.Add(p);
            }
        }
    }
    [ObservableProperty] private string _paymentAmountText = "0.00";
    [ObservableProperty] private string _paymentMethod = "CASH";
    [ObservableProperty] private string _paymentReferenceText = string.Empty;
    [ObservableProperty] private string _returnQtyText = "1";
    [ObservableProperty] private string _returnRefundText = "0.00";
    [ObservableProperty] private bool _returnRestock = true;
    [ObservableProperty] private string _returnReason = string.Empty;
    public ObservableCollection<LookupOption> EligibleSalesReturnInvoices { get; } = [];
    [ObservableProperty] private string? _selectedSalesReturnInvoiceId;
    [ObservableProperty] private ReturnableFulfilmentLineDto? _selectedReturnableFulfilment;
    [ObservableProperty] private bool _isSubmittingReturn;
    [ObservableProperty] private SalesReturnDto? _selectedSalesReturn;
    [ObservableProperty] private SalesReturnDetailDto? _selectedSalesReturnDetail;

    private void RefreshEligibleSalesReturnInvoices(ReturnableFulfilmentLineDto? fulfilment)
    {
        EligibleSalesReturnInvoices.Clear();
        if (fulfilment is null || string.IsNullOrWhiteSpace(fulfilment.SoId))
        {
            SelectedSalesReturnInvoiceId = null;
            return;
        }
        var eligibleSinvs = _allInvoices
            .Where(i => string.Equals(i.SoId, fulfilment.SoId, StringComparison.OrdinalIgnoreCase) &&
                        !string.Equals(i.Status, "CANCELLED", StringComparison.OrdinalIgnoreCase) &&
                        !string.Equals(i.Status, "VOID", StringComparison.OrdinalIgnoreCase))
            .Select(i => new LookupOption(i.Id, $"{i.DocNumber} — {i.CustomerDisplay} — {i.FormattedTotal}"))
            .ToList();
        foreach (var opt in eligibleSinvs)
        {
            EligibleSalesReturnInvoices.Add(opt);
        }
        SelectedSalesReturnInvoiceId = eligibleSinvs.Count == 1 ? eligibleSinvs[0].Id : null;
    }

    partial void OnSelectedReturnableFulfilmentChanged(ReturnableFulfilmentLineDto? value)
    {
        ReturnLineEditors.Clear();
        RefreshEligibleSalesReturnInvoices(value);
        if (value is null)
        {
            return;
        }
        ReturnQtyText = value.RemainingQtyDisplay;
        foreach (var line in ReturnableFulfilments.Where(f => f.FulfilmentId == value.FulfilmentId))
        {
            ReturnLineEditors.Add(new ReturnLineEditorRow
            {
                IsSelected = line.ProductId == value.ProductId,
                ProductId = line.ProductId,
                Sku = line.Sku,
                ProductName = line.ProductName,
                FulfilledQtyDisplay = line.FulfilledQtyDisplay,
                ReturnedQtyDisplay = line.ReturnedQtyDisplay,
                RemainingQtyDisplay = line.RemainingQtyDisplay,
                RemainingReturnableScaled = line.RemainingReturnableScaled,
                TraceDisplay = line.TraceDisplay,
                ReturnQtyText = line.RemainingQtyDisplay,
                RefundText = "0.00",
                Restock = true
            });
        }
    }

    partial void OnSelectedSalesReturnChanged(SalesReturnDto? value)
    {
        if (value is null)
        {
            SelectedSalesReturnDetail = null;
            return;
        }
        _ = LoadSalesReturnDetailAsync(value.Id);
    }

    private async Task LoadSalesReturnDetailAsync(string returnId)
    {
        var res = await _commerce.GetSalesReturnDetailAsync(returnId);
        SelectedSalesReturnDetail = res.IsSuccess ? res.Data : null;
    }

    public ObservableCollection<SalesOrderDto> Orders { get; } = [];
    public ObservableCollection<SalesInvoiceDto> Invoices { get; } = [];
    public ObservableCollection<ReturnableFulfilmentLineDto> ReturnableFulfilments { get; } = [];
    public ObservableCollection<ReturnLineEditorRow> ReturnLineEditors { get; } = [];
    public ObservableCollection<SalesReturnDto> SalesReturns { get; } = [];
    public ObservableCollection<LookupOption> CustomerOptions { get; } = [];
    public ObservableCollection<LookupOption> ProductOptions { get; } = [];
    public ObservableCollection<TaxProfileDto> TaxProfiles { get; } = [];
    public IReadOnlyList<string> PaymentMethods { get; } = ["CASH", "WALLET_UPI", "CARD", "BANK_TRANSFER"];

    public async Task<CoreResult<(Axion.Services.Documents.SalesInvoiceDocument Doc, Axion.Services.Documents.DocumentBusinessInfo Biz, IReadOnlyList<Axion.Services.Documents.DocumentTaxLine> Taxes)>> LoadInvoiceDocumentAsync(string invoiceId)
    {
        var invRes = await _commerce.GetSalesInvoiceDocumentAsync(invoiceId);
        if (!invRes.IsSuccess || invRes.Data is null)
        {
            return CoreResult.Failure<(Axion.Services.Documents.SalesInvoiceDocument, Axion.Services.Documents.DocumentBusinessInfo, IReadOnlyList<Axion.Services.Documents.DocumentTaxLine>)>(
                invRes.Error?.Code ?? "ERROR", invRes.Error?.Message ?? "Could not load sales invoice document.");
        }
        var cfg = new BusinessConfigService(_catalog);
        var profile = (await cfg.GetBusinessProfileAsync()).Data;
        var taxesList = (await cfg.ListTaxProfilesAsync()).Data;
        var activeTax = taxesList?.FirstOrDefault(t => t.IsDefault) ?? taxesList?.FirstOrDefault(t => t.IsActive);
        var biz = Axion.Services.Documents.DocumentBusinessInfo.FromProfileAndSettings(profile, UiSettingsService.Load());
        var taxLines = Axion.Services.Documents.DocumentTaxBreakdownBuilder.Build(invRes.Data.TaxMinor, activeTax);
        return CoreResult.Success((invRes.Data, biz, taxLines));
    }

    public SalesViewModel(CommerceService commerce, CatalogService catalog, BusinessConfigService? businessConfig = null)
    {
        _commerce = commerce;
        _catalog = catalog;
        _businessConfig = businessConfig ?? new BusinessConfigService(catalog);
    }

    public async Task EnsureLoadedAsync()
    {
        if (_initialized)
        {
            return;
        }
        _initialized = true;
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task RefreshAsync()
    {
        ErrorMessage = null;
        var custRes = await _commerce.ListCustomersAsync();
        CustomerOptions.Clear();
        CustomerOptions.Add(new LookupOption(null, "Walk-in Customer"));
        if (custRes.IsSuccess && custRes.Data is not null)
        {
            foreach (var c in custRes.Data)
            {
                CustomerOptions.Add(new LookupOption(c.Id, c.Name));
            }
        }

        var prodRes = await _catalog.ListProductsAsync(null, null, null, "active", "name", "asc", 1, 100);
        ProductOptions.Clear();
        if (prodRes.IsSuccess && prodRes.Data is not null)
        {
            foreach (var p in prodRes.Data.Items)
            {
                ProductOptions.Add(new LookupOption(p.Id, $"{p.Sku} — {p.Name}"));
            }
            SelectedProductId ??= ProductOptions.FirstOrDefault()?.Id;
        }

        await LoadTaxProfilesAsync();

        var soRes = await _commerce.ListSalesOrdersAsync();
        _allOrders.Clear();
        if (soRes.IsSuccess && soRes.Data is not null)
        {
            _allOrders.AddRange(soRes.Data);
        }
        else
        {
            ErrorMessage = soRes.Error?.Message;
        }
        ApplyOrderFilter();

        var invRes = await _commerce.ListSalesInvoicesAsync();
        _allInvoices.Clear();
        if (invRes.IsSuccess && invRes.Data is not null)
        {
            _allInvoices.AddRange(invRes.Data);
        }
        RefreshEligibleSalesReturnInvoices(SelectedReturnableFulfilment);
        ApplyInvoiceFilter();

        var fulRes = await _commerce.ListReturnableFulfilmentsAsync();
        ReturnableFulfilments.Clear();
        if (fulRes.IsSuccess && fulRes.Data is not null)
        {
            foreach (var f in fulRes.Data)
            {
                ReturnableFulfilments.Add(f);
            }
            if (SelectedReturnableFulfilment is null ||
                !ReturnableFulfilments.Any(f => f.FulfilmentId == SelectedReturnableFulfilment.FulfilmentId &&
                                                f.ProductId == SelectedReturnableFulfilment.ProductId))
            {
                SelectedReturnableFulfilment = ReturnableFulfilments.FirstOrDefault();
            }
        }

        var retRes = await _commerce.ListSalesReturnsAsync();
        SalesReturns.Clear();
        if (retRes.IsSuccess && retRes.Data is not null)
        {
            foreach (var r in retRes.Data)
            {
                SalesReturns.Add(r);
            }
        }

        var todayStart = new DateTimeOffset(DateTime.Today).ToUnixTimeMilliseconds();
        var todayEnd = todayStart + 86_400_000L;
        var kpiRes = await _commerce.GetSalesAnalyticsSummaryAsync(todayStart, todayEnd);
        if (kpiRes.IsSuccess && kpiRes.Data is not null)
        {
            SalesAnalytics = kpiRes.Data;
        }
    }

    [RelayCommand]
    private async Task RecordSalesReturnAsync()
    {
        if (IsSubmittingReturn)
        {
            return;
        }
        ErrorMessage = null;
        StatusMessage = null;
        if (SelectedReturnableFulfilment is not { } header)
        {
            ErrorMessage = "Select an eligible fulfilled shipment to return against (no silent unlinked fallback).";
            return;
        }
        if (string.IsNullOrWhiteSpace(ReturnReason))
        {
            ErrorMessage = "Return reason is required.";
            return;
        }

        var selectedRows = ReturnLineEditors.Where(r => r.IsSelected).ToList();
        if (selectedRows.Count == 0)
        {
            ErrorMessage = "Select at least one product line to return.";
            return;
        }

        var reqLines = new List<ReturnLineRequestDto>();
        foreach (var row in selectedRows)
        {
            if (!decimal.TryParse(row.ReturnQtyText, out var q) || q <= 0)
            {
                ErrorMessage = $"Enter a valid positive return quantity for {row.Sku}.";
                return;
            }
            var qtyScaled = (long)Math.Round(q * 10_000m);
            if (qtyScaled > row.RemainingReturnableScaled)
            {
                ErrorMessage = $"Return quantity ({q:0.####}) exceeds remaining returnable ({row.RemainingQtyDisplay}) for {row.Sku}.";
                return;
            }
            if (!decimal.TryParse(row.RefundText, out var refAmt) || refAmt < 0)
            {
                ErrorMessage = $"Enter a valid non-negative refund amount for {row.Sku}.";
                return;
            }
            reqLines.Add(new ReturnLineRequestDto(
                row.ProductId,
                qtyScaled,
                (long)Math.Round(refAmt * 100m),
                row.Restock));
        }

        IsSubmittingReturn = true;
        try
        {
            var idemKey = $"ui-ret-{Guid.NewGuid():N}";
            var res = await _commerce.CreateMultilineSalesReturnWithGlAsync(
                header.FulfilmentId,
                reqLines,
                PaymentMethod,
                ReturnReason.Trim(),
                idemKey,
                SelectedSalesReturnInvoiceId);
            if (!res.IsSuccess || res.Data is null)
            {
                ErrorMessage = res.Error?.Message ?? "Failed to record multi-line sales return.";
                return;
            }
            var restockedCount = reqLines.Count(l => l.Restock);
            var nonRestockedCount = reqLines.Count - restockedCount;
            var glSuffix = res.Data.GlPostStatus switch
            {
                "POSTED" => $" | GL: {res.Data.GlJournalDocNumber} (POSTED)",
                "SKIPPED" => " | GL: skipped (auto-post disabled)",
                "FAILED" => $" | GL FAILED: {res.Data.GlError}",
                _ => string.Empty
            };
            ReturnReason = string.Empty;
            StatusMessage = $"Sales return {res.Data.DocNumber} recorded against {header.FulfilmentDocNo} ({reqLines.Count} line(s): {restockedCount} restocked, {nonRestockedCount} non-restocked).{glSuffix}";
            await RefreshAsync();
        }
        finally
        {
            IsSubmittingReturn = false;
        }
    }

    [RelayCommand]
    private async Task CreateOrderAsync()
    {
        ErrorMessage = null;
        StatusMessage = null;
        if (string.IsNullOrWhiteSpace(SelectedProductId))
        {
            ErrorMessage = "Select a product first.";
            return;
        }
        if (!decimal.TryParse(OrderQtyText, out var qty) || qty <= 0 ||
            !decimal.TryParse(UnitPriceText, out var price) || price < 0 ||
            !decimal.TryParse(DiscountPercentText, out var discount) || discount < 0 || discount > 100 ||
            !decimal.TryParse(TaxPercentText, out var tax) || tax < 0)
        {
            ErrorMessage = "Enter valid numeric quantity, price, discount (0–100%), and tax %.";
            return;
        }
        var selectedTaxProfile = TaxProfiles.FirstOrDefault(p => p.Id == (SelectedTaxProfileId ?? "") && !string.IsNullOrEmpty(p.Id));

        var res = await _commerce.CreateSalesOrderAsync(
            SelectedCustomerId,
            ActiveCurrencyContext.CurrencyCode,
            0,
            SelectedProductId,
            (long)Math.Round(qty * 10_000m),
            (long)Math.Round(price * 100m),
            (long)Math.Round(discount * 100m),
            selectedTaxProfile is not null ? selectedTaxProfile.TotalRateBps : (long)Math.Round(tax * 100m));
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to create sales order.";
            return;
        }
        var breakdownNote = string.Empty;
        if (selectedTaxProfile is not null)
        {
            var itemsRes = await _commerce.ListSoItemsAsync(res.Data.Id);
            var firstLine = itemsRes.IsSuccess ? itemsRes.Data?.FirstOrDefault() : null;
            if (firstLine is not null)
            {
                var qtyScaled = (long)Math.Round(qty * 10_000m);
                var unitMinor = (long)Math.Round(price * 100m);
                var discBps = (long)Math.Round(discount * 100m);
                var grossMinor = (long)(((Int128)qtyScaled * unitMinor + 5_000) / 10_000);
                var discMinor = (long)(((Int128)grossMinor * discBps + 5_000) / 10_000);
                var netMinor = Math.Max(0, grossMinor - discMinor);
                var snapRes = await _businessConfig.SnapshotTaxBreakdownAsync(
                    "SALES_ORDER", res.Data.Id, firstLine.Id, selectedTaxProfile.Id, netMinor, ActiveCurrencyContext.CurrencyCode);
                if (snapRes.IsSuccess && snapRes.Data is not null)
                {
                    breakdownNote = $" [{selectedTaxProfile.SummaryDisplay}]";
                }
            }
        }
        StatusMessage = $"Created {res.Data.DocNumber} (Total: {ActiveCurrencyContext.FormatMinor(res.Data.TotalMinor)}){breakdownNote}. Stock reserved (no movement yet).";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task FulfilSelectedOrderAsync()
    {
        if (SelectedOrder is null)
        {
            return;
        }
        ErrorMessage = null;
        StatusMessage = null;
        var itemsRes = await _commerce.ListSoItemsAsync(SelectedOrder.Id);
        if (!itemsRes.IsSuccess || itemsRes.Data is null || itemsRes.Data.Count == 0)
        {
            ErrorMessage = itemsRes.Error?.Message ?? "No items on selected SO.";
            return;
        }
        var remainingLines = itemsRes.Data.Where(i => i.RemainingScaled > 0).ToList();
        if (remainingLines.Count == 0)
        {
            ErrorMessage = "Order is already fulfilled.";
            return;
        }
        var lastFulRef = string.Empty;
        foreach (var line in remainingLines)
        {
            var fulRes = await _commerce.FulfilSalesOrderLineAsync(
                SelectedOrder.Id,
                line.Id,
                line.ProductId,
                line.RemainingScaled,
                Guid.NewGuid().ToString("N"));
            if (!fulRes.IsSuccess)
            {
                ErrorMessage = fulRes.Error?.Message ?? $"Fulfilment failed for {line.Sku}.";
                await RefreshAsync();
                return;
            }
            lastFulRef = fulRes.Data ?? lastFulRef;
        }
        StatusMessage = $"Fulfilled {remainingLines.Count} line(s) ({lastFulRef}); stock deducted via ledger.";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task IssueInvoiceForSelectedOrderAsync()
    {
        if (SelectedOrder is null)
        {
            return;
        }
        ErrorMessage = null;
        var res = await _commerce.IssueSalesInvoiceAsync(
            null,
            SelectedOrder.Id,
            SelectedOrder.CurrencyCode,
            SelectedOrder.TotalMinor,
            0);
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Failed to issue invoice.";
            return;
        }
        var soBreakdown = await _businessConfig.ListTaxBreakdownAsync("SALES_ORDER", SelectedOrder.Id);
        if (soBreakdown.IsSuccess && soBreakdown.Data is { Count: > 0 } rows)
        {
            var grouped = rows
                .Where(r => !string.IsNullOrEmpty(r.TaxProfileId))
                .GroupBy(r => new { r.LineId, r.TaxProfileId, r.TaxableMinor, r.CurrencyCode });
            foreach (var g in grouped)
            {
                await _businessConfig.SnapshotTaxBreakdownAsync(
                    "SALES_INVOICE", res.Data.Id, g.Key.LineId, g.Key.TaxProfileId!, g.Key.TaxableMinor, g.Key.CurrencyCode);
            }
        }
        var glSuffix = res.Data.GlPostStatus switch
        {
            "POSTED" => $" GL: {res.Data.GlJournalDocNumber} (POSTED).",
            "SKIPPED" => " GL: skipped (auto-post disabled).",
            "FAILED" => $" GL FAILED: {res.Data.GlError}",
            _ => string.Empty
        };
        if (res.Data.GlPostStatus == "FAILED")
        {
            ErrorMessage = $"Invoice {res.Data.DocNumber} issued, but GL posting failed: {res.Data.GlError}";
        }
        StatusMessage = $"Issued immutable invoice {res.Data.DocNumber}.{glSuffix}";
        await RefreshAsync();
    }

    [RelayCommand]
    private async Task RecordPaymentAsync()
    {
        if (SelectedInvoice is null)
        {
            return;
        }
        ErrorMessage = null;
        if (!decimal.TryParse(PaymentAmountText, out var amount) || amount <= 0)
        {
            ErrorMessage = "Enter a valid positive payment amount.";
            return;
        }
        var extRef = string.IsNullOrWhiteSpace(PaymentReferenceText) ? null : PaymentReferenceText.Trim();
        var res = await _commerce.RecordSalesInvoicePaymentWithGlAsync(
            SelectedInvoice.Id,
            PaymentMethod,
            SelectedInvoice.CurrencyCode,
            (long)Math.Round(amount * 100m),
            extRef,
            Guid.NewGuid().ToString("N"));
        if (!res.IsSuccess || res.Data is null)
        {
            ErrorMessage = res.Error?.Message ?? "Payment failed.";
            return;
        }
        PaymentReferenceText = string.Empty;
        var glSuffix = res.Data.GlPostStatus switch
        {
            "POSTED" => $" | GL: {res.Data.GlJournalDocNumber} (POSTED)",
            "SKIPPED" => " | GL: skipped (auto-post disabled)",
            "FAILED" => $" | GL FAILED: {res.Data.GlError}",
            _ => string.Empty
        };
        if (res.Data.GlPostStatus == "FAILED")
        {
            ErrorMessage = $"Payment recorded (invoice status: {res.Data.InvoiceStatus}), but GL posting failed: {res.Data.GlError}";
        }
        StatusMessage = $"Payment recorded. Invoice status: {res.Data.InvoiceStatus}{glSuffix}.";
        await RefreshAsync();
    }
}

public sealed partial class ReturnLineEditorRow : ObservableObject
{
    [ObservableProperty] private bool _isSelected;
    public string ProductId { get; init; } = "";
    public string Sku { get; init; } = "";
    public string ProductName { get; init; } = "";
    public string FulfilledQtyDisplay { get; init; } = "0";
    public string ReturnedQtyDisplay { get; init; } = "0";
    public string RemainingQtyDisplay { get; init; } = "0";
    public long RemainingReturnableScaled { get; init; }
    public string TraceDisplay { get; init; } = "";
    [ObservableProperty] private string _returnQtyText = "0";
    [ObservableProperty] private string _refundText = "0.00";
    [ObservableProperty] private bool _restock = true;
}
