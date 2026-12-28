//! Global Country & Currency Metadata Registry and Universal Business Tax
//! Identifier persistence (Phase 2).
//!
//! Provides a single maintainable registry of ISO 3166-1 alpha-2 countries,
//! ISO 4217 currencies (0-, 2-, and 3-decimal minor units), suggested regional
//! defaults, tax regime metadata (NO statutory tax rates), and configurable
//! tax identifier metadata (`business_tax_identifiers`, migration v17).

use crate::{Database, StorageError};
use axion_domain::{Currency, EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

/// Metadata describing an allowable tax identifier type for a country.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaxIdTypeMetadata {
    /// Machine-readable identifier code (e.g. `"GSTIN"`, `"PAN"`, `"EIN"`, `"VAT"`, `"ABN"`).
    pub code: &'static str,
    /// Human-readable label shown to users.
    pub label: &'static str,
    /// Whether this identifier is typically required for tax-registered businesses in that regime.
    pub commonly_required: bool,
    /// Optional non-restrictive format hint (informational only).
    pub format_hint: &'static str,
}

/// Authoritative country and regional configuration metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountryMetadata {
    /// ISO 3166-1 alpha-2 country code.
    pub code: &'static str,
    /// Common English country name.
    pub name: &'static str,
    /// Geographic/business region label.
    pub region: &'static str,
    /// Suggested default ISO 4217 currency code (user may override independently).
    pub default_currency: &'static str,
    /// Suggested default IANA timezone.
    pub default_timezone: &'static str,
    /// Commonly used IANA timezones for this country.
    pub supported_timezones: &'static [&'static str],
    /// Suggested date format pattern.
    pub date_format: &'static str,
    /// Suggested time format pattern.
    pub time_format: &'static str,
    /// Suggested decimal separator (1 char).
    pub decimal_separator: &'static str,
    /// Suggested thousands grouping separator.
    pub thousands_separator: &'static str,
    /// Suggested measurement system (`"IMPERIAL"` or `"METRIC"`).
    pub measurement_system: &'static str,
    /// International telephone calling code (e.g. `"+1"`).
    pub phone_dial_code: &'static str,
    /// Informational address line layout template.
    pub address_format: &'static str,
    /// Localized label for state/province/region field.
    pub subdivision_label: &'static str,
    /// Localized label for postal/ZIP/PIN code field.
    pub postal_code_label: &'static str,
    /// Tax regime code metadata (`"SALES_TAX"`, `"GST_HST_PST"`, `"VAT"`, `"GST"`, `"CUSTOM"`).
    pub tax_regime_code: &'static str,
    /// Human-readable tax regime name (NO statutory tax rates implied).
    pub tax_regime_name: &'static str,
    /// Primary tax identifier type metadata code.
    pub primary_tax_id_type: &'static str,
    /// Primary tax identifier display label.
    pub primary_tax_id_label: &'static str,
    /// Supported tax identifier types for this country.
    pub tax_id_types: &'static [TaxIdTypeMetadata],
}

/// Authoritative ISO 4217 currency metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrencyMetadata {
    /// 3-letter ISO 4217 currency code.
    pub code: &'static str,
    /// Human-readable currency name.
    pub name: &'static str,
    /// Display symbol (falls back to ISO code when empty).
    pub symbol: &'static str,
    /// Decimal exponent (0, 2, or 3).
    pub minor_unit_exponent: u8,
}

const US_TAX_IDS: &[TaxIdTypeMetadata] = &[
    TaxIdTypeMetadata {
        code: "EIN",
        label: "EIN (Federal Employer ID)",
        commonly_required: false,
        format_hint: "XX-XXXXXXX",
    },
    TaxIdTypeMetadata {
        code: "STATE_TAX_ID",
        label: "State Sales Tax Permit / ID",
        commonly_required: false,
        format_hint: "State-issued ID",
    },
];

const CA_TAX_IDS: &[TaxIdTypeMetadata] = &[
    TaxIdTypeMetadata {
        code: "GST_HST",
        label: "GST/HST Registration Number",
        commonly_required: false,
        format_hint: "9-digit BN + RT0001",
    },
    TaxIdTypeMetadata {
        code: "BN",
        label: "Business Number (BN)",
        commonly_required: false,
        format_hint: "9 digits",
    },
    TaxIdTypeMetadata {
        code: "PST_QST",
        label: "PST / QST Registration Number",
        commonly_required: false,
        format_hint: "Provincial ID",
    },
];

const IN_TAX_IDS: &[TaxIdTypeMetadata] = &[
    TaxIdTypeMetadata {
        code: "GSTIN",
        label: "GSTIN",
        commonly_required: false,
        format_hint: "15-character alphanumeric",
    },
    TaxIdTypeMetadata {
        code: "PAN",
        label: "PAN",
        commonly_required: false,
        format_hint: "10-character alphanumeric",
    },
];

const GB_TAX_IDS: &[TaxIdTypeMetadata] = &[
    TaxIdTypeMetadata {
        code: "VAT",
        label: "VAT Registration Number",
        commonly_required: false,
        format_hint: "GB + 9 or 12 digits",
    },
    TaxIdTypeMetadata {
        code: "UTR",
        label: "Unique Taxpayer Reference (UTR)",
        commonly_required: false,
        format_hint: "10 digits",
    },
];

const AU_TAX_IDS: &[TaxIdTypeMetadata] = &[
    TaxIdTypeMetadata {
        code: "ABN",
        label: "ABN (Australian Business Number)",
        commonly_required: false,
        format_hint: "11 digits",
    },
    TaxIdTypeMetadata {
        code: "ACN",
        label: "ACN (Australian Company Number)",
        commonly_required: false,
        format_hint: "9 digits",
    },
];

const NZ_TAX_IDS: &[TaxIdTypeMetadata] = &[TaxIdTypeMetadata {
    code: "NZBN_GST",
    label: "GST Number / IRD",
    commonly_required: false,
    format_hint: "8–9 digits",
}];

const EU_VAT_IDS: &[TaxIdTypeMetadata] = &[
    TaxIdTypeMetadata {
        code: "VAT",
        label: "VAT Registration Number",
        commonly_required: false,
        format_hint: "Country prefix + number",
    },
    TaxIdTypeMetadata {
        code: "EORI",
        label: "EORI Number (optional)",
        commonly_required: false,
        format_hint: "Customs identifier",
    },
];

const SG_TAX_IDS: &[TaxIdTypeMetadata] = &[TaxIdTypeMetadata {
    code: "UEN_GST",
    label: "GST Reg. No. / UEN",
    commonly_required: false,
    format_hint: "9–10 characters",
}];

const CH_TAX_IDS: &[TaxIdTypeMetadata] = &[TaxIdTypeMetadata {
    code: "UID_VAT",
    label: "UID / MWST (VAT) Number",
    commonly_required: false,
    format_hint: "CHE-XXX.XXX.XXX MWST",
}];

const MX_TAX_IDS: &[TaxIdTypeMetadata] = &[TaxIdTypeMetadata {
    code: "RFC",
    label: "RFC Tax ID",
    commonly_required: false,
    format_hint: "12–13 characters",
}];

const GENERIC_VAT_IDS: &[TaxIdTypeMetadata] = &[TaxIdTypeMetadata {
    code: "VAT",
    label: "VAT / Tax Registration Number",
    commonly_required: false,
    format_hint: "Tax authority ID",
}];

const GENERIC_TAX_IDS: &[TaxIdTypeMetadata] = &[TaxIdTypeMetadata {
    code: "TAX_ID",
    label: "Tax Registration ID",
    commonly_required: false,
    format_hint: "National tax ID",
}];

/// Central registry of supported ISO 3166-1 alpha-2 countries.
pub const COUNTRIES: &[CountryMetadata] = &[
    CountryMetadata {
        code: "US",
        name: "United States",
        region: "North America",
        default_currency: "USD",
        default_timezone: "America/New_York",
        supported_timezones: &[
            "America/New_York",
            "America/Chicago",
            "America/Denver",
            "America/Los_Angeles",
            "America/Anchorage",
            "Pacific/Honolulu",
        ],
        date_format: "MM/dd/yyyy",
        time_format: "hh:mm tt",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "IMPERIAL",
        phone_dial_code: "+1",
        address_format: "{street}\n{city}, {subdivision} {postal}\n{country}",
        subdivision_label: "State",
        postal_code_label: "ZIP Code",
        tax_regime_code: "SALES_TAX",
        tax_regime_name: "Sales Tax",
        primary_tax_id_type: "EIN",
        primary_tax_id_label: "EIN",
        tax_id_types: US_TAX_IDS,
    },
    CountryMetadata {
        code: "CA",
        name: "Canada",
        region: "North America",
        default_currency: "CAD",
        default_timezone: "America/Toronto",
        supported_timezones: &[
            "America/Toronto",
            "America/Vancouver",
            "America/Edmonton",
            "America/Winnipeg",
            "America/Halifax",
            "America/St_Johns",
        ],
        date_format: "yyyy-MM-dd",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+1",
        address_format: "{street}\n{city} {subdivision} {postal}\n{country}",
        subdivision_label: "Province / Territory",
        postal_code_label: "Postal Code",
        tax_regime_code: "GST_HST_PST",
        tax_regime_name: "GST / HST / PST / QST",
        primary_tax_id_type: "GST_HST",
        primary_tax_id_label: "GST/HST Reg #",
        tax_id_types: CA_TAX_IDS,
    },
    CountryMetadata {
        code: "MX",
        name: "Mexico",
        region: "North America",
        default_currency: "MXN",
        default_timezone: "America/Mexico_City",
        supported_timezones: &[
            "America/Mexico_City",
            "America/Monterrey",
            "America/Tijuana",
        ],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+52",
        address_format: "{street}\n{postal} {city}, {subdivision}\n{country}",
        subdivision_label: "State",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "IVA (VAT)",
        primary_tax_id_type: "RFC",
        primary_tax_id_label: "RFC",
        tax_id_types: MX_TAX_IDS,
    },
    CountryMetadata {
        code: "GB",
        name: "United Kingdom",
        region: "Europe",
        default_currency: "GBP",
        default_timezone: "Europe/London",
        supported_timezones: &["Europe/London"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+44",
        address_format: "{street}\n{city}\n{subdivision}\n{postal}\n{country}",
        subdivision_label: "County",
        postal_code_label: "Postcode",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT Number",
        tax_id_types: GB_TAX_IDS,
    },
    CountryMetadata {
        code: "DE",
        name: "Germany",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Berlin",
        supported_timezones: &["Europe/Berlin"],
        date_format: "dd.MM.yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+49",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "State (Bundesland)",
        postal_code_label: "Postal Code (PLZ)",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (MwSt / USt)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT ID (USt-IdNr.)",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "FR",
        name: "France",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Paris",
        supported_timezones: &["Europe/Paris"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: " ",
        measurement_system: "METRIC",
        phone_dial_code: "+33",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "Region",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (TVA)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT Number (TVA)",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "IT",
        name: "Italy",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Rome",
        supported_timezones: &["Europe/Rome"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+39",
        address_format: "{street}\n{postal} {city} {subdivision}\n{country}",
        subdivision_label: "Province",
        postal_code_label: "CAP / Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (IVA)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT ID (Partita IVA)",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "ES",
        name: "Spain",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Madrid",
        supported_timezones: &["Europe/Madrid", "Atlantic/Canary"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+34",
        address_format: "{street}\n{postal} {city}, {subdivision}\n{country}",
        subdivision_label: "Province",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (IVA)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT / NIF",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "NL",
        name: "Netherlands",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Amsterdam",
        supported_timezones: &["Europe/Amsterdam"],
        date_format: "dd-MM-yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+31",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "Province",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (BTW)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT ID (BTW)",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "BE",
        name: "Belgium",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Brussels",
        supported_timezones: &["Europe/Brussels"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+32",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "Province",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (TVA / BTW)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT Number",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "AT",
        name: "Austria",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Vienna",
        supported_timezones: &["Europe/Vienna"],
        date_format: "dd.MM.yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+43",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "State",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (USt)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "UID / VAT Number",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "IE",
        name: "Ireland",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Dublin",
        supported_timezones: &["Europe/Dublin"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+353",
        address_format: "{street}\n{city}\n{subdivision}\n{postal}\n{country}",
        subdivision_label: "County",
        postal_code_label: "Eircode",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT Number",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "PT",
        name: "Portugal",
        region: "Europe",
        default_currency: "EUR",
        default_timezone: "Europe/Lisbon",
        supported_timezones: &["Europe/Lisbon"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: " ",
        measurement_system: "METRIC",
        phone_dial_code: "+351",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "District",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (IVA)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "NIF / VAT Number",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "SE",
        name: "Sweden",
        region: "Europe",
        default_currency: "SEK",
        default_timezone: "Europe/Stockholm",
        supported_timezones: &["Europe/Stockholm"],
        date_format: "yyyy-MM-dd",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: " ",
        measurement_system: "METRIC",
        phone_dial_code: "+46",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "County",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (Moms)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT Number (Momsnr)",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "NO",
        name: "Norway",
        region: "Europe",
        default_currency: "NOK",
        default_timezone: "Europe/Oslo",
        supported_timezones: &["Europe/Oslo"],
        date_format: "dd.MM.yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: " ",
        measurement_system: "METRIC",
        phone_dial_code: "+47",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "County",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (MVA)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "Org / MVA Number",
        tax_id_types: GENERIC_VAT_IDS,
    },
    CountryMetadata {
        code: "DK",
        name: "Denmark",
        region: "Europe",
        default_currency: "DKK",
        default_timezone: "Europe/Copenhagen",
        supported_timezones: &["Europe/Copenhagen"],
        date_format: "dd-MM-yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+45",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "Region",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (Moms)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "CVR / VAT Number",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "PL",
        name: "Poland",
        region: "Europe",
        default_currency: "PLN",
        default_timezone: "Europe/Warsaw",
        supported_timezones: &["Europe/Warsaw"],
        date_format: "dd.MM.yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: " ",
        measurement_system: "METRIC",
        phone_dial_code: "+48",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "Voivodeship",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (PTU)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "NIP / VAT Number",
        tax_id_types: EU_VAT_IDS,
    },
    CountryMetadata {
        code: "CH",
        name: "Switzerland",
        region: "Europe",
        default_currency: "CHF",
        default_timezone: "Europe/Zurich",
        supported_timezones: &["Europe/Zurich"],
        date_format: "dd.MM.yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: "'",
        measurement_system: "METRIC",
        phone_dial_code: "+41",
        address_format: "{street}\n{postal} {city}\n{country}",
        subdivision_label: "Canton",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (MWST / TVA / IVA)",
        primary_tax_id_type: "UID_VAT",
        primary_tax_id_label: "UID / MWST Number",
        tax_id_types: CH_TAX_IDS,
    },
    CountryMetadata {
        code: "IN",
        name: "India",
        region: "Asia-Pacific",
        default_currency: "INR",
        default_timezone: "Asia/Kolkata",
        supported_timezones: &["Asia/Kolkata"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+91",
        address_format: "{street}\n{city}, {subdivision} {postal}\n{country}",
        subdivision_label: "State / UT",
        postal_code_label: "PIN Code",
        tax_regime_code: "GST",
        tax_regime_name: "GST (CGST / SGST / IGST)",
        primary_tax_id_type: "GSTIN",
        primary_tax_id_label: "GSTIN",
        tax_id_types: IN_TAX_IDS,
    },
    CountryMetadata {
        code: "AU",
        name: "Australia",
        region: "Asia-Pacific",
        default_currency: "AUD",
        default_timezone: "Australia/Sydney",
        supported_timezones: &[
            "Australia/Sydney",
            "Australia/Melbourne",
            "Australia/Brisbane",
            "Australia/Perth",
            "Australia/Adelaide",
        ],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+61",
        address_format: "{street}\n{city} {subdivision} {postal}\n{country}",
        subdivision_label: "State / Territory",
        postal_code_label: "Postcode",
        tax_regime_code: "GST",
        tax_regime_name: "GST",
        primary_tax_id_type: "ABN",
        primary_tax_id_label: "ABN",
        tax_id_types: AU_TAX_IDS,
    },
    CountryMetadata {
        code: "NZ",
        name: "New Zealand",
        region: "Asia-Pacific",
        default_currency: "NZD",
        default_timezone: "Pacific/Auckland",
        supported_timezones: &["Pacific/Auckland"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+64",
        address_format: "{street}\n{city} {postal}\n{country}",
        subdivision_label: "Region",
        postal_code_label: "Postcode",
        tax_regime_code: "GST",
        tax_regime_name: "GST",
        primary_tax_id_type: "NZBN_GST",
        primary_tax_id_label: "GST Number",
        tax_id_types: NZ_TAX_IDS,
    },
    CountryMetadata {
        code: "SG",
        name: "Singapore",
        region: "Asia-Pacific",
        default_currency: "SGD",
        default_timezone: "Asia/Singapore",
        supported_timezones: &["Asia/Singapore"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+65",
        address_format: "{street}\nSingapore {postal}",
        subdivision_label: "District",
        postal_code_label: "Postal Code",
        tax_regime_code: "GST",
        tax_regime_name: "GST",
        primary_tax_id_type: "UEN_GST",
        primary_tax_id_label: "GST Reg. No. / UEN",
        tax_id_types: SG_TAX_IDS,
    },
    CountryMetadata {
        code: "JP",
        name: "Japan",
        region: "Asia-Pacific",
        default_currency: "JPY",
        default_timezone: "Asia/Tokyo",
        supported_timezones: &["Asia/Tokyo"],
        date_format: "yyyy/MM/dd",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+81",
        address_format: "{postal} {subdivision}{city}\n{street}\n{country}",
        subdivision_label: "Prefecture",
        postal_code_label: "Postal Code",
        tax_regime_code: "CUSTOM",
        tax_regime_name: "Consumption Tax (JCT)",
        primary_tax_id_type: "TAX_ID",
        primary_tax_id_label: "Invoice Reg. Number",
        tax_id_types: GENERIC_TAX_IDS,
    },
    CountryMetadata {
        code: "KR",
        name: "South Korea",
        region: "Asia-Pacific",
        default_currency: "KRW",
        default_timezone: "Asia/Seoul",
        supported_timezones: &["Asia/Seoul"],
        date_format: "yyyy-MM-dd",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+82",
        address_format: "{street}\n{city}, {subdivision} {postal}\n{country}",
        subdivision_label: "Province / City",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "Business Reg. Number",
        tax_id_types: GENERIC_VAT_IDS,
    },
    CountryMetadata {
        code: "HK",
        name: "Hong Kong",
        region: "Asia-Pacific",
        default_currency: "HKD",
        default_timezone: "Asia/Hong_Kong",
        supported_timezones: &["Asia/Hong_Kong"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+852",
        address_format: "{street}\n{city}\n{country}",
        subdivision_label: "District",
        postal_code_label: "Postal Code (optional)",
        tax_regime_code: "CUSTOM",
        tax_regime_name: "Custom / No General VAT",
        primary_tax_id_type: "TAX_ID",
        primary_tax_id_label: "BRN",
        tax_id_types: GENERIC_TAX_IDS,
    },
    CountryMetadata {
        code: "MY",
        name: "Malaysia",
        region: "Asia-Pacific",
        default_currency: "MYR",
        default_timezone: "Asia/Kuala_Lumpur",
        supported_timezones: &["Asia/Kuala_Lumpur"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+60",
        address_format: "{street}\n{postal} {city}, {subdivision}\n{country}",
        subdivision_label: "State",
        postal_code_label: "Postcode",
        tax_regime_code: "CUSTOM",
        tax_regime_name: "SST (Configurable)",
        primary_tax_id_type: "TAX_ID",
        primary_tax_id_label: "TIN / SST Number",
        tax_id_types: GENERIC_TAX_IDS,
    },
    CountryMetadata {
        code: "ID",
        name: "Indonesia",
        region: "Asia-Pacific",
        default_currency: "IDR",
        default_timezone: "Asia/Jakarta",
        supported_timezones: &["Asia/Jakarta", "Asia/Makassar", "Asia/Jayapura"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+62",
        address_format: "{street}\n{city}, {subdivision} {postal}\n{country}",
        subdivision_label: "Province",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT (PPN)",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "NPWP",
        tax_id_types: GENERIC_VAT_IDS,
    },
    CountryMetadata {
        code: "PH",
        name: "Philippines",
        region: "Asia-Pacific",
        default_currency: "PHP",
        default_timezone: "Asia/Manila",
        supported_timezones: &["Asia/Manila"],
        date_format: "MM/dd/yyyy",
        time_format: "hh:mm tt",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+63",
        address_format: "{street}\n{city}, {subdivision} {postal}\n{country}",
        subdivision_label: "Province",
        postal_code_label: "ZIP Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "TIN",
        tax_id_types: GENERIC_VAT_IDS,
    },
    CountryMetadata {
        code: "AE",
        name: "United Arab Emirates",
        region: "Middle East",
        default_currency: "AED",
        default_timezone: "Asia/Dubai",
        supported_timezones: &["Asia/Dubai"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+971",
        address_format: "{street}\n{city}, {subdivision}\n{country}",
        subdivision_label: "Emirate",
        postal_code_label: "P.O. Box",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "TRN",
        tax_id_types: GENERIC_VAT_IDS,
    },
    CountryMetadata {
        code: "SA",
        name: "Saudi Arabia",
        region: "Middle East",
        default_currency: "SAR",
        default_timezone: "Asia/Riyadh",
        supported_timezones: &["Asia/Riyadh"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+966",
        address_format: "{street}\n{city} {postal}\n{country}",
        subdivision_label: "Region",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT Number (ZATCA)",
        tax_id_types: GENERIC_VAT_IDS,
    },
    CountryMetadata {
        code: "KW",
        name: "Kuwait",
        region: "Middle East",
        default_currency: "KWD",
        default_timezone: "Asia/Kuwait",
        supported_timezones: &["Asia/Kuwait"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: ",",
        measurement_system: "METRIC",
        phone_dial_code: "+965",
        address_format: "{street}\n{city} {postal}\n{country}",
        subdivision_label: "Governorate",
        postal_code_label: "Postal Code",
        tax_regime_code: "CUSTOM",
        tax_regime_name: "Custom Tax Regime",
        primary_tax_id_type: "TAX_ID",
        primary_tax_id_label: "Tax Registration ID",
        tax_id_types: GENERIC_TAX_IDS,
    },
    CountryMetadata {
        code: "BR",
        name: "Brazil",
        region: "Latin America",
        default_currency: "BRL",
        default_timezone: "America/Sao_Paulo",
        supported_timezones: &["America/Sao_Paulo", "America/Manaus"],
        date_format: "dd/MM/yyyy",
        time_format: "HH:mm",
        decimal_separator: ",",
        thousands_separator: ".",
        measurement_system: "METRIC",
        phone_dial_code: "+55",
        address_format: "{street}\n{city} - {subdivision}, {postal}\n{country}",
        subdivision_label: "State (UF)",
        postal_code_label: "CEP / Postal Code",
        tax_regime_code: "CUSTOM",
        tax_regime_name: "Custom Indirect Tax",
        primary_tax_id_type: "TAX_ID",
        primary_tax_id_label: "CNPJ / CPF",
        tax_id_types: GENERIC_TAX_IDS,
    },
    CountryMetadata {
        code: "ZA",
        name: "South Africa",
        region: "Africa",
        default_currency: "ZAR",
        default_timezone: "Africa/Johannesburg",
        supported_timezones: &["Africa/Johannesburg"],
        date_format: "yyyy/MM/dd",
        time_format: "HH:mm",
        decimal_separator: ".",
        thousands_separator: " ",
        measurement_system: "METRIC",
        phone_dial_code: "+27",
        address_format: "{street}\n{city}\n{subdivision}\n{postal}\n{country}",
        subdivision_label: "Province",
        postal_code_label: "Postal Code",
        tax_regime_code: "VAT",
        tax_regime_name: "VAT",
        primary_tax_id_type: "VAT",
        primary_tax_id_label: "VAT Number",
        tax_id_types: GENERIC_VAT_IDS,
    },
];

/// Central registry of featured ISO 4217 currencies (0-, 2-, and 3-decimal minor units).
pub const CURRENCIES: &[CurrencyMetadata] = &[
    CurrencyMetadata {
        code: "USD",
        name: "US Dollar",
        symbol: "$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "CAD",
        name: "Canadian Dollar",
        symbol: "CA$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "EUR",
        name: "Euro",
        symbol: "€",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "GBP",
        name: "British Pound Sterling",
        symbol: "£",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "INR",
        name: "Indian Rupee",
        symbol: "₹",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "AUD",
        name: "Australian Dollar",
        symbol: "A$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "NZD",
        name: "New Zealand Dollar",
        symbol: "NZ$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "SGD",
        name: "Singapore Dollar",
        symbol: "S$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "CHF",
        name: "Swiss Franc",
        symbol: "CHF",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "MXN",
        name: "Mexican Peso",
        symbol: "MX$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "JPY",
        name: "Japanese Yen",
        symbol: "¥",
        minor_unit_exponent: 0,
    },
    CurrencyMetadata {
        code: "KRW",
        name: "South Korean Won",
        symbol: "₩",
        minor_unit_exponent: 0,
    },
    CurrencyMetadata {
        code: "VND",
        name: "Vietnamese Dong",
        symbol: "₫",
        minor_unit_exponent: 0,
    },
    CurrencyMetadata {
        code: "CLP",
        name: "Chilean Peso",
        symbol: "CLP",
        minor_unit_exponent: 0,
    },
    CurrencyMetadata {
        code: "KWD",
        name: "Kuwaiti Dinar",
        symbol: "KWD",
        minor_unit_exponent: 3,
    },
    CurrencyMetadata {
        code: "BHD",
        name: "Bahraini Dinar",
        symbol: "BHD",
        minor_unit_exponent: 3,
    },
    CurrencyMetadata {
        code: "OMR",
        name: "Omani Rial",
        symbol: "OMR",
        minor_unit_exponent: 3,
    },
    CurrencyMetadata {
        code: "HKD",
        name: "Hong Kong Dollar",
        symbol: "HK$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "CNY",
        name: "Chinese Yuan",
        symbol: "¥",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "SEK",
        name: "Swedish Krona",
        symbol: "kr",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "NOK",
        name: "Norwegian Krone",
        symbol: "kr",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "DKK",
        name: "Danish Krone",
        symbol: "kr",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "PLN",
        name: "Polish Zloty",
        symbol: "zł",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "AED",
        name: "UAE Dirham",
        symbol: "AED",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "SAR",
        name: "Saudi Riyal",
        symbol: "SAR",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "BRL",
        name: "Brazilian Real",
        symbol: "R$",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "ZAR",
        name: "South African Rand",
        symbol: "R",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "MYR",
        name: "Malaysian Ringgit",
        symbol: "RM",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "IDR",
        name: "Indonesian Rupiah",
        symbol: "Rp",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "PHP",
        name: "Philippine Peso",
        symbol: "₱",
        minor_unit_exponent: 2,
    },
    CurrencyMetadata {
        code: "THB",
        name: "Thai Baht",
        symbol: "฿",
        minor_unit_exponent: 2,
    },
];

/// Returns all countries in the central registry.
pub fn list_countries() -> &'static [CountryMetadata] {
    COUNTRIES
}

/// Returns all featured ISO 4217 currencies in the central registry.
pub fn list_currencies() -> &'static [CurrencyMetadata] {
    CURRENCIES
}

/// Looks up country metadata by ISO 3166-1 alpha-2 code (case-insensitive).
pub fn find_country(code: &str) -> Option<&'static CountryMetadata> {
    let upper = code.trim().to_ascii_uppercase();
    COUNTRIES.iter().find(|c| c.code == upper)
}

/// Looks up currency metadata by ISO 4217 code, falling back to `Currency::from_code`
/// so any valid 3-letter ISO currency is supported without hardcoding `INR` or `USD`.
pub fn resolve_currency_metadata(code: &str) -> Result<(String, String, u8), StorageError> {
    let curr = Currency::from_code(code)?;
    let sym = curr.symbol();
    let display = if sym.is_empty() {
        curr.code().to_owned()
    } else {
        sym.to_owned()
    };
    Ok((curr.code().to_owned(), display, curr.minor_unit_exponent()))
}

/// Persisted universal tax identifier row (`business_tax_identifiers`, migration v17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessTaxIdentifierRecord {
    /// Identifier row UUID.
    pub id: String,
    /// Identifier type code (`GSTIN`, `PAN`, `EIN`, `VAT`, `ABN`, etc.).
    pub identifier_type: String,
    /// User-facing label.
    pub label: String,
    /// Registration identifier value.
    pub value: String,
    /// Optional state/province/region jurisdiction.
    pub jurisdiction: Option<String>,
    /// Whether this is the primary tax identifier for the business.
    pub is_primary: bool,
    /// Whether marked required by business configuration.
    pub is_required: bool,
    /// Creation timestamp (UTC epoch ms).
    pub created_at: i64,
    /// Last update timestamp (UTC epoch ms).
    pub updated_at: i64,
}

/// Input payload for creating or updating a business tax identifier.
#[derive(Debug, Clone)]
pub struct BusinessTaxIdentifierInput {
    /// Optional existing row ID to update (if `None`, creates a new UUIDv7 row).
    pub id: Option<EntityId>,
    /// Identifier type code.
    pub identifier_type: String,
    /// User-facing label.
    pub label: String,
    /// Registration value (non-restrictive validation — trimmed non-empty only).
    pub value: String,
    /// Optional state/province/region jurisdiction.
    pub jurisdiction: Option<String>,
    /// Marks this identifier as primary (clears previous primary flag atomically).
    pub is_primary: bool,
    /// Optional/required configuration flag.
    pub is_required: bool,
}

fn read_id(bytes: Vec<u8>) -> Result<EntityId, rusqlite::Error> {
    EntityId::from_slice(&bytes).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Blob,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })
}

/// Lists all configured tax identifiers for a business.
pub fn list_business_tax_identifiers(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<BusinessTaxIdentifierRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT id, identifier_type, label, value, jurisdiction, is_primary, is_required, created_at, updated_at
         FROM business_tax_identifiers
         WHERE business_id = ?1
         ORDER BY is_primary DESC, identifier_type ASC, label ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let id = read_id(r.get(0)?)?;
            Ok(BusinessTaxIdentifierRecord {
                id: id.to_string(),
                identifier_type: r.get(1)?,
                label: r.get(2)?,
                value: r.get(3)?,
                jurisdiction: r.get(4)?,
                is_primary: r.get::<_, i64>(5)? != 0,
                is_required: r.get::<_, i64>(6)? != 0,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Creates or updates a business tax identifier with non-restrictive validation.
/// When `is_primary` is `true`, updates `business_profiles.tax_registration_id` and
/// clears `is_primary` on sibling rows atomically.
pub fn save_business_tax_identifier(
    db: &mut Database,
    business_id: EntityId,
    input: BusinessTaxIdentifierInput,
) -> Result<BusinessTaxIdentifierRecord, StorageError> {
    let id_type = input.identifier_type.trim().to_ascii_uppercase();
    let label = input.label.trim();
    let value = input.value.trim();
    if id_type.is_empty() {
        return Err(StorageError::Conflict(
            "Tax identifier type is required.".to_owned(),
        ));
    }
    if label.is_empty() {
        return Err(StorageError::Conflict(
            "Tax identifier label is required.".to_owned(),
        ));
    }
    if value.is_empty() {
        return Err(StorageError::Conflict(
            "Tax identifier value is required.".to_owned(),
        ));
    }
    let jurisdiction = input
        .jurisdiction
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let now = UtcTimestamp::now().epoch_millis();
    let biz = business_id.as_bytes();
    let row_id = input.id.unwrap_or_else(EntityId::new_v7);

    db.with_write_tx(|tx| {
        if input.is_primary {
            tx.execute(
                "UPDATE business_tax_identifiers SET is_primary = 0, updated_at = ?2
                 WHERE business_id = ?1 AND id != ?3",
                params![biz.as_slice(), now, row_id.as_bytes().as_slice()],
            )?;
        }

        let existing: Option<i64> = tx
            .query_row(
                "SELECT created_at FROM business_tax_identifiers WHERE id = ?1 AND business_id = ?2",
                params![row_id.as_bytes().as_slice(), biz.as_slice()],
                |r| r.get(0),
            )
            .optional()?;

        let created_at = existing.unwrap_or(now);
        if existing.is_some() {
            tx.execute(
                "UPDATE business_tax_identifiers
                 SET identifier_type = ?3, label = ?4, value = ?5, jurisdiction = ?6,
                     is_primary = ?7, is_required = ?8, updated_at = ?9
                 WHERE id = ?1 AND business_id = ?2",
                params![
                    row_id.as_bytes().as_slice(),
                    biz.as_slice(),
                    id_type,
                    label,
                    value,
                    jurisdiction,
                    i64::from(input.is_primary),
                    i64::from(input.is_required),
                    now
                ],
            )?;
        } else {
            tx.execute(
                "INSERT INTO business_tax_identifiers (
                    id, business_id, identifier_type, label, value, jurisdiction,
                    is_primary, is_required, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    row_id.as_bytes().as_slice(),
                    biz.as_slice(),
                    id_type,
                    label,
                    value,
                    jurisdiction,
                    i64::from(input.is_primary),
                    i64::from(input.is_required),
                    created_at,
                    now
                ],
            )?;
        }

        if input.is_primary {
            tx.execute(
                "UPDATE business_profiles SET tax_registration_id = ?2, updated_at = ?3 WHERE business_id = ?1",
                params![biz.as_slice(), value, now],
            )?;
            tx.execute(
                "UPDATE businesses SET tax_identifier = ?2, updated_at = ?3 WHERE id = ?1",
                params![biz.as_slice(), value, now],
            )?;
        }

        Ok(BusinessTaxIdentifierRecord {
            id: row_id.to_string(),
            identifier_type: id_type,
            label: label.to_owned(),
            value: value.to_owned(),
            jurisdiction: jurisdiction.map(str::to_owned),
            is_primary: input.is_primary,
            is_required: input.is_required,
            created_at,
            updated_at: now,
        })
    })
}

/// Deletes a business tax identifier by ID.
pub fn delete_business_tax_identifier(
    db: &mut Database,
    business_id: EntityId,
    identifier_id: EntityId,
) -> Result<bool, StorageError> {
    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "DELETE FROM business_tax_identifiers WHERE id = ?1 AND business_id = ?2",
            params![
                identifier_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
        )?;
        Ok(changed > 0)
    })
}
