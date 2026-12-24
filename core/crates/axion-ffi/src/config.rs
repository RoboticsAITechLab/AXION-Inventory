//! Part 1 FFI router for Business Profile, Multi-Currency Regional Settings,
//! Extensible Tax Configuration, and Cloud-Readiness Configuration.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    BusinessProfileRecord, CloudConfigRecord, Database, RegionalSettingsRecord, TaxComponentInput,
    TaxComponentRecord, TaxProfileRecord, create_tax_profile, get_business_profile,
    get_cloud_configuration, get_regional_settings, list_tax_profiles, save_business_profile,
    save_cloud_configuration, save_regional_settings,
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

const CONFIG_OPS: &[&str] = &[
    "get_business_profile",
    "save_business_profile",
    "get_regional_settings",
    "save_regional_settings",
    "list_tax_profiles",
    "create_tax_profile",
    "get_cloud_configuration",
    "save_cloud_configuration",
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
            match create_tax_profile(
                db,
                bid,
                &region_code,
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
    };
    Some(res)
}
