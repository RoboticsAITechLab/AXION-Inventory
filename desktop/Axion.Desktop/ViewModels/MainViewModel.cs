using Axion.Interop;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Root shell ViewModel owning navigation state, theme toggle, sidebar collapse, and core status.
/// </summary>
public sealed partial class MainViewModel : ObservableObject, IDisposable
{
    private readonly DashboardViewModel _dashboard;
    private readonly CatalogService _catalogService = new();
    private readonly InventoryService _inventoryService;
    private readonly CommerceService _commerceService;
    private readonly AccountingService _accountingService;
    private readonly SecurityService _securityService;
    private readonly DataProtectionService _dataProtectionService;
    private readonly OperationsService _operationsService;
    private readonly BusinessConfigService _businessConfigService;
    private readonly ProductImageService _imageService = new();
    private readonly ProductsViewModel _products;
    private readonly InventoryViewModel _inventory;
    private readonly SuppliersViewModel _suppliers;
    private readonly CustomersViewModel _customers;
    private readonly PurchasesViewModel _purchases;
    private readonly SalesViewModel _sales;
    private readonly ReportsViewModel _reports;
    private readonly AccountingViewModel _accounting;
    private readonly SecurityViewModel _security;
    private readonly DataProtectionViewModel _dataProtection;
    private readonly OperationsViewModel _operations;
    private readonly HelpGuideViewModel _helpGuide = new();
    private readonly SettingsViewModel _settings;

    [ObservableProperty]
    private object _currentPage;

    [ObservableProperty]
    private string _currentPageTitle = "Dashboard";

    [ObservableProperty]
    private string _currentBreadcrumb = "Home / Dashboard";

    [ObservableProperty]
    private string _activeRoute = "Dashboard";

    [ObservableProperty]
    private bool _isSidebarExpanded = true;

    [ObservableProperty]
    private string _currentTheme = ThemeManager.CurrentTheme;

    [ObservableProperty]
    private CoreRuntimeStatus _runtimeStatus;

    public MainViewModel()
    {
        _inventoryService = new InventoryService(_catalogService);
        _commerceService = new CommerceService(_catalogService);
        _accountingService = new AccountingService(_catalogService);
        _securityService = new SecurityService(_catalogService);
        _dataProtectionService = new DataProtectionService(_catalogService);
        _operationsService = new OperationsService(_catalogService);
        _businessConfigService = new BusinessConfigService(_catalogService);
        _dashboard = new DashboardViewModel(_inventoryService, _commerceService, _businessConfigService);
        _products = new ProductsViewModel(_catalogService, _imageService);
        _inventory = new InventoryViewModel(_inventoryService, _catalogService);
        _suppliers = new SuppliersViewModel(_commerceService, _catalogService);
        _customers = new CustomersViewModel(_commerceService);
        _purchases = new PurchasesViewModel(_commerceService, _catalogService, _businessConfigService);
        _sales = new SalesViewModel(_commerceService, _catalogService, _businessConfigService);
        _reports = new ReportsViewModel(_commerceService, _inventoryService, _operationsService, _accountingService);
        _accounting = new AccountingViewModel(_accountingService);
        _security = new SecurityViewModel(_securityService);
        _dataProtection = new DataProtectionViewModel(_dataProtectionService);
        _operations = new OperationsViewModel(_operationsService, _catalogService);
        _settings = new SettingsViewModel(theme => CurrentTheme = theme, _commerceService, _businessConfigService, _accountingService);
        _runtimeStatus = CoreRuntimeInfo.CheckRuntime();
        _currentPage = _dashboard;
    }

    public double SidebarWidth => IsSidebarExpanded ? 230 : 68;

    partial void OnIsSidebarExpandedChanged(bool value) => OnPropertyChanged(nameof(SidebarWidth));

    [RelayCommand]
    private void ToggleSidebar() => IsSidebarExpanded = !IsSidebarExpanded;

    [RelayCommand]
    private void ToggleTheme()
    {
        var next = CurrentTheme == "Dark" ? "Light" : "Dark";
        ThemeManager.ApplyTheme(next, persist: true);
        CurrentTheme = next;
        _settings.SelectedTheme = next;
    }

    [RelayCommand]
    private void Navigate(string route)
    {
        ActiveRoute = route;
        CurrentPageTitle = route == "Help" ? "Help & Support" : route;
        CurrentBreadcrumb = $"Home / {CurrentPageTitle}";

        CurrentPage = route switch
        {
            "Dashboard" => _dashboard,
            "Settings" => _settings,
            "Products" => _products,
            "Inventory" => _inventory,
            "Warehouses" => _operations,
            "Purchases" => _purchases,
            "Sales" => _sales,
            "Customers" => _customers,
            "Suppliers" => _suppliers,
            "Reports" => _reports,
            "Accounting" => _accounting,
            "Security" => _security,
            "DataProtection" => _dataProtection,
            "Help" => _helpGuide,
            _ => _dashboard
        };

        if (route == "Accounting")
        {
            _ = _accounting.RefreshOnNavigateAsync();
        }
    }

    public void Dispose() => _catalogService.Dispose();
}
