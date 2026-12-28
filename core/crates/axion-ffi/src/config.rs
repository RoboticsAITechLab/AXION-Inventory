//! Part 1 FFI router for Business Profile, Multi-Currency Regional Settings,
//! Extensible Tax Configuration, and Cloud-Readiness Configuration.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::{ComputedTaxComponent, EntityId, TaxCalculationResult};
use axion_storage::{
    BusinessProfileRecord, BusinessTaxIdentifierInput, BusinessTaxIdentifierRecord,
    CloudConfigRecord, CountryMetadata, CurrencyMetadata, Database, RegionalSettingsRecord,
    TaxBreakdownLineRecord, TaxComponentInput, TaxComponentRecord, TaxIdTypeMetadata,
    TaxProfileRecord, calculate_tax_preview, create_tax_profile_with_country,
    delete_business_tax_identifier, find_country, get_business_profile, get_cloud_configuration,
    get_regional_settings, list_business_tax_identifiers, list_countries, list_currencies,
    list_tax_breakdown_for_document, list_tax_profiles, save_business_profile,
    save_business_tax_identifier, save_cloud_configuration, save_regional_settings,
    snapshot_tax_breakdown_for_line,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum ConfigCommand {
    GetBusinessProfile,
    SaveBusinessProfile {
        name: String,
        legal_name: Option<String>,
        tax_registration_id: Option<String>,
        address_line1: Option<String>,
        city: Option<String>,
        state_province: Option<String>,
        postal_code: Option<String>,
        country_code: String,
        phone: Option<String>,
        email: Option<String>,
        website: Option<String>,
        timezone: String,
    },
    GetRegionalSettings,
    SaveRegionalSettings {
        country_code: String,
        currency_code: String,
        timezone: String,
        date_format: String,
        time_format: String,
        decimal_separator: String,
        thousands_separator: String,
        measurement_system: String,
    },
    ListTaxProfiles,
    CreateTaxProfile {
        region_code: String,
        #[serde(default)]
        country_code: Option<String>,
        name: String,
        #[serde(default)]
        is_inclusive: bool,
        #[serde(default)]
        is_exempt: bool,
        #[serde(default)]
        is_default: bool,
        components: Vec<TaxComponentReq>,
    },
    GetCloudConfiguration,
    SaveCloudConfiguration {
        operating_mode: String,
        sync_endpoint_url: Option<String>,
        tenant_id: Option<String>,
    },
    ListCountries,
    ListCurrencies,
    GetCountryMetadata {
        country_code: String,
    },
    ListBusinessTaxIdentifiers,
    SaveBusinessTaxIdentifier {
        id: Option<String>,
        identifier_type: String,
        label: String,
        value: String,
        jurisdiction: Option<String>,
        #[serde(default)]
        is_primary: bool,
        #[serde(default)]
        is_required: bool,
    },
    DeleteBusinessTaxIdentifier {
        id: String,
    },
    CalculateTaxPreview {
        tax_profile_id: String,
        net_amount_minor: i64,
        currency_code: String,
    },
    ListTaxBreakdown {
        document_type: String,
        document_id: String,
    },
    SnapshotTaxBreakdown {
        document_type: String,
        document_id: String,
        line_id: String,
        tax_profile_id: String,
        net_amount_minor: i64,
        currency_code: String,
    },
}

#[derive(Deserialize)]
struct TaxComponentReq {
    code: String,
    label: String,
    rate_bps: i64,
    jurisdiction: Option<String>,
    hsn_sac_code: Option<String>,
}

#[derive(Serialize)]
struct BusinessProfileDto {
    business_id: String,
    name: String,
    legal_name: Option<String>,
    tax_registration_id: Option<String>,
    address_line1: Option<String>,
    city: Option<String>,
    state_province: Option<String>,
    postal_code: Option<String>,
    country_code: String,
    phone: Option<String>,
    email: Option<String>,
    website: Option<String>,
    logo_ref: Option<String>,
    default_currency: String,
    timezone: String,
}

impl From<BusinessProfileRecord> for BusinessProfileDto {
    fn from(r: BusinessProfileRecord) -> Self {
        Self {
            business_id: r.business_id,
            name: r.name,
            legal_name: r.legal_name,
            tax_registration_id: r.tax_registration_id,
            address_line1: r.address_line1,
            city: r.city,
            state_province: r.state_province,
            postal_code: r.postal_code,
            country_code: r.country_code,
            phone: r.phone,
            email: r.email,
            website: r.website,
            logo_ref: r.logo_ref,
            default_currency: r.default_currency,
            timezone: r.timezone,
        }
    }
}

#[derive(Serialize)]
struct RegionalSettingsDto {
    country_code: String,
    currency_code: String,
    currency_symbol: String,
    minor_unit_exponent: u8,
    timezone: String,
    date_format: String,
    time_format: String,
    decimal_separator: String,
    thousands_separator: String,
    measurement_system: String,
}

impl From<RegionalSettingsRecord> for RegionalSettingsDto {
    fn from(r: RegionalSettingsRecord) -> Self {
        Self {
            country_code: r.country_code,
            currency_code: r.currency_code,
            currency_symbol: r.currency_symbol,
            minor_unit_exponent: r.minor_unit_exponent,
            timezone: r.timezone,
            date_format: r.date_format,
            time_format: r.time_format,
            decimal_separator: r.decimal_separator,
            thousands_separator: r.thousands_separator,
            measurement_system: r.measurement_system,
        }
    }
}

#[derive(Serialize)]
struct TaxComponentDto {
    id: String,
    code: String,
    label: String,
    rate_bps: i64,
    jurisdiction: Option<String>,
    hsn_sac_code: Option<String>,
}

impl From<TaxComponentRecord> for TaxComponentDto {
    fn from(r: TaxComponentRecord) -> Self {
        Self {
            id: r.id,
            code: r.code,
            label: r.label,
            rate_bps: r.rate_bps,
            jurisdiction: r.jurisdiction,
            hsn_sac_code: r.hsn_sac_code,
        }
    }
}

#[derive(Serialize)]
struct TaxProfileDto {
    id: String,
    region_code: String,
    country_code: Option<String>,
    name: String,
    is_inclusive: bool,
    is_exempt: bool,
    is_default: bool,
    is_active: bool,
    components: Vec<TaxComponentDto>,
}

impl From<TaxProfileRecord> for TaxProfileDto {
    fn from(r: TaxProfileRecord) -> Self {
        Self {
            id: r.id,
            region_code: r.region_code,
            country_code: r.country_code,
            name: r.name,
            is_inclusive: r.is_inclusive,
            is_exempt: r.is_exempt,
            is_default: r.is_default,
            is_active: r.is_active,
            components: r
                .components
                .into_iter()
                .map(TaxComponentDto::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct CloudConfigDto {
    operating_mode: String,
    sync_endpoint_url: Option<String>,
    tenant_id: Option<String>,
    version: i64,
}

impl From<CloudConfigRecord> for CloudConfigDto {
    fn from(r: CloudConfigRecord) -> Self {
        Self {
            operating_mode: r.operating_mode,
            sync_endpoint_url: r.sync_endpoint_url,
            tenant_id: r.tenant_id,
            version: r.version,
        }
    }
}

#[derive(Serialize)]
struct TaxIdTypeMetadataDto {
    code: &'static str,
    label: &'static str,
    commonly_required: bool,
    format_hint: &'static str,
}

impl From<&TaxIdTypeMetadata> for TaxIdTypeMetadataDto {
    fn from(m: &TaxIdTypeMetadata) -> Self {
        Self {
            code: m.code,
            label: m.label,
            commonly_required: m.commonly_required,
            format_hint: m.format_hint,
        }
    }
}

#[derive(Serialize)]
struct CountryMetadataDto {
    code: &'static str,
    name: &'static str,
    region: &'static str,
    default_currency: &'static str,
    default_timezone: &'static str,
    supported_timezones: &'static [&'static str],
    date_format: &'static str,
    time_format: &'static str,
    decimal_separator: &'static str,
    thousands_separator: &'static str,
    measurement_system: &'static str,
    phone_dial_code: &'static str,
    address_format: &'static str,
    subdivision_label: &'static str,
    postal_code_label: &'static str,
    tax_regime_code: &'static str,
    tax_regime_name: &'static str,
    primary_tax_id_type: &'static str,
    primary_tax_id_label: &'static str,
    tax_id_types: Vec<TaxIdTypeMetadataDto>,
}

impl From<&CountryMetadata> for CountryMetadataDto {
    fn from(m: &CountryMetadata) -> Self {
        Self {
            code: m.code,
            name: m.name,
            region: m.region,
            default_currency: m.default_currency,
            default_timezone: m.default_timezone,
            supported_timezones: m.supported_timezones,
            date_format: m.date_format,
            time_format: m.time_format,
            decimal_separator: m.decimal_separator,
            thousands_separator: m.thousands_separator,
            measurement_system: m.measurement_system,
            phone_dial_code: m.phone_dial_code,
            address_format: m.address_format,
            subdivision_label: m.subdivision_label,
            postal_code_label: m.postal_code_label,
            tax_regime_code: m.tax_regime_code,
            tax_regime_name: m.tax_regime_name,
            primary_tax_id_type: m.primary_tax_id_type,
            primary_tax_id_label: m.primary_tax_id_label,
            tax_id_types: m
                .tax_id_types
                .iter()
                .map(TaxIdTypeMetadataDto::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct CurrencyMetadataDto {
    code: &'static str,
    name: &'static str,
    symbol: &'static str,
    minor_unit_exponent: u8,
}

impl From<&CurrencyMetadata> for CurrencyMetadataDto {
    fn from(m: &CurrencyMetadata) -> Self {
        Self {
            code: m.code,
            name: m.name,
            symbol: m.symbol,
            minor_unit_exponent: m.minor_unit_exponent,
        }
    }
}

#[derive(Serialize)]
struct BusinessTaxIdentifierDto {
    id: String,
    identifier_type: String,
    label: String,
    value: String,
    jurisdiction: Option<String>,
    is_primary: bool,
    is_required: bool,
    created_at: i64,
    updated_at: i64,
}

impl From<BusinessTaxIdentifierRecord> for BusinessTaxIdentifierDto {
    fn from(r: BusinessTaxIdentifierRecord) -> Self {
        Self {
            id: r.id,
            identifier_type: r.identifier_type,
            label: r.label,
            value: r.value,
            jurisdiction: r.jurisdiction,
            is_primary: r.is_primary,
            is_required: r.is_required,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Serialize)]
struct ComputedTaxComponentDto {
    code: String,
    label: String,
    jurisdiction: Option<String>,
    rate_bps: i64,
    taxable_minor: i64,
    tax_minor: i64,
}

impl From<ComputedTaxComponent> for ComputedTaxComponentDto {
    fn from(c: ComputedTaxComponent) -> Self {
        Self {
            code: c.code,
            label: c.label,
            jurisdiction: c.jurisdiction,
            rate_bps: c.rate_bps,
            taxable_minor: c.taxable_minor,
            tax_minor: c.tax_minor,
        }
    }
}

#[derive(Serialize)]
struct TaxCalculationResultDto {
    currency_code: String,
    is_inclusive: bool,
    is_exempt: bool,
    total_rate_bps: i64,
    taxable_minor: i64,
    total_tax_minor: i64,
    total_minor: i64,
    components: Vec<ComputedTaxComponentDto>,
}

impl From<TaxCalculationResult> for TaxCalculationResultDto {
    fn from(r: TaxCalculationResult) -> Self {
        Self {
            currency_code: r.currency_code,
            is_inclusive: r.is_inclusive,
            is_exempt: r.is_exempt,
            total_rate_bps: r.total_rate_bps,
            taxable_minor: r.taxable_minor,
            total_tax_minor: r.total_tax_minor,
            total_minor: r.total_minor,
            components: r
                .components
                .into_iter()
                .map(ComputedTaxComponentDto::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct TaxBreakdownLineDto {
    id: String,
    document_type: String,
    document_id: String,
    line_id: String,
    tax_profile_id: Option<String>,
    component_code: String,
    component_label: String,
    jurisdiction: Option<String>,
    rate_bps: i64,
    is_inclusive: bool,
    taxable_minor: i64,
    tax_minor: i64,
    currency_code: String,
    created_at: i64,
}

impl From<TaxBreakdownLineRecord> for TaxBreakdownLineDto {
    fn from(r: TaxBreakdownLineRecord) -> Self {
        Self {
            id: r.id,
            document_type: r.document_type,
            document_id: r.document_id,
            line_id: r.line_id,
            tax_profile_id: r.tax_profile_id,
            component_code: r.component_code,
            component_label: r.component_label,
            jurisdiction: r.jurisdiction,
            rate_bps: r.rate_bps,
            is_inclusive: r.is_inclusive,
            taxable_minor: r.taxable_minor,
            tax_minor: r.tax_minor,
            currency_code: r.currency_code,
            created_at: r.created_at,
        }
    }
}

const CONFIG_OPS: &[&str] = &[
    "get_business_profile",
    "save_business_profile",
    "get_regional_settings",
    "save_regional_settings",
    "list_tax_profiles",
    "create_tax_profile",
    "get_cloud_configuration",
    "save_cloud_configuration",
    "list_countries",
    "list_currencies",
    "get_country_metadata",
    "list_business_tax_identifiers",
    "save_business_tax_identifier",
    "delete_business_tax_identifier",
    "calculate_tax_preview",
    "list_tax_breakdown",
    "snapshot_tax_breakdown",
];

/// Handles Part 1 international configuration FFI commands.
pub(crate) fn try_dispatch_config(
    db: &mut Database,
    bid: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    let val: serde_json::Value = serde_json::from_str(req_json).ok()?;
    let op = val.get("op").and_then(|v| v.as_str())?;
    if !CONFIG_OPS.contains(&op) {
        return None;
    }

    let cmd: ConfigCommand = match serde_json::from_value(val) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid configuration request: {e}"),
            ));
        }
    };

    let res = match cmd {
        ConfigCommand::GetBusinessProfile => match get_business_profile(db, bid) {
            Ok(v) => ok_json(BusinessProfileDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::SaveBusinessProfile {
            name,
            legal_name,
            tax_registration_id,
            address_line1,
            city,
            state_province,
            postal_code,
            country_code,
            phone,
            email,
            website,
            timezone,
        } => match save_business_profile(
            db,
            bid,
            &name,
            legal_name.as_deref(),
            tax_registration_id.as_deref(),
            address_line1.as_deref(),
            city.as_deref(),
            state_province.as_deref(),
            postal_code.as_deref(),
            &country_code,
            phone.as_deref(),
            email.as_deref(),
            website.as_deref(),
            &timezone,
        ) {
            Ok(v) => ok_json(BusinessProfileDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::GetRegionalSettings => match get_regional_settings(db, bid) {
            Ok(v) => ok_json(RegionalSettingsDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::SaveRegionalSettings {
            country_code,
            currency_code,
            timezone,
            date_format,
            time_format,
            decimal_separator,
            thousands_separator,
            measurement_system,
        } => match save_regional_settings(
            db,
            bid,
            &country_code,
            &currency_code,
            &timezone,
            &date_format,
            &time_format,
            &decimal_separator,
            &thousands_separator,
            &measurement_system,
        ) {
            Ok(v) => ok_json(RegionalSettingsDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::ListTaxProfiles => match list_tax_profiles(db, bid) {
            Ok(v) => ok_json(v.into_iter().map(TaxProfileDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::CreateTaxProfile {
            region_code,
            country_code,
            name,
            is_inclusive,
            is_exempt,
            is_default,
            components,
        } => {
            let comps: Vec<TaxComponentInput> = components
                .into_iter()
                .map(|c| TaxComponentInput {
                    code: c.code,
                    label: c.label,
                    rate_bps: c.rate_bps,
                    jurisdiction: c.jurisdiction,
                    hsn_sac_code: c.hsn_sac_code,
                })
                .collect();
            match create_tax_profile_with_country(
                db,
                bid,
                &region_code,
                country_code.as_deref(),
                &name,
                is_inclusive,
                is_exempt,
                is_default,
                &comps,
            ) {
                Ok(v) => ok_json(TaxProfileDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        ConfigCommand::GetCloudConfiguration => match get_cloud_configuration(db, bid) {
            Ok(v) => ok_json(CloudConfigDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::SaveCloudConfiguration {
            operating_mode,
            sync_endpoint_url,
            tenant_id,
        } => match save_cloud_configuration(
            db,
            bid,
            &operating_mode,
            sync_endpoint_url.as_deref(),
            tenant_id.as_deref(),
        ) {
            Ok(v) => ok_json(CloudConfigDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::ListCountries => ok_json(
            list_countries()
                .iter()
                .map(CountryMetadataDto::from)
                .collect::<Vec<_>>(),
        ),
        ConfigCommand::ListCurrencies => ok_json(
            list_currencies()
                .iter()
                .map(CurrencyMetadataDto::from)
                .collect::<Vec<_>>(),
        ),
        ConfigCommand::GetCountryMetadata { country_code } => match find_country(&country_code) {
            Some(c) => ok_json(CountryMetadataDto::from(c)),
            None => err_json(
                STATUS_BAD_REQUEST,
                "NOT_FOUND",
                format!("Country '{country_code}' is not in the metadata registry."),
            ),
        },
        ConfigCommand::ListBusinessTaxIdentifiers => match list_business_tax_identifiers(db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(BusinessTaxIdentifierDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        ConfigCommand::SaveBusinessTaxIdentifier {
            id,
            identifier_type,
            label,
            value,
            jurisdiction,
            is_primary,
            is_required,
        } => {
            let parsed_id = match id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(raw) => match EntityId::parse_str(raw) {
                    Ok(eid) => Some(eid),
                    Err(e) => {
                        return Some(err_json(
                            STATUS_BAD_REQUEST,
                            "BAD_REQUEST",
                            format!("Invalid tax identifier id: {e}"),
                        ));
                    }
                },
                None => None,
            };
            match save_business_tax_identifier(
                db,
                bid,
                BusinessTaxIdentifierInput {
                    id: parsed_id,
                    identifier_type,
                    label,
                    value,
                    jurisdiction,
                    is_primary,
                    is_required,
                },
            ) {
                Ok(v) => ok_json(BusinessTaxIdentifierDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        ConfigCommand::DeleteBusinessTaxIdentifier { id } => match EntityId::parse_str(&id) {
            Ok(eid) => match delete_business_tax_identifier(db, bid, eid) {
                Ok(deleted) => ok_json(deleted),
                Err(e) => map_storage_err(e),
            },
            Err(e) => err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid tax identifier id: {e}"),
            ),
        },
        ConfigCommand::CalculateTaxPreview {
            tax_profile_id,
            net_amount_minor,
            currency_code,
        } => match EntityId::parse_str(&tax_profile_id) {
            Ok(pid) => {
                match calculate_tax_preview(db, bid, pid, net_amount_minor, &currency_code) {
                    Ok(calc) => ok_json(TaxCalculationResultDto::from(calc)),
                    Err(e) => map_storage_err(e),
                }
            }
            Err(e) => err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid tax_profile_id: {e}"),
            ),
        },
        ConfigCommand::ListTaxBreakdown {
            document_type,
            document_id,
        } => match EntityId::parse_str(&document_id) {
            Ok(did) => match list_tax_breakdown_for_document(db, bid, &document_type, did) {
                Ok(rows) => ok_json(
                    rows.into_iter()
                        .map(TaxBreakdownLineDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            },
            Err(e) => err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid document_id: {e}"),
            ),
        },
        ConfigCommand::SnapshotTaxBreakdown {
            document_type,
            document_id,
            line_id,
            tax_profile_id,
            net_amount_minor,
            currency_code,
        } => {
            let did = match EntityId::parse_str(&document_id) {
                Ok(v) => v,
                Err(e) => {
                    return Some(err_json(
                        STATUS_BAD_REQUEST,
                        "BAD_REQUEST",
                        format!("Invalid document_id: {e}"),
                    ));
                }
            };
            let lid = match EntityId::parse_str(&line_id) {
                Ok(v) => v,
                Err(e) => {
                    return Some(err_json(
                        STATUS_BAD_REQUEST,
                        "BAD_REQUEST",
                        format!("Invalid line_id: {e}"),
                    ));
                }
            };
            let pid = match EntityId::parse_str(&tax_profile_id) {
                Ok(v) => v,
                Err(e) => {
                    return Some(err_json(
                        STATUS_BAD_REQUEST,
                        "BAD_REQUEST",
                        format!("Invalid tax_profile_id: {e}"),
                    ));
                }
            };
            match snapshot_tax_breakdown_for_line(
                db,
                bid,
                &document_type,
                did,
                lid,
                pid,
                net_amount_minor,
                &currency_code,
            ) {
                Ok(calc) => ok_json(TaxCalculationResultDto::from(calc)),
                Err(e) => map_storage_err(e),
            }
        }
    };
    Some(res)
}
