//! SQLite storage engine for AXION Inventory.
//!
//! Rust (`axion-storage`) is the sole owner of the local SQLite database.
//! Provides WAL connection management, `BEGIN IMMEDIATE` transactions,
//! checksummed schema migrations, immutable stock ledger helpers, and
//! WAL-aware verified backup/restore primitives.

pub mod accounting;
pub mod accounting_integration;
pub mod backup;
pub mod catalog;
pub mod commerce;
pub mod commerce_returns;
pub mod config;
pub mod connection;
pub mod country_registry;
pub mod customer_crm;
pub mod customer_pricing;
pub mod dataprotection;
pub mod error;
pub mod fifo_reports;
pub mod hsn_sac;
pub mod inventory;
pub mod ledger;
pub mod migrations;
pub mod operations;
pub mod purchase_reports;
pub mod sales_analytics;
pub mod security;
pub mod supplier_payments;
pub mod supplier_profile;
pub mod tax_engine;

pub use accounting::{
    AccountRecord, AccountingPeriodRecord, AgingInvoiceRow, AgingReport, BalanceSheetReport,
    BankAccountView, BankStatementLineInput, BankStatementLineView, BiDashboardSummary,
    CashFlowReport, ExpenseRecord, GeneralLedgerReport, GeneralLedgerRow, JournalEntrySummary,
    JournalLineDetail, JournalLineInput, ProductValuationRow, ProfitAndLossReport, StatementLine,
    TrialBalanceReport, TrialBalanceRow, ValuationLayerDetailRow, WarehouseValuationRow,
    archive_account, create_account, create_accounting_period, create_and_post_expense,
    create_and_post_journal, get_ap_aging, get_ar_aging, get_balance_sheet,
    get_bi_dashboard_summary, get_cash_flow_statement, get_general_ledger,
    get_inventory_valuation_layers, get_inventory_valuation_summary, get_journal_entry_lines,
    get_profit_and_loss, get_trial_balance, get_warehouse_valuation_summary,
    import_bank_statement_lines, list_accounting_periods, list_accounts, list_bank_accounts,
    list_bank_statement_lines, list_expenses, list_journal_entries, match_bank_statement_line,
    record_cash_bank_transfer, reverse_journal_entry, seed_default_accounts,
    set_accounting_period_status,
};
pub use accounting_integration::{
    GstSummaryReport, compute_fulfilment_fifo_cogs_minor, compute_sales_return_restored_cost_minor,
    find_fulfilment_id_by_doc_no, find_purchase_return_id_by_doc_no, find_sales_payment_id,
    find_sales_return_id_by_doc_no, get_auto_post_gl, get_gst_summary,
    post_cogs_for_fulfilment_to_gl, post_purchase_invoice_to_gl, post_purchase_return_to_gl,
    post_sales_invoice_to_gl, post_sales_payment_to_gl, post_sales_return_to_gl,
    post_supplier_payment_to_gl, set_auto_post_gl,
};
pub use backup::{
    BackupReport, create_verified_backup, restore_verified_backup, verify_backup_file,
};
pub use catalog::{
    BrandRecord, BusinessContext, CategoryRecord, CreateProductInput, DEFAULT_UNITS, ProductPage,
    ProductQuery, ProductRecord, ProductSortField, ProductStatusFilter, SortDirection, UnitRecord,
    UpdateProductInput, archive_brand, archive_category, archive_product, create_brand,
    create_category, create_product, create_unit, delete_product, ensure_default_business,
    get_product, list_brands, list_categories, list_products, list_units, restore_category,
    restore_product, update_brand, update_category, update_product,
};
pub use commerce::{
    CustomerRecord, GrnItemSummary, PoItemSummary, PoLineInput, PurchaseInvoiceSummary,
    PurchaseOrderSummary, RequisitionSummary, SalesInvoiceSummary, SalesOrderSummary,
    SoItemSummary, SupplierRecord, archive_supplier, create_customer, create_purchase_invoice,
    create_purchase_order, create_purchase_return, create_purchase_return_with_invoice,
    create_requisition, create_sales_order, create_supplier, fulfil_sales_order_line,
    fulfil_sales_order_line_from_warehouse, issue_sales_invoice, list_customers, list_grn_items,
    list_po_items, list_purchase_invoices, list_purchase_orders, list_requisitions,
    list_sales_invoices, list_sales_orders, list_so_items, list_suppliers, receive_po_goods,
    receive_po_goods_to_warehouse, record_sales_invoice_payment, update_draft_purchase_order_lines,
    update_requisition_status,
};
pub use commerce_returns::{
    ReturnLineInput, ReturnableFulfilmentLine, SalesReturnDetail, SalesReturnDetailLine,
    SalesReturnSummary, create_multiline_sales_return, create_multiline_sales_return_with_invoice,
    create_sales_return, create_sales_return_for_fulfilment, get_sales_return_detail,
    list_returnable_fulfilments, list_sales_returns,
};
pub use config::{
    BusinessProfileRecord, CloudConfigRecord, RegionalSettingsRecord, TaxComponentInput,
    TaxComponentRecord, TaxProfileRecord, create_tax_profile, create_tax_profile_with_country,
    ensure_default_international_config, get_business_profile, get_cloud_configuration,
    get_regional_settings, list_tax_profiles, save_business_profile, save_cloud_configuration,
    save_regional_settings,
};
pub use connection::{Database, DatabaseConfig, SynchronousMode};
pub use country_registry::{
    BusinessTaxIdentifierInput, BusinessTaxIdentifierRecord, COUNTRIES, CURRENCIES,
    CountryMetadata, CurrencyMetadata, TaxIdTypeMetadata, delete_business_tax_identifier,
    find_country, list_business_tax_identifiers, list_countries, list_currencies,
    resolve_currency_metadata, save_business_tax_identifier,
};
pub use customer_crm::{
    CrmActivityRecord, CustomerDashboardSummary, CustomerGroupRecord, CustomerProfileRecord,
    CustomerReceivableRow, CustomerTransactionRow, UpdateCustomerProfileInput, archive_customer,
    create_crm_activity, create_customer_group, get_customer_dashboard_summary,
    get_customer_profile, list_crm_activities, list_customer_groups, list_customer_receivables,
    list_customer_transactions, restore_customer, set_customer_active, update_crm_activity_status,
    update_customer_group, update_customer_profile,
};
pub use customer_pricing::{
    CustomerSkuPriceRecord, ResolvedCustomerPrice, create_customer_sku_price,
    list_customer_sku_prices, resolve_customer_product_price, set_customer_sku_price_active,
};
pub use dataprotection::{
    BackupManifestRecord, BackupScheduleRecord, DatabaseDiagnosticsReport,
    MaintenanceHistoryRecord, RecoveryHistoryRecord, StorageStatusReport, VerificationReport,
    create_managed_backup, decrypt_backup_bytes, delete_managed_backup, encrypt_backup_bytes,
    get_backup_schedule, get_storage_status, list_backup_manifests, list_maintenance_history,
    list_recovery_history, restore_managed_backup_to_path, run_database_diagnostics,
    run_database_optimize, run_wal_checkpoint, save_backup_schedule, verify_managed_backup,
};
pub use error::StorageError;
pub use fifo_reports::{
    FifoLayerConsumptionReportRow, FifoLayerReturnReportRow, FifoLayerTransferReportRow,
    get_fifo_layer_consumptions, get_fifo_layer_returns, get_fifo_layer_transfers,
};
pub use hsn_sac::{
    HsnSacSummaryRow, ProductHsnSacRecord, get_hsn_sac_outward_summary, list_product_hsn_sac,
    set_product_hsn_sac,
};
pub use inventory::{
    InventoryItemRecord, InventoryMovementInput, InventoryOverview, InventoryPage, InventoryQuery,
    InventorySortField, MovementHistoryQuery, MovementPage, ProductStockDetail,
    ReconciliationDiscrepancy, ReconciliationReport, StockMovementView, StockStatusFilter,
    get_inventory_overview, get_product_stock_detail, list_inventory, list_stock_movements,
    reconcile_inventory, record_damaged_goods, record_expired_goods, record_opening_stock,
    record_stock_adjustment, record_stock_in, record_stock_out,
};
pub use ledger::{StockMovementEntry, record_stock_movement, sum_ledger_balance};
pub use migrations::{
    AppliedMigration, MIGRATIONS, Migration, apply_migrations, compute_checksum,
    current_schema_version, list_applied_migrations, run_migrations,
};
pub use operations::{
    StockVerificationItemRecord, StockVerificationSummary, WarehouseRecord, WarehouseStockRow,
    WarehouseTransferRecord, cancel_stock_verification, create_stock_verification,
    create_warehouse, ensure_default_warehouse, list_stock_verifications, list_verification_items,
    list_warehouse_stock, list_warehouse_transfers, list_warehouses, post_stock_verification,
    record_verification_count, set_warehouse_active, set_warehouse_stock_allocation,
    transfer_warehouse_stock, update_warehouse,
};
pub use purchase_reports::{
    GoodsReceiptReportRow, PurchaseOrderReportRow, PurchasePriceHistoryRow,
    SupplierDirectoryReportRow, get_goods_receipt_history_report,
    get_purchase_order_summary_report, get_purchase_price_history_report,
    get_supplier_directory_report, set_supplier_active, transition_purchase_order_status,
};
pub use sales_analytics::{
    DocumentLineItemRecord, EnterpriseSalesInsights, PaymentMethodBreakdownRow,
    PurchaseOrderDocumentRecord, SalesAnalyticsSummary, SalesCustomerReportRow,
    SalesInvoiceDocumentRecord, SalesInvoicePaymentRow, SalesOrderDetail, SalesOrderDetailLine,
    SalesProductReportRow, get_enterprise_sales_insights, get_purchase_order_document,
    get_sales_analytics_summary, get_sales_by_customer_report, get_sales_by_product_report,
    get_sales_invoice_document, get_sales_order_detail, list_sales_invoice_payments,
};
pub use security::{
    ApprovalRequestRecord, LoginSessionResult, PermissionRecord, SecurityEventRecord,
    SecurityPolicyRecord, SecurityRoleRecord, SessionSummary, UserRecord, assign_role_to_user,
    authenticate_user, authorize_session, change_password, create_custom_role, create_user,
    decide_approval_request, get_security_policy, has_any_user, hash_password,
    list_approval_requests, list_permissions, list_roles, list_security_events, list_sessions,
    list_users, revoke_session, seed_default_security, set_role_permissions, set_user_active,
    setup_initial_owner, submit_approval_request, validate_session_token, verify_password,
};
pub use supplier_payments::{
    SupplierAllocationInput, SupplierPayableSummary, SupplierPaymentAllocationSummary,
    SupplierPaymentSummary, allocate_supplier_payment, list_supplier_payables,
    list_supplier_payment_allocations, list_supplier_payments, record_supplier_payment,
    reverse_supplier_payment,
};
pub use supplier_profile::{
    SupplierProductInput, SupplierProductRecord, SupplierProfile, SupplierProfileInput,
    create_supplier_product, create_supplier_profile, delete_supplier_product,
    get_supplier_profile, list_supplier_products, update_supplier_product, update_supplier_profile,
};
pub use tax_engine::{
    TaxBreakdownLineRecord, calculate_tax_preview, list_tax_breakdown_for_document,
    snapshot_tax_breakdown_for_line,
};
