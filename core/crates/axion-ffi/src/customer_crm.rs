//! FFI router for Batch 07 Customer & CRM Management:
//! Groups, Extended Profiles, Unified Transaction History, Receivables, Activities & Dashboard.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    CustomerGroupRecord, CustomerProfileRecord, Database, UpdateCustomerProfileInput,
    archive_customer, create_crm_activity, create_customer_group, create_customer_sku_price,
    get_customer_dashboard_summary, get_customer_profile, list_crm_activities,
    list_customer_groups, list_customer_receivables, list_customer_sku_prices,
    list_customer_transactions, resolve_customer_product_price, restore_customer,
    set_customer_active, set_customer_sku_price_active, update_crm_activity_status,
    update_customer_group, update_customer_profile,
};
use serde::{Deserialize, Serialize};

#[allow(clippy::large_enum_variant)]
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum CrmCommand {
    GetCustomerDashboardSummary,
    ListCustomerGroups,
    CreateCustomerGroup {
        name: String,
        description: Option<String>,
        #[serde(default)]
        default_discount_bps: i64,
    },
    UpdateCustomerGroup {
        group_id: String,
        name: String,
        description: Option<String>,
        #[serde(default)]
        default_discount_bps: i64,
        #[serde(default = "default_true")]
        is_active: bool,
    },
    GetCustomerProfile {
        customer_id: String,
    },
    UpdateCustomerProfile {
        customer_id: String,
        customer_code: Option<String>,
        customer_type: String,
        name: String,
        phone: Option<String>,
        email: Option<String>,
        tax_identifier: Option<String>,
        #[serde(default)]
        credit_limit_minor: i64,
        group_id: Option<String>,
        company_name: Option<String>,
        contact_person: Option<String>,
        billing_address: Option<String>,
        shipping_address: Option<String>,
        #[serde(default)]
        payment_terms_days: i64,
        preferred_currency: Option<String>,
        #[serde(default)]
        default_discount_bps: i64,
        notes: Option<String>,
    },
    SetCustomerActive {
        customer_id: String,
        is_active: bool,
    },
    ArchiveCustomer {
        customer_id: String,
    },
    RestoreCustomer {
        customer_id: String,
    },
    ListCustomerTransactions {
        customer_id: String,
    },
    ListCustomerReceivables,
    ListCrmActivities {
        customer_id: Option<String>,
        status: Option<String>,
    },
    CreateCrmActivity {
        customer_id: String,
        activity_type: String,
        subject: String,
        description: Option<String>,
        due_date_ms: Option<i64>,
        #[serde(default = "default_medium")]
        priority: String,
    },
    UpdateCrmActivityStatus {
        activity_id: String,
        status: String,
    },
    ListCustomerSkuPrices {
        customer_id: Option<String>,
        #[serde(default = "default_true")]
        include_inactive: bool,
    },
    CreateCustomerSkuPrice {
        customer_id: String,
        product_id: String,
        pricing_type: String,
        fixed_price_minor: Option<i64>,
        #[serde(default)]
        discount_bps: i64,
        currency_code: String,
        effective_from_ms: Option<i64>,
        effective_to_ms: Option<i64>,
    },
    SetCustomerSkuPriceActive {
        rule_id: String,
        is_active: bool,
    },
    ResolveCustomerProductPrice {
        customer_id: Option<String>,
        product_id: String,
        as_of_ms: Option<i64>,
    },
}

fn default_true() -> bool {
    true
}

fn default_medium() -> String {
    "MEDIUM".to_owned()
}

#[derive(Serialize)]
struct GroupDto {
    id: String,
    name: String,
    description: Option<String>,
    default_discount_bps: i64,
    is_active: bool,
    member_count: i64,
}

impl From<CustomerGroupRecord> for GroupDto {
    fn from(r: CustomerGroupRecord) -> Self {
        Self {
            id: r.id.to_string(),
            name: r.name,
            description: r.description,
            default_discount_bps: r.default_discount_bps,
            is_active: r.is_active,
            member_count: r.member_count,
        }
    }
}

#[derive(Serialize)]
struct ProfileDto {
    id: String,
    customer_code: Option<String>,
    customer_type: String,
    name: String,
    phone: Option<String>,
    email: Option<String>,
    tax_identifier: Option<String>,
    credit_limit_minor: i64,
    is_active: bool,
    is_archived: bool,
    group_id: Option<String>,
    group_name: Option<String>,
    company_name: Option<String>,
    contact_person: Option<String>,
    billing_address: Option<String>,
    shipping_address: Option<String>,
    payment_terms_days: i64,
    preferred_currency: Option<String>,
    default_discount_bps: i64,
    notes: Option<String>,
    outstanding_minor: i64,
}

impl From<CustomerProfileRecord> for ProfileDto {
    fn from(r: CustomerProfileRecord) -> Self {
        Self {
            id: r.id.to_string(),
            customer_code: r.customer_code,
            customer_type: r.customer_type,
            name: r.name,
            phone: r.phone,
            email: r.email,
            tax_identifier: r.tax_identifier,
            credit_limit_minor: r.credit_limit_minor,
            is_active: r.is_active,
            is_archived: r.is_archived,
            group_id: r.group_id.map(|g| g.to_string()),
            group_name: r.group_name,
            company_name: r.company_name,
            contact_person: r.contact_person,
            billing_address: r.billing_address,
            shipping_address: r.shipping_address,
            payment_terms_days: r.payment_terms_days,
            preferred_currency: r.preferred_currency,
            default_discount_bps: r.default_discount_bps,
            notes: r.notes,
            outstanding_minor: r.outstanding_minor,
        }
    }
}

#[derive(Serialize)]
struct TxRowDto {
    doc_type: String,
    doc_id: String,
    doc_number: String,
    status: String,
    currency_code: String,
    amount_minor: i64,
    timestamp_ms: i64,
}

#[derive(Serialize)]
struct ReceivableDto {
    customer_id: String,
    customer_code: Option<String>,
    customer_name: String,
    group_name: Option<String>,
    invoice_count: i64,
    total_invoiced_minor: i64,
    total_paid_minor: i64,
    outstanding_minor: i64,
    credit_limit_minor: i64,
    available_credit_minor: i64,
    utilization_bps: i64,
    credit_status: String,
}

#[derive(Serialize)]
struct ActivityDto {
    id: String,
    customer_id: String,
    customer_name: String,
    activity_type: String,
    subject: String,
    description: Option<String>,
    due_date_ms: Option<i64>,
    priority: String,
    status: String,
    completed_at_ms: Option<i64>,
    created_at: i64,
}

#[derive(Serialize)]
struct DashboardDto {
    total_customers: i64,
    active_customers: i64,
    archived_customers: i64,
    customers_with_balance: i64,
    total_receivables_minor: i64,
    open_activities: i64,
    overdue_activities: i64,
    group_count: i64,
}

#[derive(Serialize)]
struct SkuPriceDto {
    id: String,
    customer_id: String,
    customer_name: String,
    product_id: String,
    sku: String,
    product_name: String,
    pricing_type: String,
    fixed_price_minor: Option<i64>,
    discount_bps: i64,
    currency_code: String,
    effective_from_ms: Option<i64>,
    effective_to_ms: Option<i64>,
    is_active: bool,
    updated_at: i64,
}

#[derive(Serialize)]
struct ResolvedPriceDto {
    unit_price_minor: i64,
    discount_bps: i64,
    currency_code: String,
    source: String,
}

fn parse_id(raw: &str, label: &str) -> Result<EntityId, String> {
    EntityId::parse_str(raw.trim()).map_err(|_| format!("Invalid {label}: '{raw}'"))
}

const CRM_OPS: &[&str] = &[
    "get_customer_dashboard_summary",
    "list_customer_groups",
    "create_customer_group",
    "update_customer_group",
    "get_customer_profile",
    "update_customer_profile",
    "set_customer_active",
    "archive_customer",
    "restore_customer",
    "list_customer_transactions",
    "list_customer_receivables",
    "list_crm_activities",
    "create_crm_activity",
    "update_crm_activity_status",
    "list_customer_sku_prices",
    "create_customer_sku_price",
    "set_customer_sku_price_active",
    "resolve_customer_product_price",
];

pub fn try_dispatch_customer_crm(
    db: &mut Database,
    business_id: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    #[derive(Deserialize)]
    struct OpProbe {
        op: String,
    }
    let probe: OpProbe = serde_json::from_str(req_json).ok()?;
    if !CRM_OPS.contains(&probe.op.as_str()) {
        return None;
    }

    let cmd: CrmCommand = match serde_json::from_str(req_json) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid CRM command: {e}"),
            ));
        }
    };

    Some(match cmd {
        CrmCommand::GetCustomerDashboardSummary => {
            match get_customer_dashboard_summary(db, business_id) {
                Ok(s) => ok_json(DashboardDto {
                    total_customers: s.total_customers,
                    active_customers: s.active_customers,
                    archived_customers: s.archived_customers,
                    customers_with_balance: s.customers_with_balance,
                    total_receivables_minor: s.total_receivables_minor,
                    open_activities: s.open_activities,
                    overdue_activities: s.overdue_activities,
                    group_count: s.group_count,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::ListCustomerGroups => match list_customer_groups(db, business_id) {
            Ok(rows) => ok_json(rows.into_iter().map(GroupDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        CrmCommand::CreateCustomerGroup {
            name,
            description,
            default_discount_bps,
        } => match create_customer_group(
            db,
            business_id,
            &name,
            description.as_deref(),
            default_discount_bps,
        ) {
            Ok(g) => ok_json(GroupDto::from(g)),
            Err(e) => map_storage_err(e),
        },
        CrmCommand::UpdateCustomerGroup {
            group_id,
            name,
            description,
            default_discount_bps,
            is_active,
        } => {
            let gid = match parse_id(&group_id, "group_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match update_customer_group(
                db,
                business_id,
                gid,
                &name,
                description.as_deref(),
                default_discount_bps,
                is_active,
            ) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::GetCustomerProfile { customer_id } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match get_customer_profile(db, business_id, cid) {
                Ok(p) => ok_json(ProfileDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::UpdateCustomerProfile {
            customer_id,
            customer_code,
            customer_type,
            name,
            phone,
            email,
            tax_identifier,
            credit_limit_minor,
            group_id,
            company_name,
            contact_person,
            billing_address,
            shipping_address,
            payment_terms_days,
            preferred_currency,
            default_discount_bps,
            notes,
        } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let gid = match group_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_id(s, "group_id"))
                .transpose()
            {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let input = UpdateCustomerProfileInput {
                customer_id: cid,
                customer_code: customer_code.as_deref(),
                customer_type: &customer_type,
                name: &name,
                phone: phone.as_deref(),
                email: email.as_deref(),
                tax_identifier: tax_identifier.as_deref(),
                credit_limit_minor,
                group_id: gid,
                company_name: company_name.as_deref(),
                contact_person: contact_person.as_deref(),
                billing_address: billing_address.as_deref(),
                shipping_address: shipping_address.as_deref(),
                payment_terms_days,
                preferred_currency: preferred_currency.as_deref(),
                default_discount_bps,
                notes: notes.as_deref(),
            };
            match update_customer_profile(db, business_id, &input) {
                Ok(p) => ok_json(ProfileDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::SetCustomerActive {
            customer_id,
            is_active,
        } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match set_customer_active(db, business_id, cid, is_active) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::ArchiveCustomer { customer_id } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match archive_customer(db, business_id, cid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::RestoreCustomer { customer_id } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match restore_customer(db, business_id, cid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::ListCustomerTransactions { customer_id } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match list_customer_transactions(db, business_id, cid) {
                Ok(rows) => ok_json(
                    rows.into_iter()
                        .map(|r| TxRowDto {
                            doc_type: r.doc_type,
                            doc_id: r.doc_id.to_string(),
                            doc_number: r.doc_number,
                            status: r.status,
                            currency_code: r.currency_code,
                            amount_minor: r.amount_minor,
                            timestamp_ms: r.timestamp_ms,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::ListCustomerReceivables => match list_customer_receivables(db, business_id) {
            Ok(rows) => ok_json(
                rows.into_iter()
                    .map(|r| ReceivableDto {
                        customer_id: r.customer_id.to_string(),
                        customer_code: r.customer_code,
                        customer_name: r.customer_name,
                        group_name: r.group_name,
                        invoice_count: r.invoice_count,
                        total_invoiced_minor: r.total_invoiced_minor,
                        total_paid_minor: r.total_paid_minor,
                        outstanding_minor: r.outstanding_minor,
                        credit_limit_minor: r.credit_limit_minor,
                        available_credit_minor: r.available_credit_minor,
                        utilization_bps: r.utilization_bps,
                        credit_status: r.credit_status,
                    })
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        CrmCommand::ListCrmActivities {
            customer_id,
            status,
        } => {
            let cid = match customer_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_id(s, "customer_id"))
                .transpose()
            {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match list_crm_activities(db, business_id, cid, status.as_deref()) {
                Ok(rows) => ok_json(
                    rows.into_iter()
                        .map(|r| ActivityDto {
                            id: r.id.to_string(),
                            customer_id: r.customer_id.to_string(),
                            customer_name: r.customer_name,
                            activity_type: r.activity_type,
                            subject: r.subject,
                            description: r.description,
                            due_date_ms: r.due_date_ms,
                            priority: r.priority,
                            status: r.status,
                            completed_at_ms: r.completed_at_ms,
                            created_at: r.created_at,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::CreateCrmActivity {
            customer_id,
            activity_type,
            subject,
            description,
            due_date_ms,
            priority,
        } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match create_crm_activity(
                db,
                business_id,
                cid,
                &activity_type,
                &subject,
                description.as_deref(),
                due_date_ms,
                &priority,
            ) {
                Ok(r) => ok_json(ActivityDto {
                    id: r.id.to_string(),
                    customer_id: r.customer_id.to_string(),
                    customer_name: r.customer_name,
                    activity_type: r.activity_type,
                    subject: r.subject,
                    description: r.description,
                    due_date_ms: r.due_date_ms,
                    priority: r.priority,
                    status: r.status,
                    completed_at_ms: r.completed_at_ms,
                    created_at: r.created_at,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::UpdateCrmActivityStatus {
            activity_id,
            status,
        } => {
            let aid = match parse_id(&activity_id, "activity_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match update_crm_activity_status(db, business_id, aid, &status) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::ListCustomerSkuPrices {
            customer_id,
            include_inactive,
        } => {
            let cid = match customer_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_id(s, "customer_id"))
                .transpose()
            {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match list_customer_sku_prices(db, business_id, cid, include_inactive) {
                Ok(rows) => ok_json(
                    rows.into_iter()
                        .map(|r| SkuPriceDto {
                            id: r.id.to_string(),
                            customer_id: r.customer_id.to_string(),
                            customer_name: r.customer_name,
                            product_id: r.product_id.to_string(),
                            sku: r.sku,
                            product_name: r.product_name,
                            pricing_type: r.pricing_type,
                            fixed_price_minor: r.fixed_price_minor,
                            discount_bps: r.discount_bps,
                            currency_code: r.currency_code,
                            effective_from_ms: r.effective_from_ms,
                            effective_to_ms: r.effective_to_ms,
                            is_active: r.is_active,
                            updated_at: r.updated_at,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::CreateCustomerSkuPrice {
            customer_id,
            product_id,
            pricing_type,
            fixed_price_minor,
            discount_bps,
            currency_code,
            effective_from_ms,
            effective_to_ms,
        } => {
            let cid = match parse_id(&customer_id, "customer_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match create_customer_sku_price(
                db,
                business_id,
                cid,
                pid,
                &pricing_type,
                fixed_price_minor,
                discount_bps,
                &currency_code,
                effective_from_ms,
                effective_to_ms,
            ) {
                Ok(r) => ok_json(SkuPriceDto {
                    id: r.id.to_string(),
                    customer_id: r.customer_id.to_string(),
                    customer_name: r.customer_name,
                    product_id: r.product_id.to_string(),
                    sku: r.sku,
                    product_name: r.product_name,
                    pricing_type: r.pricing_type,
                    fixed_price_minor: r.fixed_price_minor,
                    discount_bps: r.discount_bps,
                    currency_code: r.currency_code,
                    effective_from_ms: r.effective_from_ms,
                    effective_to_ms: r.effective_to_ms,
                    is_active: r.is_active,
                    updated_at: r.updated_at,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::SetCustomerSkuPriceActive { rule_id, is_active } => {
            let rid = match parse_id(&rule_id, "rule_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match set_customer_sku_price_active(db, business_id, rid, is_active) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        CrmCommand::ResolveCustomerProductPrice {
            customer_id,
            product_id,
            as_of_ms,
        } => {
            let cid = match customer_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_id(s, "customer_id"))
                .transpose()
            {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match resolve_customer_product_price(db, business_id, cid, pid, as_of_ms) {
                Ok(r) => ok_json(ResolvedPriceDto {
                    unit_price_minor: r.unit_price_minor,
                    discount_bps: r.discount_bps,
                    currency_code: r.currency_code,
                    source: r.source,
                }),
                Err(e) => map_storage_err(e),
            }
        }
    })
}
