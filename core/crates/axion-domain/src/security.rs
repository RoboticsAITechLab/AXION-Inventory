//! Pure RBAC permission catalog, identity validation, and approval policy rules.
//!
//! Enforces strict default-deny authorization: any unknown or unassigned
//! permission identifier evaluates to `false`.

use crate::DomainError;

/// A granular permission definition in the AXION RBAC catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionDef {
    /// Canonical permission ID (e.g. `"inventory.adjust"`).
    pub id: &'static str,
    /// Owning module name.
    pub module: &'static str,
    /// Human-readable description.
    pub description: &'static str,
}

/// Complete catalog of granular permissions enforced in Rust.
pub const ALL_PERMISSIONS: &[PermissionDef] = &[
    // Inventory
    PermissionDef {
        id: "inventory.view",
        module: "inventory",
        description: "View stock levels and ledger history",
    },
    PermissionDef {
        id: "inventory.create",
        module: "inventory",
        description: "Create products and opening stock",
    },
    PermissionDef {
        id: "inventory.edit",
        module: "inventory",
        description: "Edit products, categories, brands, and units",
    },
    PermissionDef {
        id: "inventory.adjust",
        module: "inventory",
        description: "Record stock adjustments, damaged, or expired stock",
    },
    PermissionDef {
        id: "inventory.approve",
        module: "inventory",
        description: "Approve stock adjustments",
    },
    // Procurement
    PermissionDef {
        id: "procurement.view",
        module: "procurement",
        description: "View suppliers, requisitions, POs, and GRNs",
    },
    PermissionDef {
        id: "procurement.create",
        module: "procurement",
        description: "Create purchase requisitions, POs, GRNs, and returns",
    },
    PermissionDef {
        id: "procurement.approve",
        module: "procurement",
        description: "Approve purchase orders and purchase returns",
    },
    // Sales
    PermissionDef {
        id: "sales.view",
        module: "sales",
        description: "View customers, sales orders, and invoices",
    },
    PermissionDef {
        id: "sales.create",
        module: "sales",
        description: "Create sales orders, fulfilments, invoices, and returns",
    },
    PermissionDef {
        id: "sales.discount.approve",
        module: "sales",
        description: "Approve elevated sales discounts",
    },
    // Accounting
    PermissionDef {
        id: "accounting.view",
        module: "accounting",
        description: "View CoA, journals, GL, statements, and BI",
    },
    PermissionDef {
        id: "accounting.journal.create",
        module: "accounting",
        description: "Create draft or manual journal entries",
    },
    PermissionDef {
        id: "accounting.journal.post",
        module: "accounting",
        description: "Post and reverse balanced journal entries",
    },
    PermissionDef {
        id: "accounting.period.close",
        module: "accounting",
        description: "Close, lock, or reopen accounting periods",
    },
    // Payments & Expenses
    PermissionDef {
        id: "payments.create",
        module: "payments",
        description: "Record customer receipts, supplier payments, and expenses",
    },
    PermissionDef {
        id: "payments.approve",
        module: "payments",
        description: "Approve payments and operating expenses",
    },
    // Reports
    PermissionDef {
        id: "reports.export",
        module: "reports",
        description: "Export CSV/PDF business and financial reports",
    },
    // Security & Administration
    PermissionDef {
        id: "users.manage",
        module: "security",
        description: "Create, update, unlock, and deactivate users",
    },
    PermissionDef {
        id: "roles.manage",
        module: "security",
        description: "Create, edit, clone roles and assign permissions",
    },
    PermissionDef {
        id: "settings.manage",
        module: "security",
        description: "Manage business, security policies, and backups",
    },
    PermissionDef {
        id: "audit.view",
        module: "security",
        description: "View append-only security audit events",
    },
    PermissionDef {
        id: "sessions.manage",
        module: "security",
        description: "Inspect and revoke active user sessions",
    },
    // Data Protection & System Health
    PermissionDef {
        id: "backup.view",
        module: "dataprotection",
        description: "View backup manifests, health, and storage status",
    },
    PermissionDef {
        id: "backup.create",
        module: "dataprotection",
        description: "Create manual or encrypted backups",
    },
    PermissionDef {
        id: "backup.verify",
        module: "dataprotection",
        description: "Run structural and isolated restore verification",
    },
    PermissionDef {
        id: "backup.restore",
        module: "dataprotection",
        description: "Restore database from a verified backup",
    },
    PermissionDef {
        id: "backup.delete",
        module: "dataprotection",
        description: "Delete eligible unprotected backups",
    },
    PermissionDef {
        id: "backup.schedule.manage",
        module: "dataprotection",
        description: "Configure backup schedules and retention policies",
    },
    PermissionDef {
        id: "database.diagnostics",
        module: "dataprotection",
        description: "Run read-only database health and integrity checks",
    },
    PermissionDef {
        id: "database.maintenance",
        module: "dataprotection",
        description: "Run WAL checkpoints and database optimization",
    },
    PermissionDef {
        id: "database.recovery",
        module: "dataprotection",
        description: "Execute disaster recovery workflows",
    },
];

/// Default system role definition.
#[derive(Debug, Clone, Copy)]
pub struct DefaultRoleDef {
    /// Canonical uppercase role code.
    pub code: &'static str,
    /// Human-readable role name.
    pub display_name: &'static str,
    /// Role summary.
    pub description: &'static str,
    /// Default financial approval limit in minor currency units (0 = unlimited for Owner).
    pub approval_limit_minor: i64,
    /// Assigned permissions.
    pub permissions: &'static [&'static str],
}

/// Built-in default roles following least privilege.
pub const DEFAULT_ROLES: &[DefaultRoleDef] = &[
    DefaultRoleDef {
        code: "OWNER",
        display_name: "Owner",
        description: "Full unrestricted business ownership and recovery authority.",
        approval_limit_minor: 0,
        permissions: &[
            "inventory.view",
            "inventory.create",
            "inventory.edit",
            "inventory.adjust",
            "inventory.approve",
            "procurement.view",
            "procurement.create",
            "procurement.approve",
            "sales.view",
            "sales.create",
            "sales.discount.approve",
            "accounting.view",
            "accounting.journal.create",
            "accounting.journal.post",
            "accounting.period.close",
            "payments.create",
            "payments.approve",
            "reports.export",
            "users.manage",
            "roles.manage",
            "settings.manage",
            "audit.view",
            "sessions.manage",
            "backup.view",
            "backup.create",
            "backup.verify",
            "backup.restore",
            "backup.delete",
            "backup.schedule.manage",
            "database.diagnostics",
            "database.maintenance",
            "database.recovery",
        ],
    },
    DefaultRoleDef {
        code: "ADMINISTRATOR",
        display_name: "Administrator",
        description: "System and user administration without unrestricted owner recovery.",
        approval_limit_minor: 100_000_000,
        permissions: &[
            "inventory.view",
            "inventory.create",
            "inventory.edit",
            "inventory.adjust",
            "inventory.approve",
            "procurement.view",
            "procurement.create",
            "procurement.approve",
            "sales.view",
            "sales.create",
            "sales.discount.approve",
            "accounting.view",
            "reports.export",
            "users.manage",
            "roles.manage",
            "settings.manage",
            "audit.view",
            "sessions.manage",
            "backup.view",
            "backup.create",
            "backup.verify",
            "backup.schedule.manage",
            "database.diagnostics",
            "database.maintenance",
        ],
    },
    DefaultRoleDef {
        code: "MANAGER",
        display_name: "Manager",
        description: "Operational management and approvals across inventory, sales, and procurement.",
        approval_limit_minor: 5_000_000,
        permissions: &[
            "inventory.view",
            "inventory.create",
            "inventory.edit",
            "inventory.adjust",
            "inventory.approve",
            "procurement.view",
            "procurement.create",
            "procurement.approve",
            "sales.view",
            "sales.create",
            "sales.discount.approve",
            "accounting.view",
            "payments.create",
            "payments.approve",
            "reports.export",
        ],
    },
    DefaultRoleDef {
        code: "ACCOUNTANT",
        display_name: "Accountant",
        description: "Full double-entry accounting, financial statements, and payment recording.",
        approval_limit_minor: 2_500_000,
        permissions: &[
            "accounting.view",
            "accounting.journal.create",
            "accounting.journal.post",
            "accounting.period.close",
            "payments.create",
            "payments.approve",
            "procurement.view",
            "sales.view",
            "reports.export",
        ],
    },
    DefaultRoleDef {
        code: "INVENTORY_MANAGER",
        display_name: "Inventory Manager",
        description: "Product catalog management, stock movements, and stock adjustment approval.",
        approval_limit_minor: 500_000,
        permissions: &[
            "inventory.view",
            "inventory.create",
            "inventory.edit",
            "inventory.adjust",
            "inventory.approve",
            "procurement.view",
            "reports.export",
        ],
    },
    DefaultRoleDef {
        code: "PROCUREMENT_OFFICER",
        display_name: "Procurement Officer",
        description: "Supplier profiles, requisitions, purchase orders, and goods receipt.",
        approval_limit_minor: 1_000_000,
        permissions: &["procurement.view", "procurement.create", "inventory.view"],
    },
    DefaultRoleDef {
        code: "SALES_EXECUTIVE",
        display_name: "Sales Executive",
        description: "Customer management, sales orders, fulfilments, and invoicing.",
        approval_limit_minor: 200_000,
        permissions: &[
            "sales.view",
            "sales.create",
            "inventory.view",
            "payments.create",
        ],
    },
    DefaultRoleDef {
        code: "CASHIER",
        display_name: "Cashier",
        description: "Point-of-sale billing and customer receipt recording.",
        approval_limit_minor: 0,
        permissions: &[
            "sales.view",
            "sales.create",
            "payments.create",
            "inventory.view",
        ],
    },
];

/// Returns `true` only if `permission_id` exists in the authoritative catalog.
pub fn is_permission_known(permission_id: &str) -> bool {
    ALL_PERMISSIONS.iter().any(|p| p.id == permission_id)
}

/// Evaluates whether a granted permission slice authorizes `required`.
///
/// Strictly **default-deny**: unknown permissions or missing entries always return `false`.
pub fn evaluate_permission(granted: &[String], required: &str) -> bool {
    if !is_permission_known(required) {
        return false;
    }
    granted.iter().any(|g| g == required)
}

/// Normalizes and validates a username (3–40 ASCII alphanumeric, `_`, `.`, or `-`).
pub fn validate_username(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.len() < 3 || trimmed.len() > 40 {
        return Err(DomainError::Validation {
            field: "username",
            message: "username must be between 3 and 40 characters".to_string(),
        });
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-'))
    {
        return Err(DomainError::Validation {
            field: "username",
            message: "username may only contain letters, digits, '.', '_' or '-'".to_string(),
        });
    }
    Ok(trimmed)
}

/// Enforces baseline password strength policy (minimum 8 chars, letter + digit).
pub fn validate_password_strength(password: &str) -> Result<(), DomainError> {
    if password.len() < 8 {
        return Err(DomainError::Validation {
            field: "password",
            message: "password must be at least 8 characters long".to_string(),
        });
    }
    if password.len() > 128 {
        return Err(DomainError::Validation {
            field: "password",
            message: "password must not exceed 128 characters".to_string(),
        });
    }
    let has_alpha = password.chars().any(|c| c.is_ascii_alphabetic());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    if !has_alpha || !has_digit {
        return Err(DomainError::Validation {
            field: "password",
            message: "password must include at least one letter and one digit".to_string(),
        });
    }
    Ok(())
}

/// Validates separation of duties so a user cannot approve their own request.
pub fn check_separation_of_duties(
    requester_id: &str,
    approver_id: &str,
) -> Result<(), DomainError> {
    if requester_id == approver_id {
        return Err(DomainError::Validation {
            field: "approver",
            message: "separation of duties violation: self-approval is prohibited".to_string(),
        });
    }
    Ok(())
}

/// Validates supported approval workflow type identifiers.
pub fn validate_workflow_type(workflow_type: &str) -> Result<String, DomainError> {
    let up = workflow_type.trim().to_ascii_uppercase();
    match up.as_str() {
        "PURCHASE_ORDER" | "PURCHASE_RETURN" | "SALES_DISCOUNT" | "EXPENSE" | "PAYMENT"
        | "STOCK_ADJUSTMENT" | "JOURNAL_POST" => Ok(up),
        other => Err(DomainError::Validation {
            field: "workflow_type",
            message: format!("unsupported approval workflow type: {other}"),
        }),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn default_deny_rejects_unknown_and_missing_permissions() {
        let granted = vec!["inventory.view".to_string(), "sales.view".to_string()];
        assert!(evaluate_permission(&granted, "inventory.view"));
        assert!(!evaluate_permission(&granted, "accounting.journal.post"));
        assert!(!evaluate_permission(&granted, "made_up.super_admin"));
    }

    #[test]
    fn validates_username_password_and_separation_of_duties() {
        assert_eq!(validate_username("  Alice_01 ").unwrap(), "alice_01");
        assert!(validate_username("ab").is_err());
        assert!(validate_username("bad user!").is_err());

        assert!(validate_password_strength("StrongPass9").is_ok());
        assert!(validate_password_strength("short1").is_err());
        assert!(validate_password_strength("NoDigitsHere").is_err());

        assert!(check_separation_of_duties("u1", "u2").is_ok());
        assert!(check_separation_of_duties("u1", "u1").is_err());
    }
}
