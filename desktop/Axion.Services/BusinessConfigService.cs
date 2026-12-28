namespace Axion.Services;

/// <summary>
/// Async application service for International Business Profile, Multi-Currency
/// Regional Settings, Extensible Tax Configuration, and Cloud-Readiness Config.
/// </summary>
public sealed class BusinessConfigService
{
    private readonly CatalogService _session;

    public BusinessConfigService(CatalogService session)
    {
        _session = session;
    }

    public Task<CoreResult<BusinessProfileDto>> GetBusinessProfileAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BusinessProfileDto>(new { op = "get_business_profile" }, ct);

    public Task<CoreResult<BusinessProfileDto>> SaveBusinessProfileAsync(
        BusinessProfileDto profile,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BusinessProfileDto>(new
        {
            op = "save_business_profile",
            name = profile.Name,
            legal_name = profile.LegalName,
            tax_registration_id = profile.TaxRegistrationId,
            address_line1 = profile.AddressLine1,
            city = profile.City,
            state_province = profile.StateProvince,
            postal_code = profile.PostalCode,
            country_code = profile.CountryCode,
            phone = profile.Phone,
            email = profile.Email,
            website = profile.Website,
            timezone = profile.Timezone
        }, ct);

    public async Task<CoreResult<RegionalSettingsDto>> GetRegionalSettingsAsync(CancellationToken ct = default)
    {
        var res = await _session.ExecuteCommandAsync<RegionalSettingsDto>(new { op = "get_regional_settings" }, ct);
        if (res.IsSuccess && res.Data is not null)
        {
            ActiveCurrencyContext.Apply(res.Data);
        }
        return res;
    }

    public async Task<CoreResult<RegionalSettingsDto>> SaveRegionalSettingsAsync(
        RegionalSettingsDto settings,
        CancellationToken ct = default)
    {
        var res = await _session.ExecuteCommandAsync<RegionalSettingsDto>(new
        {
            op = "save_regional_settings",
            country_code = settings.CountryCode,
            currency_code = settings.CurrencyCode,
            timezone = settings.Timezone,
            date_format = settings.DateFormat,
            time_format = settings.TimeFormat,
            decimal_separator = settings.DecimalSeparator,
            thousands_separator = settings.ThousandsSeparator,
            measurement_system = settings.MeasurementSystem
        }, ct);
        if (res.IsSuccess && res.Data is not null)
        {
            ActiveCurrencyContext.Apply(res.Data);
        }
        return res;
    }

    public Task<CoreResult<List<TaxProfileDto>>> ListTaxProfilesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<TaxProfileDto>>(new { op = "list_tax_profiles" }, ct);

    public Task<CoreResult<TaxProfileDto>> CreateTaxProfileAsync(
        string regionCode,
        string name,
        bool isInclusive,
        bool isExempt,
        bool isDefault,
        string componentCode,
        string componentLabel,
        long rateBps,
        string? jurisdiction,
        string? hsnSacCode,
        string? countryCode = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<TaxProfileDto>(new
        {
            op = "create_tax_profile",
            region_code = regionCode,
            country_code = string.IsNullOrWhiteSpace(countryCode) ? null : countryCode.Trim().ToUpperInvariant(),
            name,
            is_inclusive = isInclusive,
            is_exempt = isExempt,
            is_default = isDefault,
            components = isExempt
                ? Array.Empty<object>()
                : new object[]
                {
                    new
                    {
                        code = componentCode,
                        label = componentLabel,
                        rate_bps = rateBps,
                        jurisdiction,
                        hsn_sac_code = hsnSacCode
                    }
                }
        }, ct);

    public Task<CoreResult<CloudConfigDto>> GetCloudConfigAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CloudConfigDto>(new { op = "get_cloud_configuration" }, ct);

    public Task<CoreResult<CloudConfigDto>> SaveCloudConfigAsync(
        string operatingMode,
        string? syncEndpointUrl,
        string? tenantId,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CloudConfigDto>(new
        {
            op = "save_cloud_configuration",
            operating_mode = operatingMode,
            sync_endpoint_url = syncEndpointUrl,
            tenant_id = tenantId
        }, ct);

    public Task<CoreResult<List<CountryMetadataDto>>> ListCountriesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CountryMetadataDto>>(new { op = "list_countries" }, ct);

    public Task<CoreResult<List<CurrencyMetadataDto>>> ListCurrenciesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CurrencyMetadataDto>>(new { op = "list_currencies" }, ct);

    public async Task<CoreResult<CountryMetadataDto>> GetCountryMetadataAsync(
        string countryCode,
        CancellationToken ct = default)
    {
        var res = await _session.ExecuteCommandAsync<CountryMetadataDto>(
            new { op = "get_country_metadata", country_code = countryCode }, ct);
        if (res.IsSuccess && res.Data is not null)
        {
            ActiveCurrencyContext.ApplyCountryMetadata(res.Data);
        }
        return res;
    }

    public Task<CoreResult<List<BusinessTaxIdentifierDto>>> ListTaxIdentifiersAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<BusinessTaxIdentifierDto>>(new { op = "list_business_tax_identifiers" }, ct);

    public Task<CoreResult<BusinessTaxIdentifierDto>> SaveTaxIdentifierAsync(
        string? id,
        string identifierType,
        string label,
        string value,
        string? jurisdiction,
        bool isPrimary,
        bool isRequired,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BusinessTaxIdentifierDto>(new
        {
            op = "save_business_tax_identifier",
            id,
            identifier_type = identifierType,
            label,
            value,
            jurisdiction,
            is_primary = isPrimary,
            is_required = isRequired
        }, ct);

    public Task<CoreResult<bool>> DeleteTaxIdentifierAsync(string id, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "delete_business_tax_identifier", id }, ct);

    public Task<CoreResult<TaxCalculationResultDto>> CalculateTaxPreviewAsync(
        string taxProfileId,
        long netAmountMinor,
        string currencyCode,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<TaxCalculationResultDto>(new
        {
            op = "calculate_tax_preview",
            tax_profile_id = taxProfileId,
            net_amount_minor = netAmountMinor,
            currency_code = currencyCode
        }, ct);

    public Task<CoreResult<TaxProfileDto>> CreateMultiComponentTaxProfileAsync(
        string regionCode,
        string name,
        bool isInclusive,
        bool isExempt,
        bool isDefault,
        IReadOnlyList<TaxComponentInputDto> components,
        string? countryCode = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<TaxProfileDto>(new
        {
            op = "create_tax_profile",
            region_code = regionCode,
            country_code = string.IsNullOrWhiteSpace(countryCode) ? null : countryCode.Trim().ToUpperInvariant(),
            name,
            is_inclusive = isInclusive,
            is_exempt = isExempt,
            is_default = isDefault,
            components = isExempt
                ? Array.Empty<object>()
                : components.Select(c => (object)new
                {
                    code = c.Code,
                    label = c.Label,
                    rate_bps = c.RateBps,
                    jurisdiction = c.Jurisdiction,
                    hsn_sac_code = c.HsnSacCode
                }).ToArray()
        }, ct);

    public Task<CoreResult<List<TaxBreakdownLineDto>>> ListTaxBreakdownAsync(
        string documentType,
        string documentId,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<TaxBreakdownLineDto>>(new
        {
            op = "list_tax_breakdown",
            document_type = documentType,
            document_id = documentId
        }, ct);

    public Task<CoreResult<TaxCalculationResultDto>> SnapshotTaxBreakdownAsync(
        string documentType,
        string documentId,
        string lineId,
        string taxProfileId,
        long netAmountMinor,
        string currencyCode,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<TaxCalculationResultDto>(new
        {
            op = "snapshot_tax_breakdown",
            document_type = documentType,
            document_id = documentId,
            line_id = lineId,
            tax_profile_id = taxProfileId,
            net_amount_minor = netAmountMinor,
            currency_code = currencyCode
        }, ct);
}
