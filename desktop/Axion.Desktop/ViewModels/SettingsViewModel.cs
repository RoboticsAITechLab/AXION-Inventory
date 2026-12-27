using System.Collections.ObjectModel;
using System.Globalization;
using Axion.Interop;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Settings &amp; Administration ViewModel: Appearance, Business Profile,
/// Multi-Currency Regional Settings, Tax Configuration, Cloud Readiness,
/// Rust Runtime Diagnostics, and Local Backup.
/// </summary>
public sealed partial class SettingsViewModel : ObservableObject
{
    private readonly Action<string> _onThemeChanged;
    private readonly CommerceService _commerce;
    private readonly BusinessConfigService _config;

    public ObservableCollection<TaxProfileDto> TaxProfiles { get; } = [];

    public string[] SupportedCurrencies { get; } = ["USD", "CAD", "EUR", "GBP", "INR"];
    public string[] SupportedCountries { get; } = ["US", "CA", "DE", "FR", "GB", "IN"];
    public string[] SupportedTimezones { get; } =
    [
        "UTC", "America/New_York", "America/Chicago", "America/Los_Angeles",
        "America/Toronto", "Europe/London", "Europe/Berlin", "Europe/Paris", "Asia/Kolkata"
    ];
    public string[] MeasurementSystems { get; } = ["IMPERIAL", "METRIC"];
    public string[] TaxRegions { get; } = ["US", "CA", "EU", "IN", "CUSTOM"];
    public string[] OperatingModes { get; } = ["DESKTOP_ONLY", "CLOUD_READY"];
    public string[] DocumentPageFormats { get; } = ["A4", "Letter"];

    // Document & Print Settings (persisted via UiSettingsService)
    [ObservableProperty] private string _documentPageFormat = "A4";
    [ObservableProperty] private string _documentLogoPath = "";
    [ObservableProperty] private string _documentFooter = "";
    [ObservableProperty] private string _documentDefaultNotes = "";
    [ObservableProperty] private string _documentBankDetails = "";
    [ObservableProperty] private string _documentTermsAndConditions = "";

    [ObservableProperty] private string _selectedTheme;
    [ObservableProperty] private CoreRuntimeStatus _runtimeStatus;
    [ObservableProperty] private string? _backupStatus;
    [ObservableProperty] private string _configStatus = "Ready";

    // Business Profile
    [ObservableProperty] private string _businessName = "";
    [ObservableProperty] private string _legalName = "";
    [ObservableProperty] private string _taxRegistrationId = "";
    [ObservableProperty] private string _addressLine1 = "";
    [ObservableProperty] private string _city = "";
    [ObservableProperty] private string _stateProvince = "";
    [ObservableProperty] private string _postalCode = "";
    [ObservableProperty] private string _profileCountryCode = "US";
    [ObservableProperty] private string _phone = "";
    [ObservableProperty] private string _email = "";
    [ObservableProperty] private string _website = "";
    [ObservableProperty] private string _timezone = "UTC";

    // Regional & Currency
    [ObservableProperty] private string _currencyCode = "USD";
    [ObservableProperty] private string _dateFormat = "yyyy-MM-dd";
    [ObservableProperty] private string _timeFormat = "HH:mm";
    [ObservableProperty] private string _decimalSeparator = ".";
    [ObservableProperty] private string _thousandsSeparator = ",";
    [ObservableProperty] private string _measurementSystem = "IMPERIAL";

    // Tax Profile Creator
    [ObservableProperty] private string _newTaxRegion = "US";
    [ObservableProperty] private string _newTaxName = "";
    [ObservableProperty] private string _newTaxComponentCode = "SALES_TAX";
    [ObservableProperty] private string _newTaxComponentLabel = "Sales Tax";
    [ObservableProperty] private string _newTaxRatePercent = "0";
    [ObservableProperty] private string _newTaxJurisdiction = "";
    [ObservableProperty] private string _newTaxHsnSac = "";
    [ObservableProperty] private bool _newTaxInclusive;
    [ObservableProperty] private bool _newTaxExempt;
    [ObservableProperty] private bool _newTaxDefault;

    // Cloud Readiness
    [ObservableProperty] private string _operatingMode = "DESKTOP_ONLY";
    [ObservableProperty] private string _syncEndpointUrl = "";
    [ObservableProperty] private string _tenantId = "";

    public SettingsViewModel(Action<string> onThemeChanged, CommerceService commerce, BusinessConfigService config)
    {
        _onThemeChanged = onThemeChanged;
        _commerce = commerce;
        _config = config;
        _selectedTheme = ThemeManager.CurrentTheme;
        _runtimeStatus = CoreRuntimeInfo.CheckRuntime();
        LoadDocumentSettings();
        _ = LoadConfigurationAsync();
    }

    private void LoadDocumentSettings()
    {
        var ui = UiSettingsService.Load();
        DocumentPageFormat = string.Equals(ui.DocumentPageFormat, "Letter", StringComparison.OrdinalIgnoreCase) ? "Letter" : "A4";
        DocumentLogoPath = ui.DocumentLogoPath ?? "";
        DocumentFooter = ui.DocumentFooter ?? "";
        DocumentDefaultNotes = ui.DocumentDefaultNotes ?? "";
        DocumentBankDetails = ui.DocumentBankDetails ?? "";
        DocumentTermsAndConditions = ui.DocumentTermsAndConditions ?? "";
    }

    [RelayCommand]
    private void SaveDocumentSettings()
    {
        var ui = UiSettingsService.Load();
        ui.DocumentPageFormat = string.Equals(DocumentPageFormat, "Letter", StringComparison.OrdinalIgnoreCase) ? "Letter" : "A4";
        ui.DocumentLogoPath = NullIfEmpty(DocumentLogoPath);
        ui.DocumentFooter = NullIfEmpty(DocumentFooter);
        ui.DocumentDefaultNotes = NullIfEmpty(DocumentDefaultNotes);
        ui.DocumentBankDetails = NullIfEmpty(DocumentBankDetails);
        ui.DocumentTermsAndConditions = NullIfEmpty(DocumentTermsAndConditions);
        UiSettingsService.Save(ui);
        ConfigStatus = $"Document & print settings saved ({ui.DocumentPageFormat}).";
    }

    [RelayCommand]
    private void ClearDocumentLogo()
    {
        DocumentLogoPath = "";
        ConfigStatus = "Logo cleared. Click 'Save Document Settings' to persist.";
    }

    partial void OnSelectedThemeChanged(string value)
    {
        ThemeManager.ApplyTheme(value, persist: true);
        _onThemeChanged(value);
    }

    [RelayCommand]
    private async Task LoadConfigurationAsync()
    {
        var profRes = await _config.GetBusinessProfileAsync();
        if (profRes.IsSuccess && profRes.Data is { } p)
        {
            BusinessName = p.Name;
            LegalName = p.LegalName ?? "";
            TaxRegistrationId = p.TaxRegistrationId ?? "";
            AddressLine1 = p.AddressLine1 ?? "";
            City = p.City ?? "";
            StateProvince = p.StateProvince ?? "";
            PostalCode = p.PostalCode ?? "";
            ProfileCountryCode = p.CountryCode;
            Phone = p.Phone ?? "";
            Email = p.Email ?? "";
            Website = p.Website ?? "";
            Timezone = p.Timezone;
        }

        var regRes = await _config.GetRegionalSettingsAsync();
        if (regRes.IsSuccess && regRes.Data is { } r)
        {
            CurrencyCode = r.CurrencyCode;
            DateFormat = r.DateFormat;
            TimeFormat = r.TimeFormat;
            DecimalSeparator = r.DecimalSeparator;
            ThousandsSeparator = r.ThousandsSeparator;
            MeasurementSystem = r.MeasurementSystem;
            Timezone = r.Timezone;
            ProfileCountryCode = r.CountryCode;
        }

        var taxRes = await _config.ListTaxProfilesAsync();
        if (taxRes.IsSuccess && taxRes.Data is { } taxes)
        {
            TaxProfiles.Clear();
            foreach (var t in taxes) { TaxProfiles.Add(t); }
        }

        var cloudRes = await _config.GetCloudConfigAsync();
        if (cloudRes.IsSuccess && cloudRes.Data is { } c)
        {
            OperatingMode = c.OperatingMode;
            SyncEndpointUrl = c.SyncEndpointUrl ?? "";
            TenantId = c.TenantId ?? "";
        }

        ConfigStatus = $"Active currency: {ActiveCurrencyContext.CurrencyCode} ({ActiveCurrencyContext.CurrencySymbol}) | Timezone: {ActiveCurrencyContext.Timezone}";
    }

    [RelayCommand]
    private async Task SaveBusinessProfileAsync()
    {
        var res = await _config.SaveBusinessProfileAsync(new BusinessProfileDto
        {
            Name = BusinessName.Trim(),
            LegalName = NullIfEmpty(LegalName),
            TaxRegistrationId = NullIfEmpty(TaxRegistrationId),
            AddressLine1 = NullIfEmpty(AddressLine1),
            City = NullIfEmpty(City),
            StateProvince = NullIfEmpty(StateProvince),
            PostalCode = NullIfEmpty(PostalCode),
            CountryCode = ProfileCountryCode.Trim(),
            Phone = NullIfEmpty(Phone),
            Email = NullIfEmpty(Email),
            Website = NullIfEmpty(Website),
            Timezone = Timezone.Trim()
        });
        ConfigStatus = res.IsSuccess ? "Business profile saved." : (res.Error?.Message ?? "Failed to save profile.");
    }

    [RelayCommand]
    private async Task SaveRegionalSettingsAsync()
    {
        var res = await _config.SaveRegionalSettingsAsync(new RegionalSettingsDto
        {
            CountryCode = ProfileCountryCode.Trim(),
            CurrencyCode = CurrencyCode.Trim(),
            Timezone = Timezone.Trim(),
            DateFormat = DateFormat.Trim(),
            TimeFormat = TimeFormat.Trim(),
            DecimalSeparator = DecimalSeparator.Trim(),
            ThousandsSeparator = ThousandsSeparator,
            MeasurementSystem = MeasurementSystem.Trim()
        });
        ConfigStatus = res.IsSuccess
            ? $"Currency & regional settings saved ({res.Data?.CurrencyCode} / {res.Data?.CurrencySymbol})."
            : (res.Error?.Message ?? "Failed to save regional settings.");
    }

    [RelayCommand]
    private async Task CreateTaxProfileAsync()
    {
        if (!decimal.TryParse(NewTaxRatePercent.Trim(), NumberStyles.Number, CultureInfo.InvariantCulture, out var pct) || pct < 0 || pct > 100)
        {
            ConfigStatus = "Enter a valid tax rate percentage (0–100).";
            return;
        }
        var bps = (long)Math.Round(pct * 100m, MidpointRounding.AwayFromZero);
        var res = await _config.CreateTaxProfileAsync(
            NewTaxRegion,
            NewTaxName.Trim(),
            NewTaxInclusive,
            NewTaxExempt,
            NewTaxDefault,
            NewTaxComponentCode.Trim(),
            NewTaxComponentLabel.Trim(),
            bps,
            NullIfEmpty(NewTaxJurisdiction),
            NullIfEmpty(NewTaxHsnSac));
        if (!res.IsSuccess)
        {
            ConfigStatus = res.Error?.Message ?? "Failed to create tax profile.";
            return;
        }
        NewTaxName = "";
        ConfigStatus = $"Tax profile '{res.Data?.Name}' created.";
        await LoadConfigurationAsync();
    }

    [RelayCommand]
    private async Task SaveCloudConfigAsync()
    {
        var res = await _config.SaveCloudConfigAsync(
            OperatingMode,
            NullIfEmpty(SyncEndpointUrl),
            NullIfEmpty(TenantId));
        ConfigStatus = res.IsSuccess
            ? $"Cloud readiness mode saved: {res.Data?.OperatingMode} (local offline mode unaffected)."
            : (res.Error?.Message ?? "Failed to save cloud configuration.");
    }

    private static string? NullIfEmpty(string value) =>
        string.IsNullOrWhiteSpace(value) ? null : value.Trim();

    [RelayCommand] private void SetLightTheme() => SelectedTheme = "Light";
    [RelayCommand] private void SetDarkTheme() => SelectedTheme = "Dark";
    [RelayCommand] private void RefreshDiagnostics() => RuntimeStatus = CoreRuntimeInfo.CheckRuntime();

    public async Task CreateBackupAsync(string destPath)
    {
        var res = await _commerce.CreateBackupAsync(destPath);
        BackupStatus = res.IsSuccess && res.Data is not null
            ? $"Verified backup saved ({res.Data.SizeBytes} bytes)\nSHA-256: {res.Data.Sha256}"
            : $"Backup failed: {res.Error?.Message}";
    }

    public async Task VerifyBackupAsync(string path)
    {
        var res = await _commerce.VerifyBackupAsync(path);
        BackupStatus = res.IsSuccess && res.Data is not null
            ? $"Backup OK ({res.Data.SizeBytes} bytes)\nSHA-256: {res.Data.Sha256}"
            : $"Verification failed: {res.Error?.Message}";
    }
}
