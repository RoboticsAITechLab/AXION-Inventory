//! Customer & CRM Management: Groups, Extended Profiles, Unified Transaction History,
//! Credit & Receivables Tracking, Offline-First Activities & Dashboard KPIs.
//!
//! All monetary arithmetic uses exact integer minor units (`i64`).

use crate::{Database, StorageError};
use axion_domain::{EntityId, UtcTimestamp};
use rusqlite::{OptionalExtension, params};

const VALID_ACTIVITY_TYPES: &[&str] = &["NOTE", "CALL", "MEETING", "TASK", "FOLLOW_UP"];
const VALID_PRIORITIES: &[&str] = &["LOW", "MEDIUM", "HIGH"];
const VALID_ACTIVITY_STATUSES: &[&str] = &["OPEN", "COMPLETED", "CANCELLED"];

/// Configurable customer group with optional default discount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerGroupRecord {
    /// Group UUIDv7.
    pub id: EntityId,
    /// Unique group name within the business.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Default discount in basis points (0..=10000).
    pub default_discount_bps: i64,
    /// Whether the group is active.
    pub is_active: bool,
    /// Count of customers assigned to this group.
    pub member_count: i64,
}

/// Full customer record joined with extended CRM profile fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerProfileRecord {
    /// Customer UUIDv7.
    pub id: EntityId,
    /// Optional customer code.
    pub customer_code: Option<String>,
    /// `INDIVIDUAL` or `BUSINESS`.
    pub customer_type: String,
    /// Customer display name.
    pub name: String,
    /// Optional phone number.
    pub phone: Option<String>,
    /// Optional email address.
    pub email: Option<String>,
    /// Optional tax/GST identifier.
    pub tax_identifier: Option<String>,
    /// Credit limit in minor units.
    pub credit_limit_minor: i64,
    /// Active status flag.
    pub is_active: bool,
    /// Archived status flag.
    pub is_archived: bool,
    /// Assigned group UUIDv7.
    pub group_id: Option<EntityId>,
    /// Assigned group display name.
    pub group_name: Option<String>,
    /// Optional company name.
    pub company_name: Option<String>,
    /// Optional primary contact person.
    pub contact_person: Option<String>,
    /// Optional billing address.
    pub billing_address: Option<String>,
    /// Optional shipping address.
    pub shipping_address: Option<String>,
    /// Payment terms in days.
    pub payment_terms_days: i64,
    /// Preferred ISO currency code.
    pub preferred_currency: Option<String>,
    /// Default discount in basis points (0..=10000).
    pub default_discount_bps: i64,
    /// Internal notes.
    pub notes: Option<String>,
    /// Outstanding invoice balance in minor units.
    pub outstanding_minor: i64,
}

/// Input payload for updating a customer and its CRM profile atomically.
#[derive(Debug, Clone)]
pub struct UpdateCustomerProfileInput<'a> {
    /// Customer UUIDv7.
    pub customer_id: EntityId,
    /// Optional customer code.
    pub customer_code: Option<&'a str>,
    /// `INDIVIDUAL` or `BUSINESS`.
    pub customer_type: &'a str,
    /// Required display name.
    pub name: &'a str,
    /// Optional phone number.
    pub phone: Option<&'a str>,
    /// Optional email address.
    pub email: Option<&'a str>,
    /// Optional tax identifier.
    pub tax_identifier: Option<&'a str>,
    /// Non-negative credit limit in minor units.
    pub credit_limit_minor: i64,
    /// Optional customer group UUIDv7.
    pub group_id: Option<EntityId>,
    /// Optional company name.
    pub company_name: Option<&'a str>,
    /// Optional contact person.
    pub contact_person: Option<&'a str>,
    /// Optional billing address.
    pub billing_address: Option<&'a str>,
    /// Optional shipping address.
    pub shipping_address: Option<&'a str>,
    /// Non-negative payment terms in days.
    pub payment_terms_days: i64,
    /// Optional preferred currency code.
    pub preferred_currency: Option<&'a str>,
    /// Default discount in basis points (0..=10000).
    pub default_discount_bps: i64,
    /// Optional internal notes.
    pub notes: Option<&'a str>,
}

/// Single row in a customer's unified transaction timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerTransactionRow {
    /// `SALES_ORDER`, `SALES_INVOICE`, or `PAYMENT`.
    pub doc_type: String,
    /// Document UUIDv7.
    pub doc_id: EntityId,
    /// Human-readable document number.
    pub doc_number: String,
    /// Status or payment method.
    pub status: String,
    /// ISO currency code.
    pub currency_code: String,
    /// Amount in minor units.
    pub amount_minor: i64,
    /// UTC epoch milliseconds.
    pub timestamp_ms: i64,
}

/// Authoritative customer credit & receivables summary row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerReceivableRow {
    /// Customer UUIDv7.
    pub customer_id: EntityId,
    /// Optional customer code.
    pub customer_code: Option<String>,
    /// Customer display name.
    pub customer_name: String,
    /// Assigned group name, if any.
    pub group_name: Option<String>,
    /// Non-cancelled invoice count.
    pub invoice_count: i64,
    /// Total invoiced in minor units.
    pub total_invoiced_minor: i64,
    /// Total paid in minor units.
    pub total_paid_minor: i64,
    /// Remaining outstanding balance in minor units.
    pub outstanding_minor: i64,
    /// Configured credit limit in minor units.
    pub credit_limit_minor: i64,
    /// Available credit in minor units.
    pub available_credit_minor: i64,
    /// Credit utilization in basis points.
    pub utilization_bps: i64,
    /// `NO_LIMIT`, `OK`, `WARNING`, or `EXCEEDED`.
    pub credit_status: String,
}

/// Offline-first CRM activity linked to a customer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrmActivityRecord {
    /// Activity UUIDv7.
    pub id: EntityId,
    /// Linked customer UUIDv7.
    pub customer_id: EntityId,
    /// Linked customer display name.
    pub customer_name: String,
    /// `NOTE`, `CALL`, `MEETING`, `TASK`, or `FOLLOW_UP`.
    pub activity_type: String,
    /// Activity subject.
    pub subject: String,
    /// Optional details.
    pub description: Option<String>,
    /// Optional due timestamp (UTC ms).
    pub due_date_ms: Option<i64>,
    /// `LOW`, `MEDIUM`, or `HIGH`.
    pub priority: String,
    /// `OPEN`, `COMPLETED`, or `CANCELLED`.
    pub status: String,
    /// Completion timestamp (UTC ms).
    pub completed_at_ms: Option<i64>,
    /// Creation timestamp (UTC ms).
    pub created_at: i64,
}

/// Aggregate KPI summary for the Customer & CRM dashboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerDashboardSummary {
    /// Total customers including archived.
    pub total_customers: i64,
    /// Active non-archived customers.
    pub active_customers: i64,
    /// Archived customers.
    pub archived_customers: i64,
    /// Customers with an open balance.
    pub customers_with_balance: i64,
    /// Total unpaid receivables in minor units.
    pub total_receivables_minor: i64,
    /// Count of open CRM activities.
    pub open_activities: i64,
    /// Count of overdue open CRM activities.
    pub overdue_activities: i64,
    /// Count of customer groups.
    pub group_count: i64,
}

fn clean_opt(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|v| !v.is_empty())
}

/// Creates a new configurable customer group.
pub fn create_customer_group(
    db: &mut Database,
    business_id: EntityId,
    name: &str,
    description: Option<&str>,
    default_discount_bps: i64,
) -> Result<CustomerGroupRecord, StorageError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(StorageError::Conflict(
            "Customer group name is required.".to_owned(),
        ));
    }
    if !(0..=10_000).contains(&default_discount_bps) {
        return Err(StorageError::Conflict(
            "Default discount must be between 0 and 100%.".to_owned(),
        ));
    }
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    let desc = clean_opt(description);
    db.with_write_tx(|tx| {
        tx.execute(
            "INSERT INTO customer_groups (
                id, business_id, name, description, default_discount_bps, is_active, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                trimmed,
                desc,
                default_discount_bps,
                now,
            ],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                StorageError::Conflict(format!("Customer group '{trimmed}' already exists."))
            } else {
                StorageError::Sqlite(e)
            }
        })?;
        Ok(CustomerGroupRecord {
            id,
            name: trimmed.to_owned(),
            description: desc.map(str::to_owned),
            default_discount_bps,
            is_active: true,
            member_count: 0,
        })
    })
}

/// Lists all customer groups with active member counts.
pub fn list_customer_groups(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<CustomerGroupRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT g.id, g.name, g.description, g.default_discount_bps, g.is_active,
                COUNT(DISTINCT p.customer_id)
         FROM customer_groups g
         LEFT JOIN customer_crm_profiles p ON p.group_id = g.id AND p.business_id = g.business_id
         WHERE g.business_id = ?1
         GROUP BY g.id
         ORDER BY g.name ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let id_b: [u8; 16] = r.get(0)?;
            Ok(CustomerGroupRecord {
                id: EntityId::from_bytes(id_b),
                name: r.get(1)?,
                description: r.get(2)?,
                default_discount_bps: r.get(3)?,
                is_active: r.get::<_, i64>(4)? == 1,
                member_count: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Updates a customer group's details, discount, and active flag.
pub fn update_customer_group(
    db: &mut Database,
    business_id: EntityId,
    group_id: EntityId,
    name: &str,
    description: Option<&str>,
    default_discount_bps: i64,
    is_active: bool,
) -> Result<(), StorageError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(StorageError::Conflict(
            "Customer group name is required.".to_owned(),
        ));
    }
    if !(0..=10_000).contains(&default_discount_bps) {
        return Err(StorageError::Conflict(
            "Default discount must be between 0 and 100%.".to_owned(),
        ));
    }
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let changed = tx
            .execute(
                "UPDATE customer_groups
                 SET name = ?1, description = ?2, default_discount_bps = ?3, is_active = ?4, updated_at = ?5
                 WHERE id = ?6 AND business_id = ?7",
                params![
                    trimmed,
                    clean_opt(description),
                    default_discount_bps,
                    i64::from(is_active),
                    now,
                    group_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                ],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    StorageError::Conflict(format!("Customer group '{trimmed}' already exists."))
                } else {
                    StorageError::Sqlite(e)
                }
            })?;
        if changed == 0 {
            return Err(StorageError::NotFound(
                "Customer group not found.".to_owned(),
            ));
        }
        Ok(())
    })
}

/// Retrieves a customer's full record joined with extended CRM profile fields.
pub fn get_customer_profile(
    db: &Database,
    business_id: EntityId,
    customer_id: EntityId,
) -> Result<CustomerProfileRecord, StorageError> {
    let row = db
        .connection()
        .query_row(
            "SELECT c.id, c.customer_code, c.customer_type, c.name, c.phone, c.email,
                    c.tax_identifier, c.credit_limit_minor, c.is_active, c.deleted_at,
                    p.group_id, g.name, p.company_name, p.contact_person,
                    COALESCE(p.billing_address, c.address), p.shipping_address,
                    COALESCE(p.payment_terms_days, 0), p.preferred_currency,
                    COALESCE(p.default_discount_bps, 0), p.notes,
                    COALESCE((SELECT SUM(si.total_minor - si.paid_minor) FROM sales_invoices si
                              WHERE si.customer_id = c.id AND si.business_id = c.business_id
                                AND si.status NOT IN ('CANCELLED', 'VOID')), 0)
             FROM customers c
             LEFT JOIN customer_crm_profiles p ON p.customer_id = c.id
             LEFT JOIN customer_groups g ON g.id = p.group_id
             WHERE c.id = ?1 AND c.business_id = ?2",
            params![
                customer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| {
                let id_b: [u8; 16] = r.get(0)?;
                let deleted_at: Option<i64> = r.get(9)?;
                let grp_b: Option<[u8; 16]> = r.get(10)?;
                Ok(CustomerProfileRecord {
                    id: EntityId::from_bytes(id_b),
                    customer_code: r.get(1)?,
                    customer_type: r.get(2)?,
                    name: r.get(3)?,
                    phone: r.get(4)?,
                    email: r.get(5)?,
                    tax_identifier: r.get(6)?,
                    credit_limit_minor: r.get(7)?,
                    is_active: r.get::<_, i64>(8)? == 1,
                    is_archived: deleted_at.is_some(),
                    group_id: grp_b.map(EntityId::from_bytes),
                    group_name: r.get(11)?,
                    company_name: r.get(12)?,
                    contact_person: r.get(13)?,
                    billing_address: r.get(14)?,
                    shipping_address: r.get(15)?,
                    payment_terms_days: r.get(16)?,
                    preferred_currency: r.get(17)?,
                    default_discount_bps: r.get(18)?,
                    notes: r.get(19)?,
                    outstanding_minor: r.get::<_, i64>(20)?.max(0),
                })
            },
        )
        .optional()?;
    row.ok_or_else(|| StorageError::NotFound("Customer not found.".to_owned()))
}

/// Updates core customer fields and upserts the CRM profile atomically.
pub fn update_customer_profile(
    db: &mut Database,
    business_id: EntityId,
    input: &UpdateCustomerProfileInput<'_>,
) -> Result<CustomerProfileRecord, StorageError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(StorageError::Conflict(
            "Customer name is required.".to_owned(),
        ));
    }
    if input.credit_limit_minor < 0 {
        return Err(StorageError::Conflict(
            "Credit limit cannot be negative.".to_owned(),
        ));
    }
    if input.payment_terms_days < 0 {
        return Err(StorageError::Conflict(
            "Payment terms cannot be negative.".to_owned(),
        ));
    }
    if !(0..=10_000).contains(&input.default_discount_bps) {
        return Err(StorageError::Conflict(
            "Default discount must be between 0 and 100%.".to_owned(),
        ));
    }
    let ctype = if input.customer_type.eq_ignore_ascii_case("BUSINESS") {
        "BUSINESS"
    } else {
        "INDIVIDUAL"
    };
    let now = UtcTimestamp::now().epoch_millis();

    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "UPDATE customers
             SET customer_code = ?1, customer_type = ?2, name = ?3, phone = ?4, email = ?5,
                 tax_identifier = ?6, address = ?7, credit_limit_minor = ?8, updated_at = ?9
             WHERE id = ?10 AND business_id = ?11",
            params![
                clean_opt(input.customer_code),
                ctype,
                name,
                clean_opt(input.phone),
                clean_opt(input.email),
                clean_opt(input.tax_identifier),
                clean_opt(input.billing_address),
                input.credit_limit_minor,
                now,
                input.customer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Customer not found.".to_owned()));
        }

        if let Some(gid) = input.group_id {
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM customer_groups WHERE id = ?1 AND business_id = ?2",
                    params![gid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(StorageError::NotFound(
                    "Selected customer group not found.".to_owned(),
                ));
            }
        }

        tx.execute(
            "INSERT INTO customer_crm_profiles (
                customer_id, business_id, group_id, company_name, contact_person,
                billing_address, shipping_address, payment_terms_days, preferred_currency,
                default_discount_bps, notes, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(customer_id) DO UPDATE SET
                group_id = excluded.group_id,
                company_name = excluded.company_name,
                contact_person = excluded.contact_person,
                billing_address = excluded.billing_address,
                shipping_address = excluded.shipping_address,
                payment_terms_days = excluded.payment_terms_days,
                preferred_currency = excluded.preferred_currency,
                default_discount_bps = excluded.default_discount_bps,
                notes = excluded.notes,
                updated_at = excluded.updated_at",
            params![
                input.customer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                input.group_id.map(|g| *g.as_bytes()),
                clean_opt(input.company_name),
                clean_opt(input.contact_person),
                clean_opt(input.billing_address),
                clean_opt(input.shipping_address),
                input.payment_terms_days,
                clean_opt(input.preferred_currency),
                input.default_discount_bps,
                clean_opt(input.notes),
                now,
            ],
        )?;
        Ok(())
    })?;

    get_customer_profile(db, business_id, input.customer_id)
}

/// Activates or deactivates a customer without deleting historical records.
pub fn set_customer_active(
    db: &mut Database,
    business_id: EntityId,
    customer_id: EntityId,
    is_active: bool,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "UPDATE customers SET is_active = ?1, updated_at = ?2 WHERE id = ?3 AND business_id = ?4",
            params![
                i64::from(is_active),
                now,
                customer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Customer not found.".to_owned()));
        }
        Ok(())
    })
}

/// Safely archives a customer (sets `deleted_at` and deactivates).
pub fn archive_customer(
    db: &mut Database,
    business_id: EntityId,
    customer_id: EntityId,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "UPDATE customers SET is_active = 0, deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND business_id = ?3",
            params![
                now,
                customer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Customer not found.".to_owned()));
        }
        Ok(())
    })
}

/// Restores an archived customer to active status.
pub fn restore_customer(
    db: &mut Database,
    business_id: EntityId,
    customer_id: EntityId,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "UPDATE customers SET is_active = 1, deleted_at = NULL, updated_at = ?1 WHERE id = ?2 AND business_id = ?3",
            params![
                now,
                customer_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("Customer not found.".to_owned()));
        }
        Ok(())
    })
}

/// Returns a unified chronological timeline of orders, invoices, and payments for a customer.
pub fn list_customer_transactions(
    db: &Database,
    business_id: EntityId,
    customer_id: EntityId,
) -> Result<Vec<CustomerTransactionRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT 'SALES_ORDER', id, doc_number, status, currency_code, total_minor, created_at
         FROM sales_orders
         WHERE business_id = ?1 AND customer_id = ?2
         UNION ALL
         SELECT 'SALES_INVOICE', id, doc_number, status, currency_code, total_minor, created_at
         FROM sales_invoices
         WHERE business_id = ?1 AND customer_id = ?2
         UNION ALL
         SELECT 'PAYMENT', p.id, si.doc_number, p.method, p.currency_code, p.amount_minor, p.created_at
         FROM payments p
         INNER JOIN sales_invoices si ON si.id = p.reference_id
         WHERE p.business_id = ?1
           AND p.direction = 'IN'
           AND p.reference_type = 'SALE'
           AND si.customer_id = ?2
         ORDER BY 7 DESC",
    )?;
    let rows = stmt
        .query_map(
            params![
                business_id.as_bytes().as_slice(),
                customer_id.as_bytes().as_slice()
            ],
            |r| {
                let id_b: [u8; 16] = r.get(1)?;
                Ok(CustomerTransactionRow {
                    doc_type: r.get(0)?,
                    doc_id: EntityId::from_bytes(id_b),
                    doc_number: r.get(2)?,
                    status: r.get(3)?,
                    currency_code: r.get(4)?,
                    amount_minor: r.get(5)?,
                    timestamp_ms: r.get(6)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Computes authoritative credit limit, utilization, and receivables per customer.
pub fn list_customer_receivables(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<CustomerReceivableRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT c.id, c.customer_code, c.name, g.name, c.credit_limit_minor,
                COUNT(DISTINCT CASE WHEN si.status NOT IN ('CANCELLED', 'VOID') THEN si.id END),
                COALESCE((SELECT SUM(i.total_minor) FROM sales_invoices i
                          WHERE i.customer_id = c.id AND i.business_id = c.business_id
                            AND i.status NOT IN ('CANCELLED', 'VOID')), 0),
                COALESCE((SELECT SUM(i.paid_minor) FROM sales_invoices i
                          WHERE i.customer_id = c.id AND i.business_id = c.business_id
                            AND i.status NOT IN ('CANCELLED', 'VOID')), 0)
         FROM customers c
         LEFT JOIN customer_crm_profiles p ON p.customer_id = c.id
         LEFT JOIN customer_groups g ON g.id = p.group_id
         LEFT JOIN sales_invoices si ON si.customer_id = c.id AND si.business_id = c.business_id
         WHERE c.business_id = ?1 AND c.deleted_at IS NULL
         GROUP BY c.id
         ORDER BY c.name ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let id_b: [u8; 16] = r.get(0)?;
            let credit_limit: i64 = r.get(4)?;
            let inv_count: i64 = r.get(5)?;
            let total_inv: i64 = r.get(6)?;
            let total_paid: i64 = r.get(7)?;
            let outstanding = total_inv.saturating_sub(total_paid).max(0);
            let available = if credit_limit > 0 {
                credit_limit.saturating_sub(outstanding).max(0)
            } else {
                0
            };
            let util_bps = if credit_limit > 0 {
                (outstanding.saturating_mul(10_000)) / credit_limit
            } else {
                0
            };
            let status = if credit_limit <= 0 {
                "NO_LIMIT"
            } else if outstanding > credit_limit {
                "EXCEEDED"
            } else if util_bps >= 8_000 {
                "WARNING"
            } else {
                "OK"
            };
            Ok(CustomerReceivableRow {
                customer_id: EntityId::from_bytes(id_b),
                customer_code: r.get(1)?,
                customer_name: r.get(2)?,
                group_name: r.get(3)?,
                invoice_count: inv_count,
                total_invoiced_minor: total_inv,
                total_paid_minor: total_paid,
                outstanding_minor: outstanding,
                credit_limit_minor: credit_limit,
                available_credit_minor: available,
                utilization_bps: util_bps,
                credit_status: status.to_owned(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Creates an offline-first CRM activity linked to a customer.
#[allow(clippy::too_many_arguments)]
pub fn create_crm_activity(
    db: &mut Database,
    business_id: EntityId,
    customer_id: EntityId,
    activity_type: &str,
    subject: &str,
    description: Option<&str>,
    due_date_ms: Option<i64>,
    priority: &str,
) -> Result<CrmActivityRecord, StorageError> {
    let atype = activity_type.trim().to_ascii_uppercase();
    if !VALID_ACTIVITY_TYPES.contains(&atype.as_str()) {
        return Err(StorageError::Conflict(format!(
            "Invalid activity type '{activity_type}'."
        )));
    }
    let prio = priority.trim().to_ascii_uppercase();
    if !VALID_PRIORITIES.contains(&prio.as_str()) {
        return Err(StorageError::Conflict(format!(
            "Invalid priority '{priority}'."
        )));
    }
    let subj = subject.trim();
    if subj.is_empty() {
        return Err(StorageError::Conflict(
            "Activity subject is required.".to_owned(),
        ));
    }
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    let desc = clean_opt(description);

    db.with_write_tx(|tx| {
        let cust_name: Option<String> = tx
            .query_row(
                "SELECT name FROM customers WHERE id = ?1 AND business_id = ?2",
                params![
                    customer_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        let Some(customer_name) = cust_name else {
            return Err(StorageError::NotFound("Customer not found.".to_owned()));
        };
        tx.execute(
            "INSERT INTO crm_activities (
                id, business_id, customer_id, activity_type, subject, description,
                due_date_ms, priority, status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'OPEN', ?9, ?9)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                customer_id.as_bytes().as_slice(),
                atype,
                subj,
                desc,
                due_date_ms,
                prio,
                now,
            ],
        )?;
        Ok(CrmActivityRecord {
            id,
            customer_id,
            customer_name,
            activity_type: atype,
            subject: subj.to_owned(),
            description: desc.map(str::to_owned),
            due_date_ms,
            priority: prio,
            status: "OPEN".to_owned(),
            completed_at_ms: None,
            created_at: now,
        })
    })
}

/// Transitions a CRM activity status (`OPEN`, `COMPLETED`, `CANCELLED`).
pub fn update_crm_activity_status(
    db: &mut Database,
    business_id: EntityId,
    activity_id: EntityId,
    status: &str,
) -> Result<(), StorageError> {
    let norm = status.trim().to_ascii_uppercase();
    if !VALID_ACTIVITY_STATUSES.contains(&norm.as_str()) {
        return Err(StorageError::Conflict(format!(
            "Invalid activity status '{status}'."
        )));
    }
    let now = UtcTimestamp::now().epoch_millis();
    let completed_at = if norm == "COMPLETED" { Some(now) } else { None };
    db.with_write_tx(|tx| {
        let changed = tx.execute(
            "UPDATE crm_activities
             SET status = ?1, completed_at_ms = ?2, updated_at = ?3
             WHERE id = ?4 AND business_id = ?5",
            params![
                norm,
                completed_at,
                now,
                activity_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound("CRM activity not found.".to_owned()));
        }
        Ok(())
    })
}

/// Lists CRM activities with optional customer and status filters.
pub fn list_crm_activities(
    db: &Database,
    business_id: EntityId,
    customer_id: Option<EntityId>,
    status: Option<&str>,
) -> Result<Vec<CrmActivityRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT a.id, a.customer_id, c.name, a.activity_type, a.subject, a.description,
                a.due_date_ms, a.priority, a.status, a.completed_at_ms, a.created_at
         FROM crm_activities a
         INNER JOIN customers c ON c.id = a.customer_id
         WHERE a.business_id = ?1
           AND (?2 IS NULL OR a.customer_id = ?2)
           AND (?3 IS NULL OR a.status = ?3)
         ORDER BY CASE a.status WHEN 'OPEN' THEN 0 ELSE 1 END,
                  COALESCE(a.due_date_ms, 9999999999999) ASC,
                  a.created_at DESC",
    )?;
    let status_filter = clean_opt(status).map(str::to_ascii_uppercase);
    let rows = stmt
        .query_map(
            params![
                business_id.as_bytes().as_slice(),
                customer_id.map(|c| *c.as_bytes()),
                status_filter,
            ],
            |r| {
                let id_b: [u8; 16] = r.get(0)?;
                let cust_b: [u8; 16] = r.get(1)?;
                Ok(CrmActivityRecord {
                    id: EntityId::from_bytes(id_b),
                    customer_id: EntityId::from_bytes(cust_b),
                    customer_name: r.get(2)?,
                    activity_type: r.get(3)?,
                    subject: r.get(4)?,
                    description: r.get(5)?,
                    due_date_ms: r.get(6)?,
                    priority: r.get(7)?,
                    status: r.get(8)?,
                    completed_at_ms: r.get(9)?,
                    created_at: r.get(10)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Computes aggregate KPI summary for the Customer & CRM dashboard.
pub fn get_customer_dashboard_summary(
    db: &Database,
    business_id: EntityId,
) -> Result<CustomerDashboardSummary, StorageError> {
    let conn = db.connection();
    let now = UtcTimestamp::now().epoch_millis();
    let bid = business_id.as_bytes().as_slice();
    let total_customers: i64 = conn.query_row(
        "SELECT COUNT(*) FROM customers WHERE business_id = ?1",
        [bid],
        |r| r.get(0),
    )?;
    let active_customers: i64 = conn.query_row(
        "SELECT COUNT(*) FROM customers WHERE business_id = ?1 AND is_active = 1 AND deleted_at IS NULL",
        [bid],
        |r| r.get(0),
    )?;
    let archived_customers: i64 = conn.query_row(
        "SELECT COUNT(*) FROM customers WHERE business_id = ?1 AND deleted_at IS NOT NULL",
        [bid],
        |r| r.get(0),
    )?;
    let total_receivables_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(total_minor - paid_minor), 0) FROM sales_invoices
         WHERE business_id = ?1 AND status NOT IN ('CANCELLED', 'VOID') AND total_minor > paid_minor",
        [bid],
        |r| r.get(0),
    )?;
    let customers_with_balance: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT customer_id) FROM sales_invoices
         WHERE business_id = ?1 AND customer_id IS NOT NULL
           AND status NOT IN ('CANCELLED', 'VOID') AND total_minor > paid_minor",
        [bid],
        |r| r.get(0),
    )?;
    let open_activities: i64 = conn.query_row(
        "SELECT COUNT(*) FROM crm_activities WHERE business_id = ?1 AND status = 'OPEN'",
        [bid],
        |r| r.get(0),
    )?;
    let overdue_activities: i64 = conn.query_row(
        "SELECT COUNT(*) FROM crm_activities
         WHERE business_id = ?1 AND status = 'OPEN' AND due_date_ms IS NOT NULL AND due_date_ms < ?2",
        params![bid, now],
        |r| r.get(0),
    )?;
    let group_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM customer_groups WHERE business_id = ?1",
        [bid],
        |r| r.get(0),
    )?;
    Ok(CustomerDashboardSummary {
        total_customers,
        active_customers,
        archived_customers,
        customers_with_balance,
        total_receivables_minor,
        open_activities,
        overdue_activities,
        group_count,
    })
}
