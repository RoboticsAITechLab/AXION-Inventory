//! Phase 7 FFI router for Identity, Argon2id Auth, RBAC, Sessions,
//! Approval Workflows, and Append-Only Security Audit Events.
//!
//! Every protected security operation enforces `authorize_session` inside
//! trusted Rust BEFORE mutating or returning sensitive data.

use crate::{STATUS_BAD_REQUEST, STATUS_ERROR, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    ApprovalRequestRecord, Database, LoginSessionResult, PermissionRecord, SecurityEventRecord,
    SecurityPolicyRecord, SecurityRoleRecord, SessionSummary, UserRecord, assign_role_to_user,
    authenticate_user, authorize_session, change_password, create_custom_role, create_user,
    decide_approval_request, get_security_policy, has_any_user, list_approval_requests,
    list_permissions, list_roles, list_security_events, list_sessions, list_users, revoke_session,
    set_role_permissions, set_user_active, setup_initial_owner, submit_approval_request,
    validate_session_token,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum SecurityCommand {
    HasAnyUser,
    SetupInitialOwner {
        username: String,
        display_name: String,
        email: Option<String>,
        password: String,
    },
    AuthenticateUser {
        username: String,
        password: String,
        #[serde(default = "default_device")]
        device_label: String,
    },
    ValidateSession {
        session_token: String,
    },
    LogoutSession {
        session_token: String,
        session_id: String,
    },
    ChangePassword {
        session_token: String,
        current_password: String,
        new_password: String,
    },
    ListUsers {
        session_token: String,
    },
    CreateUser {
        session_token: String,
        username: String,
        display_name: String,
        email: Option<String>,
        phone: Option<String>,
        password: String,
        role_code: String,
    },
    SetUserActive {
        session_token: String,
        user_id: String,
        is_active: bool,
    },
    ListRoles {
        session_token: String,
    },
    ListPermissions,
    CreateCustomRole {
        session_token: String,
        code: String,
        display_name: String,
        description: Option<String>,
        #[serde(default)]
        approval_limit_minor: i64,
        permissions: Vec<String>,
    },
    SetRolePermissions {
        session_token: String,
        role_id: String,
        permissions: Vec<String>,
    },
    AssignRoleToUser {
        session_token: String,
        user_id: String,
        role_id: String,
    },
    SubmitApprovalRequest {
        session_token: String,
        workflow_type: String,
        entity_type: String,
        entity_id: String,
        amount_minor: i64,
        #[serde(default)]
        threshold_minor: i64,
        reason: String,
    },
    DecideApprovalRequest {
        session_token: String,
        request_id: String,
        approve: bool,
        notes: Option<String>,
    },
    ListApprovalRequests {
        session_token: String,
    },
    ListSessions {
        session_token: String,
    },
    RevokeSession {
        session_token: String,
        session_id: String,
        #[serde(default = "default_revoke_reason")]
        reason: String,
    },
    ListSecurityEvents {
        session_token: String,
    },
    GetSecurityPolicy {
        session_token: String,
    },
    CheckPermission {
        session_token: String,
        permission: String,
    },
}

fn default_device() -> String {
    "Windows Desktop".to_string()
}

fn default_revoke_reason() -> String {
    "admin_revoked".to_string()
}

#[derive(Serialize)]
struct UserDto {
    id: String,
    username: String,
    display_name: String,
    email: Option<String>,
    phone: Option<String>,
    is_active: bool,
    failed_login_count: i64,
    locked_until_ms: Option<i64>,
    last_login_at: Option<i64>,
    role_codes: Vec<String>,
}

impl From<UserRecord> for UserDto {
    fn from(r: UserRecord) -> Self {
        Self {
            id: r.id,
            username: r.username,
            display_name: r.display_name,
            email: r.email,
            phone: r.phone,
            is_active: r.is_active,
            failed_login_count: r.failed_login_count,
            locked_until_ms: r.locked_until_ms,
            last_login_at: r.last_login_at,
            role_codes: r.role_codes,
        }
    }
}

#[derive(Serialize)]
struct RoleDto {
    id: String,
    code: String,
    display_name: String,
    description: Option<String>,
    approval_limit_minor: i64,
    is_system: bool,
    is_active: bool,
    permissions: Vec<String>,
}

impl From<SecurityRoleRecord> for RoleDto {
    fn from(r: SecurityRoleRecord) -> Self {
        Self {
            id: r.id,
            code: r.code,
            display_name: r.display_name,
            description: r.description,
            approval_limit_minor: r.approval_limit_minor,
            is_system: r.is_system,
            is_active: r.is_active,
            permissions: r.permissions,
        }
    }
}

#[derive(Serialize)]
struct PermissionDto {
    id: String,
    module: String,
    description: String,
}

impl From<PermissionRecord> for PermissionDto {
    fn from(r: PermissionRecord) -> Self {
        Self {
            id: r.id,
            module: r.module,
            description: r.description,
        }
    }
}

#[derive(Serialize)]
struct LoginSessionDto {
    session_id: String,
    token: String,
    expires_at: i64,
    user: UserDto,
    permissions: Vec<String>,
}

impl From<LoginSessionResult> for LoginSessionDto {
    fn from(r: LoginSessionResult) -> Self {
        Self {
            session_id: r.session_id,
            token: r.token,
            expires_at: r.expires_at,
            user: UserDto::from(r.user),
            permissions: r.permissions,
        }
    }
}

#[derive(Serialize)]
struct SessionSummaryDto {
    id: String,
    user_id: String,
    username: String,
    device_label: String,
    created_at: i64,
    last_activity_at: i64,
    expires_at: i64,
    revoked_at: Option<i64>,
}

impl From<SessionSummary> for SessionSummaryDto {
    fn from(r: SessionSummary) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            username: r.username,
            device_label: r.device_label,
            created_at: r.created_at,
            last_activity_at: r.last_activity_at,
            expires_at: r.expires_at,
            revoked_at: r.revoked_at,
        }
    }
}

#[derive(Serialize)]
struct ApprovalRequestDto {
    id: String,
    workflow_type: String,
    entity_type: String,
    entity_id: String,
    amount_minor: i64,
    threshold_minor: i64,
    status: String,
    requested_by_user_id: String,
    requested_by_username: String,
    decided_by_user_id: Option<String>,
    reason: String,
    decision_notes: Option<String>,
    created_at: i64,
}

impl From<ApprovalRequestRecord> for ApprovalRequestDto {
    fn from(r: ApprovalRequestRecord) -> Self {
        Self {
            id: r.id,
            workflow_type: r.workflow_type,
            entity_type: r.entity_type,
            entity_id: r.entity_id,
            amount_minor: r.amount_minor,
            threshold_minor: r.threshold_minor,
            status: r.status,
            requested_by_user_id: r.requested_by_user_id,
            requested_by_username: r.requested_by_username,
            decided_by_user_id: r.decided_by_user_id,
            reason: r.reason,
            decision_notes: r.decision_notes,
            created_at: r.created_at,
        }
    }
}

#[derive(Serialize)]
struct SecurityEventDto {
    id: String,
    actor_user_id: Option<String>,
    action: String,
    outcome: String,
    entity_type: Option<String>,
    entity_id: Option<String>,
    metadata_json: Option<String>,
    created_at: i64,
}

impl From<SecurityEventRecord> for SecurityEventDto {
    fn from(r: SecurityEventRecord) -> Self {
        Self {
            id: r.id,
            actor_user_id: r.actor_user_id,
            action: r.action,
            outcome: r.outcome,
            entity_type: r.entity_type,
            entity_id: r.entity_id,
            metadata_json: r.metadata_json,
            created_at: r.created_at,
        }
    }
}

#[derive(Serialize)]
struct SecurityPolicyDto {
    max_failed_logins: i64,
    lockout_duration_ms: i64,
    session_ttl_ms: i64,
    idle_timeout_ms: i64,
    max_concurrent_sessions: i64,
    po_approval_threshold_minor: i64,
    expense_approval_threshold_minor: i64,
    payment_approval_threshold_minor: i64,
    journal_approval_threshold_minor: i64,
}

impl From<SecurityPolicyRecord> for SecurityPolicyDto {
    fn from(r: SecurityPolicyRecord) -> Self {
        Self {
            max_failed_logins: r.max_failed_logins,
            lockout_duration_ms: r.lockout_duration_ms,
            session_ttl_ms: r.session_ttl_ms,
            idle_timeout_ms: r.idle_timeout_ms,
            max_concurrent_sessions: r.max_concurrent_sessions,
            po_approval_threshold_minor: r.po_approval_threshold_minor,
            expense_approval_threshold_minor: r.expense_approval_threshold_minor,
            payment_approval_threshold_minor: r.payment_approval_threshold_minor,
            journal_approval_threshold_minor: r.journal_approval_threshold_minor,
        }
    }
}

#[derive(Serialize)]
struct ValidatedSessionDto {
    user_id: String,
    permissions: Vec<String>,
}

fn parse_uuid(s: &str, field: &str) -> Result<EntityId, (i32, String)> {
    EntityId::parse_str(s.trim()).map_err(|_| {
        err_json(
            STATUS_BAD_REQUEST,
            "INVALID_ID",
            format!("Invalid UUID for '{field}'."),
        )
    })
}

fn unauthorized_err(msg: String) -> (i32, String) {
    err_json(STATUS_ERROR, "UNAUTHORIZED", msg)
}

const SECURITY_OPS: &[&str] = &[
    "has_any_user",
    "setup_initial_owner",
    "authenticate_user",
    "validate_session",
    "logout_session",
    "change_password",
    "list_users",
    "create_user",
    "set_user_active",
    "list_roles",
    "list_permissions",
    "create_custom_role",
    "set_role_permissions",
    "assign_role_to_user",
    "submit_approval_request",
    "decide_approval_request",
    "list_approval_requests",
    "list_sessions",
    "revoke_session",
    "list_security_events",
    "get_security_policy",
    "check_permission",
];

fn required_permission_for_op(op: &str) -> Option<&'static str> {
    match op {
        // Catalog & Inventory
        "get_business_context"
        | "list_units"
        | "list_categories"
        | "list_brands"
        | "list_products"
        | "get_product"
        | "get_inventory_overview"
        | "list_inventory"
        | "get_product_stock_detail"
        | "list_stock_movements"
        | "reconcile_inventory" => Some("inventory.view"),
        "create_unit"
        | "create_category"
        | "create_brand"
        | "create_product"
        | "record_opening_stock" => Some("inventory.create"),
        "update_category" | "archive_category" | "restore_category" | "update_brand"
        | "archive_brand" | "update_product" | "archive_product" | "restore_product"
        | "delete_product" => Some("inventory.edit"),
        "record_stock_in"
        | "record_stock_out"
        | "record_stock_adjustment"
        | "record_damaged_goods"
        | "record_expired_goods" => Some("inventory.adjust"),

        // Procurement & Suppliers
        "list_suppliers"
        | "list_purchase_orders"
        | "list_po_items"
        | "list_grn_items"
        | "list_requisitions"
        | "list_purchase_invoices"
        | "get_customer_dashboard_summary"
        | "list_customer_groups"
        | "get_customer_profile"
        | "list_customer_transactions"
        | "list_customer_receivables"
        | "list_crm_activities"
        | "list_customer_sku_prices"
        | "resolve_customer_product_price"
        | "get_gst_summary"
        | "list_product_hsn_sac"
        | "get_hsn_sac_outward_summary"
        | "list_supplier_payments"
        | "list_supplier_payment_allocations"
        | "list_supplier_payables"
        | "get_supplier_directory_report"
        | "get_purchase_order_summary_report"
        | "get_goods_receipt_history_report"
        | "get_purchase_price_history_report"
        | "get_supplier_profile"
        | "list_supplier_products" => Some("procurement.view"),
        "create_supplier"
        | "create_supplier_profile"
        | "update_supplier_profile"
        | "create_supplier_product"
        | "update_supplier_product"
        | "delete_supplier_product"
        | "archive_supplier"
        | "set_supplier_active"
        | "create_purchase_order"
        | "receive_po_goods"
        | "receive_po_goods_to_warehouse"
        | "update_draft_purchase_order"
        | "record_supplier_payment"
        | "allocate_supplier_payment"
        | "reverse_supplier_payment"
        | "create_customer_group"
        | "update_customer_group"
        | "update_customer_profile"
        | "set_customer_active"
        | "archive_customer"
        | "restore_customer"
        | "create_crm_activity"
        | "update_crm_activity_status"
        | "create_customer_sku_price"
        | "set_customer_sku_price_active"
        | "post_sales_invoice_to_gl"
        | "post_sales_payment_to_gl"
        | "post_purchase_invoice_to_gl"
        | "post_supplier_payment_to_gl"
        | "save_accounting_settings"
        | "set_product_hsn_sac"
        | "create_requisition"
        | "create_purchase_return"
        | "create_purchase_return_with_gl"
        | "create_purchase_invoice" => Some("procurement.create"),
        "update_requisition_status" | "transition_po_status" => Some("procurement.approve"),

        // Sales & Customers
        "list_customers"
        | "list_sales_orders"
        | "list_so_items"
        | "list_sales_invoices"
        | "list_returnable_fulfilments"
        | "get_sales_return_detail"
        | "get_sales_analytics_summary"
        | "list_sales_invoice_payments"
        | "get_sales_order_detail"
        | "get_sales_invoice_document"
        | "get_enterprise_sales_insights"
        | "get_sales_by_product_report"
        | "get_sales_by_customer_report"
        | "list_sales_returns" => Some("sales.view"),
        "get_purchase_order_document" => Some("procurement.view"),
        "create_customer"
        | "create_sales_order"
        | "fulfil_sales_order_line"
        | "issue_sales_invoice"
        | "create_multiline_sales_return"
        | "create_multiline_sales_return_with_gl"
        | "create_sales_return" => Some("sales.create"),
        "record_sales_invoice_payment" | "record_sales_invoice_payment_with_gl" => {
            Some("payments.create")
        }

        // Accounting & BI
        "list_accounts"
        | "get_accounting_settings"
        | "list_accounting_periods"
        | "list_journal_entries"
        | "get_journal_entry_lines"
        | "get_general_ledger"
        | "get_trial_balance"
        | "get_profit_and_loss"
        | "get_balance_sheet"
        | "get_cash_flow_statement"
        | "get_ar_aging"
        | "get_ap_aging"
        | "list_bank_accounts"
        | "list_bank_statement_lines"
        | "list_expenses"
        | "get_inventory_valuation"
        | "get_inventory_valuation_layers"
        | "get_warehouse_valuation"
        | "get_fifo_layer_transfers"
        | "get_fifo_layer_consumptions"
        | "get_fifo_layer_returns"
        | "get_bi_dashboard_summary" => Some("accounting.view"),
        "create_account"
        | "archive_account"
        | "create_and_post_journal"
        | "reverse_journal_entry"
        | "post_cogs_for_fulfilment_to_gl"
        | "post_sales_return_to_gl"
        | "post_purchase_return_to_gl"
        | "record_cash_bank_transfer"
        | "import_bank_statement_lines"
        | "match_bank_statement_line" => Some("accounting.journal.post"),
        "create_accounting_period" | "set_accounting_period_status" => {
            Some("accounting.period.close")
        }
        "create_and_post_expense" => Some("payments.create"),

        // Reports & Backup
        "get_reports_summary" => Some("reports.export"),
        "create_backup" | "verify_backup" => Some("settings.manage"),

        // Phase 8 Data Protection Center
        "list_backup_manifests"
        | "get_storage_status"
        | "list_recovery_history"
        | "list_maintenance_history"
        | "get_backup_schedule" => Some("backup.view"),
        "create_managed_backup" => Some("backup.create"),
        "verify_managed_backup" => Some("backup.verify"),
        "restore_managed_backup" => Some("backup.restore"),
        "delete_managed_backup" => Some("backup.delete"),
        "save_backup_schedule" => Some("backup.schedule.manage"),
        "run_database_diagnostics" => Some("database.diagnostics"),
        "run_wal_checkpoint" | "run_database_optimize" => Some("database.maintenance"),

        // Warehouses & Stock Verification
        "list_warehouses"
        | "list_warehouse_stock"
        | "list_warehouse_transfers"
        | "list_stock_verifications"
        | "list_verification_items" => Some("inventory.view"),
        "create_warehouse"
        | "update_warehouse"
        | "set_warehouse_active"
        | "set_warehouse_stock"
        | "transfer_warehouse_stock"
        | "create_stock_verification"
        | "record_verification_count"
        | "cancel_stock_verification" => Some("inventory.adjust"),
        "post_stock_verification" => Some("inventory.approve"),

        // Part 1 International Business Config
        "save_business_profile"
        | "save_regional_settings"
        | "create_tax_profile"
        | "save_cloud_configuration" => Some("settings.manage"),

        _ => None,
    }
}

/// Enforces mandatory `session_token` authorization on Phase 3–6 business ops
/// **whenever at least one user exists** in the database (zero bypass possible).
/// Before first-run Owner setup (`has_any_user == false`), returns `None` so
/// initial onboarding and pre-auth setup remain reachable.
pub(crate) fn enforce_business_op_permission(
    db: &mut Database,
    bid: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    let val: serde_json::Value = serde_json::from_str(req_json).ok()?;
    let op = val.get("op").and_then(|v| v.as_str())?;
    let required_perm = required_permission_for_op(op)?;

    let users_exist = match has_any_user(db, bid) {
        Ok(b) => b,
        Err(e) => return Some(map_storage_err(e)),
    };
    if !users_exist {
        return None;
    }

    let Some(token) = val
        .get("session_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    else {
        return Some(unauthorized_err(format!(
            "AUTH_REQUIRED: sign in required before executing '{op}' (needs '{required_perm}')"
        )));
    };

    match authorize_session(db, bid, token, required_perm) {
        Ok(_) => None,
        Err(e) => Some(unauthorized_err(e.to_string())),
    }
}

/// Handles Phase 7 security & RBAC commands, enforcing Rust authorization before execution.
pub(crate) fn try_dispatch_security(
    db: &mut Database,
    bid: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    let val: serde_json::Value = serde_json::from_str(req_json).ok()?;
    let op = val.get("op").and_then(|v| v.as_str())?;
    if !SECURITY_OPS.contains(&op) {
        return None;
    }

    let cmd: SecurityCommand = match serde_json::from_value(val) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid security request: {e}"),
            ));
        }
    };

    let res = match cmd {
        SecurityCommand::HasAnyUser => match has_any_user(db, bid) {
            Ok(v) => ok_json(v),
            Err(e) => map_storage_err(e),
        },
        SecurityCommand::SetupInitialOwner {
            username,
            display_name,
            email,
            password,
        } => match setup_initial_owner(
            db,
            bid,
            &username,
            &display_name,
            email.as_deref(),
            &password,
        ) {
            Ok(v) => ok_json(UserDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        SecurityCommand::AuthenticateUser {
            username,
            password,
            device_label,
        } => match authenticate_user(db, bid, &username, &password, &device_label) {
            Ok(v) => ok_json(LoginSessionDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        SecurityCommand::ValidateSession { session_token } => {
            match validate_session_token(db, bid, &session_token) {
                Ok((uid, perms)) => ok_json(ValidatedSessionDto {
                    user_id: uid.to_string(),
                    permissions: perms,
                }),
                Err(e) => unauthorized_err(e.to_string()),
            }
        }
        SecurityCommand::LogoutSession {
            session_token,
            session_id,
        } => {
            let actor = match validate_session_token(db, bid, &session_token) {
                Ok((u, _)) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            let sid = match parse_uuid(&session_id, "session_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match revoke_session(db, bid, Some(actor), sid, "user_logout") {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::ChangePassword {
            session_token,
            current_password,
            new_password,
        } => {
            let actor = match validate_session_token(db, bid, &session_token) {
                Ok((u, _)) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            match change_password(db, bid, actor, &current_password, &new_password) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::ListUsers { session_token } => {
            if let Err(e) = authorize_session(db, bid, &session_token, "users.manage") {
                return Some(unauthorized_err(e.to_string()));
            }
            match list_users(db, bid) {
                Ok(v) => ok_json(v.into_iter().map(UserDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::CreateUser {
            session_token,
            username,
            display_name,
            email,
            phone,
            password,
            role_code,
        } => {
            let actor = match authorize_session(db, bid, &session_token, "users.manage") {
                Ok(u) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            match create_user(
                db,
                bid,
                actor,
                &username,
                &display_name,
                email.as_deref(),
                phone.as_deref(),
                &password,
                &role_code,
            ) {
                Ok(v) => ok_json(UserDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::SetUserActive {
            session_token,
            user_id,
            is_active,
        } => {
            let actor = match authorize_session(db, bid, &session_token, "users.manage") {
                Ok(u) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            let target = match parse_uuid(&user_id, "user_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match set_user_active(db, bid, actor, target, is_active) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::ListRoles { session_token } => {
            if let Err(e) = authorize_session(db, bid, &session_token, "roles.manage") {
                return Some(unauthorized_err(e.to_string()));
            }
            match list_roles(db, bid) {
                Ok(v) => ok_json(v.into_iter().map(RoleDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::ListPermissions => match list_permissions(db) {
            Ok(v) => ok_json(v.into_iter().map(PermissionDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        SecurityCommand::CreateCustomRole {
            session_token,
            code,
            display_name,
            description,
            approval_limit_minor,
            permissions,
        } => {
            let actor = match authorize_session(db, bid, &session_token, "roles.manage") {
                Ok(u) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            match create_custom_role(
                db,
                bid,
                actor,
                &code,
                &display_name,
                description.as_deref(),
                approval_limit_minor,
                &permissions,
            ) {
                Ok(v) => ok_json(RoleDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::SetRolePermissions {
            session_token,
            role_id,
            permissions,
        } => {
            let actor = match authorize_session(db, bid, &session_token, "roles.manage") {
                Ok(u) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            let rid = match parse_uuid(&role_id, "role_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match set_role_permissions(db, bid, actor, rid, &permissions) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::AssignRoleToUser {
            session_token,
            user_id,
            role_id,
        } => {
            let actor = match authorize_session(db, bid, &session_token, "users.manage") {
                Ok(u) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            let uid = match parse_uuid(&user_id, "user_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let rid = match parse_uuid(&role_id, "role_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match assign_role_to_user(db, bid, actor, uid, rid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::SubmitApprovalRequest {
            session_token,
            workflow_type,
            entity_type,
            entity_id,
            amount_minor,
            threshold_minor,
            reason,
        } => {
            let actor = match validate_session_token(db, bid, &session_token) {
                Ok((u, _)) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            match submit_approval_request(
                db,
                bid,
                actor,
                &workflow_type,
                &entity_type,
                &entity_id,
                amount_minor,
                threshold_minor,
                &reason,
            ) {
                Ok(v) => ok_json(ApprovalRequestDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::DecideApprovalRequest {
            session_token,
            request_id,
            approve,
            notes,
        } => {
            let actor = match validate_session_token(db, bid, &session_token) {
                Ok((u, _)) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            let req_id = match parse_uuid(&request_id, "request_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match decide_approval_request(db, bid, actor, req_id, approve, notes.as_deref()) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::ListApprovalRequests { session_token } => {
            if let Err(e) = validate_session_token(db, bid, &session_token) {
                return Some(unauthorized_err(e.to_string()));
            }
            match list_approval_requests(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(ApprovalRequestDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::ListSessions { session_token } => {
            if let Err(e) = authorize_session(db, bid, &session_token, "sessions.manage") {
                return Some(unauthorized_err(e.to_string()));
            }
            match list_sessions(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(SessionSummaryDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::RevokeSession {
            session_token,
            session_id,
            reason,
        } => {
            let actor = match authorize_session(db, bid, &session_token, "sessions.manage") {
                Ok(u) => u,
                Err(e) => return Some(unauthorized_err(e.to_string())),
            };
            let sid = match parse_uuid(&session_id, "session_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match revoke_session(db, bid, Some(actor), sid, &reason) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::ListSecurityEvents { session_token } => {
            if let Err(e) = authorize_session(db, bid, &session_token, "audit.view") {
                return Some(unauthorized_err(e.to_string()));
            }
            match list_security_events(db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(SecurityEventDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::GetSecurityPolicy { session_token } => {
            if let Err(e) = authorize_session(db, bid, &session_token, "settings.manage") {
                return Some(unauthorized_err(e.to_string()));
            }
            match get_security_policy(db, bid) {
                Ok(v) => ok_json(SecurityPolicyDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        SecurityCommand::CheckPermission {
            session_token,
            permission,
        } => match authorize_session(db, bid, &session_token, &permission) {
            Ok(_) => ok_json(true),
            Err(e) => unauthorized_err(e.to_string()),
        },
    };

    Some(res)
}
