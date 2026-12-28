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
    private readonly AccountingService? _accounting;
    private bool _isLoadingAutoPostGl;

    public ObservableCollection<TaxProfileDto> TaxProfiles { get; } = [];
    public ObservableCollection<CountryMetadataDto> AllCountries { get; } = [];
    public ObservableCollection<CountryMetadataDto> FilteredCountries { get; } = [];
    public ObservableCollection<CurrencyMetadataDto> AllCurrencies { get; } = [];
    public ObservableCollection<CurrencyMetadataDto> FilteredCurrencies { get; } = [];
    public ObservableCollection<TaxIdTypeMetadataDto> AvailableTaxIdTypes { get; } = [];
    public ObservableCollection<BusinessTaxIdentifierDto> TaxIdentifiers { get; } = [];

    public string[] SupportedCurrencies { get; } = ["USD", "CAD", "EUR", "GBP", "INR", "AUD", "NZD", "SGD", "JPY", "CHF", "MXN", "KWD"];
    public string[] SupportedCountries { get; } = ["US", "CA", "MX", "GB", "DE", "FR", "IN", "AU", "NZ", "SG", "JP", "CH"];
    public ObservableCollection<string> SupportedTimezones { get; } =
    [
        "UTC", "America/New_York", "America/Chicago", "America/Denver", "America/Los_Angeles",
        "America/Toronto", "America/Vancouver", "Europe/London", "Europe/Berlin", "Europe/Paris",
        "Europe/Zurich", "Asia/Kolkata", "Asia/Singapore", "Asia/Tokyo", "Asia/Dubai",
        "Australia/Sydney", "Pacific/Auckland"
    ];
    public string[] MeasurementSystems { get; } = ["IMPERIAL", "METRIC"];
    public string[] TaxRegions { get; } = ["US", "CA", "EU", "IN", "CUSTOM"];
    public string[] OperatingModes { get; } = ["DESKTOP_ONLY", "CLOUD_READY"];
    public string[] DocumentPageFormats { get; } = ["A4", "Letter"];

    // Searchable selectors & contextual metadata (Phase 2)
    [ObservableProperty] private string _countrySearchText = "";
    [ObservableProperty] private CountryMetadataDto? _selectedCountry;
    [ObservableProperty] private string _currencySearchText = "";
    [ObservableProperty] private CurrencyMetadataDto? _selectedCurrency;
    [ObservableProperty] private string _activeTaxRegimeDisplay = "Custom Tax Regime";
    [ObservableProperty] private string _activeTaxIdLabel = "Tax Registration ID";
    [ObservableProperty] private string _activeSubdivisionLabel = "State / Province";
    [ObservableProperty] private string _activePostalLabel = "Postal / ZIP Code";
    [ObservableProperty] private string _activePhoneDialCode = "";
    [ObservableProperty] private string _activeAddressFormatHint = "";
    [ObservableProperty] private string _sampleCurrencyPreview = "$1,234.56";
    [ObservableProperty] private string _sampleDatePreview = "";

    // Universal Business Tax Identifiers CRUD (Phase 2)
    [ObservableProperty] private TaxIdTypeMetadataDto? _selectedTaxIdType;
    [ObservableProperty] private string _newTaxIdType = "TAX_ID";
    [ObservableProperty] private string _newTaxIdLabel = "";
    [ObservableProperty] private string _newTaxIdValue = "";
    [ObservableProperty] private string _newTaxIdJurisdiction = "";
    [ObservableProperty] private bool _newTaxIdPrimary = true;
    [ObservableProperty] private bool _newTaxIdRequired;
    [ObservableProperty] private BusinessTaxIdentifierDto? _selectedTaxIdentifier;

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
    [ObservableProperty] private string _newTaxCountryCode = "US";
    [ObservableProperty] private string _newTaxName = "";
    [ObservableProperty] private string _newTaxComponentCode = "SALES_TAX";
    [ObservableProperty] private string _newTaxComponentLabel = "Sales Tax";
    [ObservableProperty] private string _newTaxRatePercent = "0";
    [ObservableProperty] private string _newTaxJurisdiction = "";
    [ObservableProperty] private string _newTaxHsnSac = "";
    [ObservableProperty] private bool _newTaxInclusive;
    [ObservableProperty] private bool _newTaxExempt;
    [ObservableProperty] private bool _newTaxDefault;
    [ObservableProperty] private bool _autoPostGl = true;

    // Cloud Readiness
    [ObservableProperty] private string _operatingMode = "DESKTOP_ONLY";
    [ObservableProperty] private string _syncEndpointUrl = "";
    [ObservableProperty] private string _tenantId = "";

    public SettingsViewModel(Action<string> onThemeChanged, CommerceService commerce, BusinessConfigService config, AccountingService? accounting = null)
    {
        _onThemeChanged = onThemeChanged;
        _commerce = commerce;
        _config = config;
        _accounting = accounting;
        _selectedTheme = ThemeManager.CurrentTheme;
        _runtimeStatus = CoreRuntimeInfo.CheckRuntime();
        LoadDocumentSettings();
        _ = LoadConfigurationAsync();
    }

    partial void OnAutoPostGlChanged(bool value) => _ = SaveAutoPostGlAsync(value);

    private async Task SaveAutoPostGlAsync(bool value)
    {
        if (_accounting is null || _isLoadingAutoPostGl) { return; }
        var res = await _accounting.SaveAccountingSettingsAsync(value);
        if (!res.IsSuccess)
        {
            ConfigStatus = res.Error?.Message ?? "Failed to update Auto-Post GL setting.";
        }
        else
        {
            ConfigStatus = value
                ? "Auto-post invoices to General Ledger: ENABLED."
                : "Auto-post invoices to General Ledger: DISABLED (invoices can still be posted manually).";
        }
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

    partial void OnCountrySearchTextChanged(string value) => ApplyCountryFilter();

    partial void OnCurrencySearchTextChanged(string value) => ApplyCurrencyFilter();

    partial void OnSelectedCountryChanged(CountryMetadataDto? value)
    {
        if (value is null) { return; }
        ProfileCountryCode = value.Code;
        ApplyCountryMetadataContext(value);
        // Merge country timezones into dropdown without removing user's custom entry
        foreach (var tz in value.SupportedTimezones)
        {
            if (!SupportedTimezones.Contains(tz)) { SupportedTimezones.Add(tz); }
        }
    }

    partial void OnSelectedCurrencyChanged(CurrencyMetadataDto? value)
    {
        if (value is null) { return; }
        CurrencyCode = value.Code;
        UpdateFormattingPreviews();
    }

    partial void OnSelectedTaxIdTypeChanged(TaxIdTypeMetadataDto? value)
    {
        if (value is null) { return; }
        NewTaxIdType = value.Code;
        NewTaxIdLabel = value.Label;
        NewTaxIdRequired = value.CommonlyRequired;
    }

    partial void OnDateFormatChanged(string value) => UpdateFormattingPreviews();
    partial void OnDecimalSeparatorChanged(string value) => UpdateFormattingPreviews();
    partial void OnThousandsSeparatorChanged(string value) => UpdateFormattingPreviews();

    private void ApplyCountryFilter()
    {
        var q = CountrySearchText.Trim();
        FilteredCountries.Clear();
        foreach (var c in AllCountries)
        {
            if (string.IsNullOrEmpty(q)
                || c.Code.Contains(q, StringComparison.OrdinalIgnoreCase)
                || c.Name.Contains(q, StringComparison.OrdinalIgnoreCase)
                || c.Region.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                FilteredCountries.Add(c);
            }
        }
    }

    private void ApplyCurrencyFilter()
    {
        var q = CurrencySearchText.Trim();
        FilteredCurrencies.Clear();
        foreach (var cur in AllCurrencies)
        {
            if (string.IsNullOrEmpty(q)
                || cur.Code.Contains(q, StringComparison.OrdinalIgnoreCase)
                || cur.Name.Contains(q, StringComparison.OrdinalIgnoreCase)
                || cur.Symbol.Contains(q, StringComparison.OrdinalIgnoreCase))
            {
                FilteredCurrencies.Add(cur);
            }
        }
    }

    private void ApplyCountryMetadataContext(CountryMetadataDto meta)
    {
        ActiveTaxRegimeDisplay = $"{meta.TaxRegimeName} ({meta.TaxRegimeCode})";
        ActiveTaxIdLabel = meta.PrimaryTaxIdLabel;
        ActiveSubdivisionLabel = meta.SubdivisionLabel;
        ActivePostalLabel = meta.PostalCodeLabel;
        ActivePhoneDialCode = meta.PhoneDialCode;
        ActiveAddressFormatHint = meta.AddressFormat.Replace("\n", " | ");

        AvailableTaxIdTypes.Clear();
        foreach (var t in meta.TaxIdTypes) { AvailableTaxIdTypes.Add(t); }
        AvailableTaxIdTypes.Add(new TaxIdTypeMetadataDto
        {
            Code = "CUSTOM",
            Label = "Custom Tax Identifier",
            CommonlyRequired = false,
            FormatHint = "Any tax authority ID"
        });
        SelectedTaxIdType = AvailableTaxIdTypes.FirstOrDefault();
    }

    private void UpdateFormattingPreviews()
    {
        try
        {
            var cur = AllCurrencies.FirstOrDefault(c => string.Equals(c.Code, CurrencyCode, StringComparison.OrdinalIgnoreCase));
            var exp = cur?.MinorUnitExponent ?? ActiveCurrencyContext.MinorUnitExponent;
            var sym = cur?.Symbol ?? ActiveCurrencyContext.CurrencySymbol;
            var nfi = new NumberFormatInfo
            {
                NumberDecimalDigits = exp,
                NumberDecimalSeparator = string.IsNullOrEmpty(DecimalSeparator) ? "." : DecimalSeparator,
                NumberGroupSeparator = ThousandsSeparator ?? ","
            };
            var sampleVal = exp == 0 ? 12345m : (exp == 3 ? 1234.567m : 1234.56m);
            SampleCurrencyPreview = $"{sym}{sampleVal.ToString("N", nfi)}";
            SampleDatePreview = DateTime.Now.ToString(string.IsNullOrWhiteSpace(DateFormat) ? "yyyy-MM-dd" : DateFormat, CultureInfo.InvariantCulture);
        }
        catch
        {
            SampleDatePreview = DateFormat;
        }
    }

    [RelayCommand]
    private void ApplySuggestedCountryDefaults()
    {
        if (SelectedCountry is null)
        {
            ConfigStatus = "Select a country first to apply suggested defaults.";
            return;
        }
        var m = SelectedCountry;
        CurrencyCode = m.DefaultCurrency;
        SelectedCurrency = AllCurrencies.FirstOrDefault(c => string.Equals(c.Code, m.DefaultCurrency, StringComparison.OrdinalIgnoreCase));
        Timezone = m.DefaultTimezone;
        DateFormat = m.DateFormat;
        TimeFormat = m.TimeFormat;
        DecimalSeparator = m.DecimalSeparator;
        ThousandsSeparator = m.ThousandsSeparator;
        MeasurementSystem = m.MeasurementSystem;
        UpdateFormattingPreviews();
        ConfigStatus = $"Suggested defaults applied for {m.Name} ({m.DefaultCurrency}, {m.DefaultTimezone}). Click Save to persist. Historical documents are never modified.";
    }

    [RelayCommand]
    private async Task LoadConfigurationAsync()
    {
        var warnings = new List<string>();
        var countriesRes = await _config.ListCountriesAsync();
        if (countriesRes.IsSuccess && countriesRes.Data is { } countries)
        {
            AllCountries.Clear();
            foreach (var country in countries) { AllCountries.Add(country); }
            ApplyCountryFilter();
        }
        else if (!countriesRes.IsSuccess)
        {
            warnings.Add($"Countries unavailable: {countriesRes.Error?.Message ?? "core error"}");
        }

        var currenciesRes = await _config.ListCurrenciesAsync();
        if (currenciesRes.IsSuccess && currenciesRes.Data is { } currencies)
        {
            AllCurrencies.Clear();
            foreach (var cur in currencies) { AllCurrencies.Add(cur); }
            ApplyCurrencyFilter();
        }
        else if (!currenciesRes.IsSuccess)
        {
            warnings.Add($"Currencies unavailable: {currenciesRes.Error?.Message ?? "core error"}");
        }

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

        SelectedCountry = AllCountries.FirstOrDefault(c => string.Equals(c.Code, ProfileCountryCode, StringComparison.OrdinalIgnoreCase));
        if (SelectedCountry is not null)
        {
            ApplyCountryMetadataContext(SelectedCountry);
            ActiveCurrencyContext.ApplyCountryMetadata(SelectedCountry);
        }
        SelectedCurrency = AllCurrencies.FirstOrDefault(c => string.Equals(c.Code, CurrencyCode, StringComparison.OrdinalIgnoreCase));

        var taxRes = await _config.ListTaxProfilesAsync();
        if (taxRes.IsSuccess && taxRes.Data is { } taxes)
        {
            TaxProfiles.Clear();
            foreach (var t in taxes) { TaxProfiles.Add(t); }
        }

        if (_accounting is not null)
        {
            var acctCfgRes = await _accounting.GetAccountingSettingsAsync();
            if (acctCfgRes.IsSuccess && acctCfgRes.Data is not null)
            {
                _isLoadingAutoPostGl = true;
                try { AutoPostGl = acctCfgRes.Data.AutoPostGl; }
                finally { _isLoadingAutoPostGl = false; }
            }
        }
        if (!string.IsNullOrWhiteSpace(ProfileCountryCode))
        {
            NewTaxCountryCode = ProfileCountryCode;
        }

        var idRes = await _config.ListTaxIdentifiersAsync();
        if (idRes.IsSuccess && idRes.Data is { } ids)
        {
            TaxIdentifiers.Clear();
            foreach (var item in ids) { TaxIdentifiers.Add(item); }
        }

        var cloudRes = await _config.GetCloudConfigAsync();
        if (cloudRes.IsSuccess && cloudRes.Data is { } c)
        {
            OperatingMode = c.OperatingMode;
            SyncEndpointUrl = c.SyncEndpointUrl ?? "";
            TenantId = c.TenantId ?? "";
        }

        UpdateFormattingPreviews();
        var summary = $"Country: {ProfileCountryCode} | Currency: {ActiveCurrencyContext.CurrencyCode} ({ActiveCurrencyContext.CurrencySymbol}) | Tax Regime: {ActiveTaxRegimeDisplay} | Timezone: {ActiveCurrencyContext.Timezone}";
        ConfigStatus = warnings.Count > 0 ? $"{summary} — WARNING: {string.Join("; ", warnings)}" : summary;
    }

    [RelayCommand]
    private async Task SaveTaxIdentifierAsync()
    {
        if (string.IsNullOrWhiteSpace(NewTaxIdValue))
        {
            ConfigStatus = "Enter a tax identifier value.";
            return;
        }
        var label = string.IsNullOrWhiteSpace(NewTaxIdLabel) ? NewTaxIdType : NewTaxIdLabel.Trim();
        var res = await _config.SaveTaxIdentifierAsync(
            null,
            NewTaxIdType.Trim(),
            label,
            NewTaxIdValue.Trim(),
            NullIfEmpty(NewTaxIdJurisdiction),
            NewTaxIdPrimary,
            NewTaxIdRequired);
        if (!res.IsSuccess)
        {
            ConfigStatus = res.Error?.Message ?? "Failed to save tax identifier.";
            return;
        }
        NewTaxIdValue = "";
        NewTaxIdJurisdiction = "";
        ConfigStatus = $"Saved tax identifier '{res.Data?.Label}'.";
        var idRes = await _config.ListTaxIdentifiersAsync();
        if (idRes.IsSuccess && idRes.Data is { } ids)
        {
            TaxIdentifiers.Clear();
            foreach (var item in ids) { TaxIdentifiers.Add(item); }
        }
        if (NewTaxIdPrimary)
        {
            TaxRegistrationId = res.Data?.Value ?? TaxRegistrationId;
        }
    }

    [RelayCommand]
    private async Task DeleteTaxIdentifierAsync()
    {
        if (SelectedTaxIdentifier is null)
        {
            ConfigStatus = "Select a tax identifier row to remove.";
            return;
        }
        var res = await _config.DeleteTaxIdentifierAsync(SelectedTaxIdentifier.Id);
        if (!res.IsSuccess)
        {
            ConfigStatus = res.Error?.Message ?? "Failed to remove tax identifier.";
            return;
        }
        ConfigStatus = $"Removed tax identifier '{SelectedTaxIdentifier.Label}'.";
        TaxIdentifiers.Remove(SelectedTaxIdentifier);
        SelectedTaxIdentifier = null;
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
            NullIfEmpty(NewTaxHsnSac),
            NullIfEmpty(NewTaxCountryCode));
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
