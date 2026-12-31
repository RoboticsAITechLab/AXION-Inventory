//! Versioned C ABI exports for AXION Inventory (`axion_core.dll`).
//!
//! Engineering invariants:
//! - Every exported `extern "C"` function must prevent Rust panics from unwinding
//!   across the FFI boundary via `std::panic::catch_unwind`.
//! - Memory allocated by Rust is freed exclusively by `axion_buffer_free` /
//!   `axion_engine_close`.
//! - Every `unsafe` block/attribute is minimal and carries a `# Safety` justification.

mod accounting;
mod accounting_integration;
mod config;
mod customer_crm;
mod dataprotection;
mod hsn_sac;
mod operations;
mod security;
mod supplier_payments;

use axion_domain::EntityId;
use axion_storage::{
    BrandRecord, BusinessContext, CategoryRecord, CreateProductInput, CustomerRecord, Database,
    DatabaseConfig, GrnItemSummary, InventoryItemRecord, InventoryMovementInput, InventoryOverview,
    InventoryPage, InventoryQuery, InventorySortField, MovementHistoryQuery, MovementPage,
    PoItemSummary, PoLineInput, ProductPage, ProductQuery, ProductRecord, ProductSortField,
    ProductStatusFilter, ProductStockDetail, PurchaseInvoiceSummary, PurchaseOrderSummary,
    ReconciliationDiscrepancy, ReconciliationReport, RequisitionSummary, SalesInvoiceSummary,
    SalesOrderSummary, SalesReturnSummary, SoItemSummary, SortDirection, StockMovementView,
    StockStatusFilter, StorageError, SupplierRecord, UnitRecord, UpdateProductInput, archive_brand,
    archive_category, archive_product, archive_supplier, create_brand, create_category,
    create_customer, create_multiline_sales_return_with_invoice, create_product,
    create_purchase_invoice, create_purchase_order, create_purchase_return_with_invoice,
    create_requisition, create_sales_order, create_sales_return_for_fulfilment, create_supplier,
    create_unit, create_verified_backup, delete_product, ensure_default_business,
    find_fulfilment_id_by_doc_no, find_purchase_return_id_by_doc_no, find_sales_payment_id,
    find_sales_return_id_by_doc_no, fulfil_sales_order_line, get_auto_post_gl,
    get_inventory_overview, get_product, get_product_stock_detail, get_sales_return_detail,
    issue_sales_invoice, list_brands, list_categories, list_customers, list_grn_items,
    list_inventory, list_po_items, list_products, list_purchase_invoices, list_purchase_orders,
    list_requisitions, list_returnable_fulfilments, list_sales_invoices, list_sales_orders,
    list_sales_returns, list_so_items, list_stock_movements, list_suppliers, list_units,
    post_cogs_for_fulfilment_to_gl, post_purchase_invoice_to_gl, post_purchase_return_to_gl,
    post_sales_invoice_to_gl, post_sales_payment_to_gl, post_sales_return_to_gl, receive_po_goods,
    reconcile_inventory, record_damaged_goods, record_expired_goods, record_opening_stock,
    record_sales_invoice_payment, record_stock_adjustment, record_stock_in, record_stock_out,
    restore_category, restore_product, run_migrations, update_brand, update_category,
    update_product, update_requisition_status, verify_backup_file,
};
use serde::{Deserialize, Serialize};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

/// Status code: success.
pub const STATUS_OK: i32 = 0;
/// Status code: invalid pointer or UTF-8 argument.
pub const STATUS_INVALID_ARG: i32 = 1;
/// Status code: malformed JSON or command payload error.
pub const STATUS_BAD_REQUEST: i32 = 2;
/// Status code: domain/storage operation error (details in JSON envelope).
pub const STATUS_ERROR: i32 = 3;
/// Status code: unexpected Rust panic caught at FFI boundary.
pub const STATUS_PANIC: i32 = -1;

/// Opaque engine handle owned by C# `SafeHandle`.
pub struct AxionEngineHandle {
    state: Mutex<EngineState>,
}

struct EngineState {
    db: Database,
    business: BusinessContext,
    db_path: std::path::PathBuf,
}

#[derive(Serialize)]
struct FfiEnvelope<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<FfiError>,
}

#[derive(Serialize)]
struct FfiError {
    code: &'static str,
    message: String,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Command {
    GetBusinessContext,
    ListUnits,
    CreateUnit {
        code: String,
        name: String,
        allow_fractional: bool,
    },
    ListCategories {
        #[serde(default)]
        include_archived: bool,
    },
    CreateCategory {
        name: String,
        parent_id: Option<String>,
    },
    UpdateCategory {
        id: String,
        name: String,
    },
    ArchiveCategory {
        id: String,
    },
    RestoreCategory {
        id: String,
    },
    ListBrands {
        #[serde(default)]
        include_archived: bool,
    },
    CreateBrand {
        name: String,
    },
    UpdateBrand {
        id: String,
        name: String,
    },
    ArchiveBrand {
        id: String,
    },
    ListProducts {
        search: Option<String>,
        category_id: Option<String>,
        brand_id: Option<String>,
        #[serde(default = "default_status")]
        status: String,
        #[serde(default = "default_sort_by")]
        sort_by: String,
        #[serde(default = "default_sort_dir")]
        sort_dir: String,
        #[serde(default = "default_page")]
        page: u32,
        #[serde(default = "default_page_size")]
        page_size: u32,
    },
    GetProduct {
        id: String,
    },
    CreateProduct {
        category_id: Option<String>,
        brand_id: Option<String>,
        unit_id: String,
        sku: String,
        barcode: Option<String>,
        name: String,
        description: Option<String>,
        image_ref: Option<String>,
        currency_code: String,
        cost_price_minor: i64,
        sale_price_minor: i64,
        tax_rate_bps: i64,
        reorder_level_scaled: i64,
    },
    UpdateProduct {
        id: String,
        category_id: Option<String>,
        brand_id: Option<String>,
        unit_id: String,
        sku: String,
        barcode: Option<String>,
        name: String,
        description: Option<String>,
        image_ref: Option<String>,
        currency_code: String,
        cost_price_minor: i64,
        sale_price_minor: i64,
        tax_rate_bps: i64,
        reorder_level_scaled: i64,
    },
    ArchiveProduct {
        id: String,
    },
    RestoreProduct {
        id: String,
    },
    DeleteProduct {
        id: String,
    },
    GetInventoryOverview,
    ListInventory {
        search: Option<String>,
        category_id: Option<String>,
        #[serde(default = "default_inv_status")]
        status: String,
        #[serde(default = "default_sort_by")]
        sort_by: String,
        #[serde(default = "default_sort_dir")]
        sort_dir: String,
        #[serde(default = "default_page")]
        page: u32,
        #[serde(default = "default_page_size")]
        page_size: u32,
    },
    GetProductStockDetail {
        product_id: String,
    },
    RecordOpeningStock {
        product_id: String,
        quantity_scaled: i64,
        reason: Option<String>,
        idempotency_key: Option<String>,
    },
    RecordStockIn {
        product_id: String,
        quantity_scaled: i64,
        reason: String,
        idempotency_key: Option<String>,
    },
    RecordStockOut {
        product_id: String,
        quantity_scaled: i64,
        reason: String,
        idempotency_key: Option<String>,
    },
    RecordStockAdjustment {
        product_id: String,
        quantity_scaled: i64,
        reason: String,
        idempotency_key: Option<String>,
    },
    RecordDamagedGoods {
        product_id: String,
        quantity_scaled: i64,
        reason: String,
        idempotency_key: Option<String>,
    },
    RecordExpiredGoods {
        product_id: String,
        quantity_scaled: i64,
        reason: String,
        idempotency_key: Option<String>,
    },
    ListStockMovements {
        product_id: Option<String>,
        movement_type: Option<String>,
        search: Option<String>,
        from_timestamp_ms: Option<i64>,
        to_timestamp_ms: Option<i64>,
        #[serde(default = "default_page")]
        page: u32,
        #[serde(default = "default_page_size")]
        page_size: u32,
    },
    ReconcileInventory,
    ListSuppliers {
        search: Option<String>,
    },
    CreateSupplier {
        supplier_code: Option<String>,
        name: String,
        contact_name: Option<String>,
        phone: Option<String>,
        email: Option<String>,
    },
    ArchiveSupplier {
        id: String,
    },
    ListCustomers {
        search: Option<String>,
    },
    CreateCustomer {
        customer_code: Option<String>,
        #[serde(default = "default_customer_type")]
        customer_type: String,
        name: String,
        phone: Option<String>,
        email: Option<String>,
        #[serde(default)]
        credit_limit_minor: i64,
    },
    ListPurchaseOrders,
    CreatePurchaseOrder {
        supplier_id: String,
        currency_code: String,
        #[serde(default)]
        shipping_minor: i64,
        notes: Option<String>,
        product_id: String,
        ordered_scaled: i64,
        unit_cost_minor: i64,
        #[serde(default)]
        discount_bps: i64,
        #[serde(default)]
        tax_rate_bps: i64,
    },
    ListPoItems {
        po_id: String,
    },
    ReceivePoGoods {
        po_id: String,
        po_item_id: String,
        product_id: String,
        accepted_scaled: i64,
        #[serde(default)]
        rejected_scaled: i64,
        unit_cost_minor: i64,
        delivery_ref: Option<String>,
        idempotency_key: Option<String>,
    },
    ListSalesOrders,
    CreateSalesOrder {
        customer_id: Option<String>,
        currency_code: String,
        #[serde(default)]
        shipping_minor: i64,
        product_id: String,
        ordered_scaled: i64,
        unit_price_minor: i64,
        #[serde(default)]
        discount_bps: i64,
        #[serde(default)]
        tax_rate_bps: i64,
    },
    ListSoItems {
        so_id: String,
    },
    FulfilSalesOrderLine {
        so_id: String,
        so_item_id: String,
        product_id: String,
        quantity_scaled: i64,
        idempotency_key: Option<String>,
    },
    ListSalesInvoices,
    IssueSalesInvoice {
        customer_id: Option<String>,
        so_id: Option<String>,
        currency_code: String,
        total_minor: i64,
        #[serde(default)]
        tax_minor: i64,
    },
    RecordSalesInvoicePayment {
        invoice_id: String,
        method: String,
        currency_code: String,
        amount_minor: i64,
        external_ref: Option<String>,
        idempotency_key: Option<String>,
    },
    RecordSalesInvoicePaymentWithGl {
        invoice_id: String,
        method: String,
        currency_code: String,
        amount_minor: i64,
        external_ref: Option<String>,
        idempotency_key: Option<String>,
    },
    ListRequisitions,
    CreateRequisition {
        product_id: String,
        quantity_scaled: i64,
        justification: Option<String>,
    },
    UpdateRequisitionStatus {
        id: String,
        status: String,
    },
    ListGrnItems,
    CreatePurchaseReturn {
        grn_item_id: String,
        quantity_scaled: i64,
        unit_cost_minor: i64,
        reason: String,
        idempotency_key: Option<String>,
        #[serde(default)]
        original_invoice_id: Option<String>,
    },
    CreatePurchaseReturnWithGl {
        grn_item_id: String,
        quantity_scaled: i64,
        unit_cost_minor: i64,
        reason: String,
        idempotency_key: Option<String>,
        #[serde(default)]
        original_invoice_id: Option<String>,
    },
    ListPurchaseInvoices,
    CreatePurchaseInvoice {
        supplier_id: String,
        po_id: Option<String>,
        supplier_invoice_no: String,
        currency_code: String,
        total_minor: i64,
        #[serde(default)]
        tax_minor: i64,
    },
    ListSalesReturns,
    ListReturnableFulfilments,
    CreateMultilineSalesReturn {
        fulfilment_id: String,
        lines: Vec<ReturnLineReq>,
        refund_method: String,
        reason: String,
        #[serde(default)]
        idempotency_key: Option<String>,
        #[serde(default)]
        original_invoice_id: Option<String>,
    },
    CreateMultilineSalesReturnWithGl {
        fulfilment_id: String,
        lines: Vec<ReturnLineReq>,
        refund_method: String,
        reason: String,
        #[serde(default)]
        idempotency_key: Option<String>,
        #[serde(default)]
        original_invoice_id: Option<String>,
    },
    GetSalesReturnDetail {
        return_id: String,
    },
    SetSupplierActive {
        supplier_id: String,
        is_active: bool,
    },
    TransitionPoStatus {
        po_id: String,
        target_status: String,
    },
    GetSupplierDirectoryReport,
    GetPurchaseOrderSummaryReport {
        #[serde(default)]
        outstanding_only: bool,
    },
    GetGoodsReceiptHistoryReport,
    GetPurchasePriceHistoryReport,
    GetSupplierProfile {
        supplier_id: String,
    },
    CreateSupplierProfile {
        #[serde(default)]
        supplier_code: Option<String>,
        name: String,
        #[serde(default)]
        legal_name: Option<String>,
        #[serde(default)]
        contact_name: Option<String>,
        #[serde(default)]
        phone: Option<String>,
        #[serde(default)]
        email: Option<String>,
        #[serde(default)]
        website: Option<String>,
        #[serde(default)]
        tax_identifier: Option<String>,
        #[serde(default)]
        billing_address: Option<String>,
        #[serde(default)]
        shipping_address: Option<String>,
        #[serde(default)]
        city: Option<String>,
        #[serde(default)]
        state: Option<String>,
        #[serde(default)]
        country: Option<String>,
        #[serde(default)]
        postal_code: Option<String>,
        #[serde(default)]
        payment_terms_days: i64,
        #[serde(default)]
        currency_code: Option<String>,
        #[serde(default)]
        credit_limit_minor: i64,
        #[serde(default)]
        lead_time_days: i64,
        #[serde(default)]
        notes: Option<String>,
    },
    UpdateSupplierProfile {
        supplier_id: String,
        #[serde(default)]
        supplier_code: Option<String>,
        name: String,
        #[serde(default)]
        legal_name: Option<String>,
        #[serde(default)]
        contact_name: Option<String>,
        #[serde(default)]
        phone: Option<String>,
        #[serde(default)]
        email: Option<String>,
        #[serde(default)]
        website: Option<String>,
        #[serde(default)]
        tax_identifier: Option<String>,
        #[serde(default)]
        billing_address: Option<String>,
        #[serde(default)]
        shipping_address: Option<String>,
        #[serde(default)]
        city: Option<String>,
        #[serde(default)]
        state: Option<String>,
        #[serde(default)]
        country: Option<String>,
        #[serde(default)]
        postal_code: Option<String>,
        #[serde(default)]
        payment_terms_days: i64,
        #[serde(default)]
        currency_code: Option<String>,
        #[serde(default)]
        credit_limit_minor: i64,
        #[serde(default)]
        lead_time_days: i64,
        #[serde(default)]
        notes: Option<String>,
    },
    ListSupplierProducts {
        #[serde(default)]
        supplier_id: Option<String>,
        #[serde(default)]
        search: Option<String>,
    },
    CreateSupplierProduct {
        supplier_id: String,
        product_id: String,
        #[serde(default)]
        supplier_sku: Option<String>,
        moq_scaled: i64,
        #[serde(default)]
        lead_time_days: i64,
        currency_code: String,
        #[serde(default)]
        is_preferred: bool,
        #[serde(default)]
        notes: Option<String>,
    },
    UpdateSupplierProduct {
        mapping_id: String,
        supplier_id: String,
        product_id: String,
        #[serde(default)]
        supplier_sku: Option<String>,
        moq_scaled: i64,
        #[serde(default)]
        lead_time_days: i64,
        currency_code: String,
        #[serde(default)]
        is_preferred: bool,
        #[serde(default)]
        notes: Option<String>,
    },
    DeleteSupplierProduct {
        mapping_id: String,
    },
    GetSalesAnalyticsSummary {
        today_start_ms: i64,
        today_end_ms: i64,
    },
    ListSalesInvoicePayments {
        invoice_id: String,
    },
    GetSalesOrderDetail {
        so_id: String,
    },
    GetSalesInvoiceDocument {
        invoice_id: String,
    },
    GetPurchaseOrderDocument {
        po_id: String,
    },
    GetEnterpriseSalesInsights {
        from_ms: i64,
        to_ms: i64,
    },
    GetSalesByProductReport {
        from_ms: i64,
        to_ms: i64,
    },
    GetSalesByCustomerReport {
        from_ms: i64,
        to_ms: i64,
    },
    CreateSalesReturn {
        product_id: String,
        quantity_scaled: i64,
        refund_minor: i64,
        refund_method: String,
        restock: bool,
        reason: String,
        #[serde(default)]
        fulfilment_id: Option<String>,
        #[serde(default)]
        idempotency_key: Option<String>,
    },
    CreateBackup {
        dest_path: String,
    },
    VerifyBackup {
        path: String,
    },
    GetReportsSummary,
}

fn default_customer_type() -> String {
    "INDIVIDUAL".to_owned()
}

fn default_inv_status() -> String {
    "all".to_owned()
}

fn default_status() -> String {
    "active".to_owned()
}
fn default_sort_by() -> String {
    "name".to_owned()
}
fn default_sort_dir() -> String {
    "asc".to_owned()
}
fn default_page() -> u32 {
    1
}
fn default_page_size() -> u32 {
    25
}

#[derive(Serialize)]
struct BusinessDto {
    id: String,
    name: String,
    currency_code: String,
}

#[derive(Serialize)]
struct UnitDto {
    id: String,
    code: String,
    name: String,
    allow_fractional: bool,
}

#[derive(Serialize)]
struct CategoryDto {
    id: String,
    parent_id: Option<String>,
    name: String,
    is_active: bool,
    version: i64,
    deleted_at: Option<i64>,
}

#[derive(Serialize)]
struct BrandDto {
    id: String,
    name: String,
    is_active: bool,
    version: i64,
    deleted_at: Option<i64>,
}

#[derive(Serialize)]
struct ProductDto {
    id: String,
    category_id: Option<String>,
    category_name: Option<String>,
    brand_id: Option<String>,
    brand_name: Option<String>,
    unit_id: String,
    unit_code: String,
    sku: String,
    barcode: Option<String>,
    name: String,
    description: Option<String>,
    image_ref: Option<String>,
    currency_code: String,
    cost_price_minor: i64,
    sale_price_minor: i64,
    tax_rate_bps: i64,
    reorder_level_scaled: i64,
    is_active: bool,
    version: i64,
    created_at: i64,
    updated_at: i64,
    deleted_at: Option<i64>,
}

#[derive(Serialize)]
struct ProductPageDto {
    items: Vec<ProductDto>,
    total_count: i64,
    page: u32,
    page_size: u32,
}

impl From<&BusinessContext> for BusinessDto {
    fn from(b: &BusinessContext) -> Self {
        Self {
            id: b.id.to_string(),
            name: b.name.clone(),
            currency_code: b.currency_code.clone(),
        }
    }
}

impl From<UnitRecord> for UnitDto {
    fn from(u: UnitRecord) -> Self {
        Self {
            id: u.id.to_string(),
            code: u.code,
            name: u.name,
            allow_fractional: u.allow_fractional,
        }
    }
}

impl From<CategoryRecord> for CategoryDto {
    fn from(c: CategoryRecord) -> Self {
        Self {
            id: c.id.to_string(),
            parent_id: c.parent_id.map(|p| p.to_string()),
            name: c.name,
            is_active: c.is_active,
            version: c.version,
            deleted_at: c.deleted_at,
        }
    }
}

impl From<BrandRecord> for BrandDto {
    fn from(b: BrandRecord) -> Self {
        Self {
            id: b.id.to_string(),
            name: b.name,
            is_active: b.is_active,
            version: b.version,
            deleted_at: b.deleted_at,
        }
    }
}

impl From<ProductRecord> for ProductDto {
    fn from(p: ProductRecord) -> Self {
        Self {
            id: p.id.to_string(),
            category_id: p.category_id.map(|c| c.to_string()),
            category_name: p.category_name,
            brand_id: p.brand_id.map(|b| b.to_string()),
            brand_name: p.brand_name,
            unit_id: p.unit_id.to_string(),
            unit_code: p.unit_code,
            sku: p.sku,
            barcode: p.barcode,
            name: p.name,
            description: p.description,
            image_ref: p.image_ref,
            currency_code: p.currency_code,
            cost_price_minor: p.cost_price_minor,
            sale_price_minor: p.sale_price_minor,
            tax_rate_bps: p.tax_rate_bps,
            reorder_level_scaled: p.reorder_level_scaled,
            is_active: p.is_active,
            version: p.version,
            created_at: p.created_at,
            updated_at: p.updated_at,
            deleted_at: p.deleted_at,
        }
    }
}

impl From<ProductPage> for ProductPageDto {
    fn from(p: ProductPage) -> Self {
        Self {
            items: p.items.into_iter().map(ProductDto::from).collect(),
            total_count: p.total_count,
            page: p.page,
            page_size: p.page_size,
        }
    }
}

#[derive(Serialize)]
struct InventoryOverviewDto {
    total_active_products: i64,
    in_stock_products: i64,
    low_stock_products: i64,
    out_of_stock_products: i64,
    total_movements: i64,
    total_stock_quantity_scaled: i64,
    estimated_cost_value_minor: i64,
    warehouse_count: i64,
    pending_verifications: i64,
}

impl From<InventoryOverview> for InventoryOverviewDto {
    fn from(o: InventoryOverview) -> Self {
        Self {
            total_active_products: o.total_active_products,
            in_stock_products: o.in_stock_products,
            low_stock_products: o.low_stock_products,
            out_of_stock_products: o.out_of_stock_products,
            total_movements: o.total_movements,
            total_stock_quantity_scaled: o.total_stock_quantity_scaled,
            estimated_cost_value_minor: o.estimated_cost_value_minor,
            warehouse_count: o.warehouse_count,
            pending_verifications: o.pending_verifications,
        }
    }
}

#[derive(Serialize)]
struct InventoryItemDto {
    product_id: String,
    name: String,
    sku: String,
    barcode: Option<String>,
    category_name: Option<String>,
    unit_code: String,
    on_hand_scaled: i64,
    reorder_level_scaled: i64,
    stock_status: String,
    last_movement_at: Option<i64>,
}

impl From<InventoryItemRecord> for InventoryItemDto {
    fn from(r: InventoryItemRecord) -> Self {
        Self {
            product_id: r.product_id.to_string(),
            name: r.name,
            sku: r.sku,
            barcode: r.barcode,
            category_name: r.category_name,
            unit_code: r.unit_code,
            on_hand_scaled: r.on_hand_scaled,
            reorder_level_scaled: r.reorder_level_scaled,
            stock_status: r.stock_status,
            last_movement_at: r.last_movement_at,
        }
    }
}

#[derive(Serialize)]
struct InventoryPageDto {
    items: Vec<InventoryItemDto>,
    total_count: i64,
    page: u32,
    page_size: u32,
}

impl From<InventoryPage> for InventoryPageDto {
    fn from(p: InventoryPage) -> Self {
        Self {
            items: p.items.into_iter().map(InventoryItemDto::from).collect(),
            total_count: p.total_count,
            page: p.page,
            page_size: p.page_size,
        }
    }
}

#[derive(Serialize)]
struct StockMovementDto {
    id: String,
    product_id: String,
    product_name: String,
    sku: String,
    unit_code: String,
    movement_type: String,
    quantity_delta_scaled: i64,
    previous_quantity_scaled: Option<i64>,
    resulting_quantity_scaled: Option<i64>,
    source_document_type: String,
    reason: Option<String>,
    created_at: i64,
    was_idempotent_replay: bool,
}

impl From<StockMovementView> for StockMovementDto {
    fn from(m: StockMovementView) -> Self {
        Self {
            id: m.id.to_string(),
            product_id: m.product_id.to_string(),
            product_name: m.product_name,
            sku: m.sku,
            unit_code: m.unit_code,
            movement_type: m.movement_type,
            quantity_delta_scaled: m.quantity_delta_scaled,
            previous_quantity_scaled: m.previous_quantity_scaled,
            resulting_quantity_scaled: m.resulting_quantity_scaled,
            source_document_type: m.source_document_type,
            reason: m.reason,
            created_at: m.created_at,
            was_idempotent_replay: m.was_idempotent_replay,
        }
    }
}

#[derive(Serialize)]
struct MovementPageDto {
    items: Vec<StockMovementDto>,
    total_count: i64,
    page: u32,
    page_size: u32,
}

impl From<MovementPage> for MovementPageDto {
    fn from(p: MovementPage) -> Self {
        Self {
            items: p.items.into_iter().map(StockMovementDto::from).collect(),
            total_count: p.total_count,
            page: p.page,
            page_size: p.page_size,
        }
    }
}

#[derive(Serialize)]
struct ProductStockDetailDto {
    item: InventoryItemDto,
    recent_movements: Vec<StockMovementDto>,
}

impl From<ProductStockDetail> for ProductStockDetailDto {
    fn from(d: ProductStockDetail) -> Self {
        Self {
            item: InventoryItemDto::from(d.item),
            recent_movements: d
                .recent_movements
                .into_iter()
                .map(StockMovementDto::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct ReconciliationDiscrepancyDto {
    product_id: String,
    sku: String,
    name: String,
    stored_balance_scaled: i64,
    ledger_balance_scaled: i64,
    difference_scaled: i64,
}

impl From<ReconciliationDiscrepancy> for ReconciliationDiscrepancyDto {
    fn from(d: ReconciliationDiscrepancy) -> Self {
        Self {
            product_id: d.product_id.to_string(),
            sku: d.sku,
            name: d.name,
            stored_balance_scaled: d.stored_balance_scaled,
            ledger_balance_scaled: d.ledger_balance_scaled,
            difference_scaled: d.difference_scaled,
        }
    }
}

#[derive(Serialize)]
struct ReconciliationReportDto {
    products_checked: i64,
    discrepancies: Vec<ReconciliationDiscrepancyDto>,
}

impl From<ReconciliationReport> for ReconciliationReportDto {
    fn from(r: ReconciliationReport) -> Self {
        Self {
            products_checked: r.products_checked,
            discrepancies: r
                .discrepancies
                .into_iter()
                .map(ReconciliationDiscrepancyDto::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct SupplierProfileDto {
    id: String,
    supplier_code: Option<String>,
    name: String,
    legal_name: Option<String>,
    contact_name: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    website: Option<String>,
    tax_identifier: Option<String>,
    address: Option<String>,
    billing_address: Option<String>,
    shipping_address: Option<String>,
    city: Option<String>,
    state: Option<String>,
    country: Option<String>,
    postal_code: Option<String>,
    payment_terms_days: i64,
    currency_code: Option<String>,
    credit_limit_minor: i64,
    lead_time_days: i64,
    notes: Option<String>,
    is_active: bool,
    outstanding_minor: i64,
}

fn supplier_profile_dto(p: axion_storage::SupplierProfile) -> SupplierProfileDto {
    SupplierProfileDto {
        id: p.id.to_string(),
        supplier_code: p.supplier_code,
        name: p.name,
        legal_name: p.legal_name,
        contact_name: p.contact_name,
        phone: p.phone,
        email: p.email,
        website: p.website,
        tax_identifier: p.tax_identifier,
        address: p.address,
        billing_address: p.billing_address,
        shipping_address: p.shipping_address,
        city: p.city,
        state: p.state,
        country: p.country,
        postal_code: p.postal_code,
        payment_terms_days: p.payment_terms_days,
        currency_code: p.currency_code,
        credit_limit_minor: p.credit_limit_minor,
        lead_time_days: p.lead_time_days,
        notes: p.notes,
        is_active: p.is_active,
        outstanding_minor: p.outstanding_minor,
    }
}

#[derive(Serialize)]
struct SupplierProductDto {
    id: String,
    supplier_id: String,
    supplier_name: String,
    product_id: String,
    sku: String,
    product_name: String,
    supplier_sku: Option<String>,
    moq_scaled: i64,
    lead_time_days: i64,
    last_price_minor: i64,
    currency_code: String,
    is_preferred: bool,
    notes: Option<String>,
    updated_at_ms: i64,
}

fn supplier_product_dto(r: axion_storage::SupplierProductRecord) -> SupplierProductDto {
    SupplierProductDto {
        id: r.id.to_string(),
        supplier_id: r.supplier_id.to_string(),
        supplier_name: r.supplier_name,
        product_id: r.product_id.to_string(),
        sku: r.sku,
        product_name: r.product_name,
        supplier_sku: r.supplier_sku,
        moq_scaled: r.moq_scaled,
        lead_time_days: r.lead_time_days,
        last_price_minor: r.last_price_minor,
        currency_code: r.currency_code,
        is_preferred: r.is_preferred,
        notes: r.notes,
        updated_at_ms: r.updated_at_ms,
    }
}

#[derive(Serialize)]
struct SupplierDto {
    id: String,
    supplier_code: Option<String>,
    name: String,
    contact_name: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    is_active: bool,
    outstanding_minor: i64,
}

impl From<SupplierRecord> for SupplierDto {
    fn from(s: SupplierRecord) -> Self {
        Self {
            id: s.id.to_string(),
            supplier_code: s.supplier_code,
            name: s.name,
            contact_name: s.contact_name,
            phone: s.phone,
            email: s.email,
            is_active: s.is_active,
            outstanding_minor: s.outstanding_minor,
        }
    }
}

#[derive(Serialize)]
struct CustomerDto {
    id: String,
    customer_code: Option<String>,
    customer_type: String,
    name: String,
    phone: Option<String>,
    email: Option<String>,
    credit_limit_minor: i64,
    is_active: bool,
    outstanding_minor: i64,
}

impl From<CustomerRecord> for CustomerDto {
    fn from(c: CustomerRecord) -> Self {
        Self {
            id: c.id.to_string(),
            customer_code: c.customer_code,
            customer_type: c.customer_type,
            name: c.name,
            phone: c.phone,
            email: c.email,
            credit_limit_minor: c.credit_limit_minor,
            is_active: c.is_active,
            outstanding_minor: c.outstanding_minor,
        }
    }
}

#[derive(Serialize)]
struct PurchaseOrderDto {
    id: String,
    doc_number: String,
    supplier_name: String,
    status: String,
    currency_code: String,
    total_minor: i64,
    created_at: i64,
}

impl From<PurchaseOrderSummary> for PurchaseOrderDto {
    fn from(p: PurchaseOrderSummary) -> Self {
        Self {
            id: p.id.to_string(),
            doc_number: p.doc_number,
            supplier_name: p.supplier_name,
            status: p.status,
            currency_code: p.currency_code,
            total_minor: p.total_minor,
            created_at: p.created_at,
        }
    }
}

#[derive(Serialize)]
struct SalesOrderDto {
    id: String,
    doc_number: String,
    customer_name: Option<String>,
    status: String,
    currency_code: String,
    total_minor: i64,
    created_at: i64,
}

impl From<SalesOrderSummary> for SalesOrderDto {
    fn from(s: SalesOrderSummary) -> Self {
        Self {
            id: s.id.to_string(),
            doc_number: s.doc_number,
            customer_name: s.customer_name,
            status: s.status,
            currency_code: s.currency_code,
            total_minor: s.total_minor,
            created_at: s.created_at,
        }
    }
}

#[derive(Serialize)]
struct PoItemDto {
    id: String,
    product_id: String,
    product_name: String,
    sku: String,
    ordered_scaled: i64,
    received_scaled: i64,
    unit_cost_minor: i64,
}

impl From<PoItemSummary> for PoItemDto {
    fn from(i: PoItemSummary) -> Self {
        Self {
            id: i.id.to_string(),
            product_id: i.product_id.to_string(),
            product_name: i.product_name,
            sku: i.sku,
            ordered_scaled: i.ordered_scaled,
            received_scaled: i.received_scaled,
            unit_cost_minor: i.unit_cost_minor,
        }
    }
}

#[derive(Serialize)]
struct SoItemDto {
    id: String,
    product_id: String,
    product_name: String,
    sku: String,
    ordered_scaled: i64,
    fulfilled_scaled: i64,
    unit_price_minor: i64,
}

impl From<SoItemSummary> for SoItemDto {
    fn from(i: SoItemSummary) -> Self {
        Self {
            id: i.id.to_string(),
            product_id: i.product_id.to_string(),
            product_name: i.product_name,
            sku: i.sku,
            ordered_scaled: i.ordered_scaled,
            fulfilled_scaled: i.fulfilled_scaled,
            unit_price_minor: i.unit_price_minor,
        }
    }
}

#[derive(Serialize)]
struct CreatedDocDto {
    id: String,
    doc_number: String,
    total_minor: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_post_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_journal_doc_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_error: Option<String>,
}

#[derive(Serialize)]
struct SalesPaymentResultDto {
    invoice_status: String,
    payment_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_post_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_journal_doc_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_error: Option<String>,
}

#[derive(Serialize)]
struct SalesInvoiceDto {
    id: String,
    doc_number: String,
    customer_name: Option<String>,
    status: String,
    currency_code: String,
    total_minor: i64,
    paid_minor: i64,
    created_at: i64,
    so_id: Option<String>,
}

impl From<SalesInvoiceSummary> for SalesInvoiceDto {
    fn from(i: SalesInvoiceSummary) -> Self {
        Self {
            id: i.id.to_string(),
            doc_number: i.doc_number,
            customer_name: i.customer_name,
            status: i.status,
            currency_code: i.currency_code,
            total_minor: i.total_minor,
            paid_minor: i.paid_minor,
            created_at: i.created_at,
            so_id: i.so_id.map(|id| id.to_string()),
        }
    }
}

#[derive(Serialize)]
struct RequisitionDto {
    id: String,
    doc_number: String,
    status: String,
    justification: Option<String>,
    created_at: i64,
}

impl From<RequisitionSummary> for RequisitionDto {
    fn from(r: RequisitionSummary) -> Self {
        Self {
            id: r.id.to_string(),
            doc_number: r.doc_number,
            status: r.status,
            justification: r.justification,
            created_at: r.created_at,
        }
    }
}

#[derive(Serialize)]
struct GrnItemDto {
    grn_id: String,
    grn_number: String,
    grn_item_id: String,
    product_id: String,
    product_name: String,
    accepted_scaled: i64,
    returned_scaled: i64,
    po_id: String,
}

impl From<GrnItemSummary> for GrnItemDto {
    fn from(g: GrnItemSummary) -> Self {
        Self {
            grn_id: g.grn_id.to_string(),
            grn_number: g.grn_number,
            grn_item_id: g.grn_item_id.to_string(),
            product_id: g.product_id.to_string(),
            product_name: g.product_name,
            accepted_scaled: g.accepted_scaled,
            returned_scaled: g.returned_scaled,
            po_id: g.po_id.to_string(),
        }
    }
}

#[derive(Serialize)]
struct PurchaseInvoiceDto {
    id: String,
    doc_number: String,
    supplier_invoice_no: String,
    supplier_name: String,
    status: String,
    match_status: String,
    currency_code: String,
    total_minor: i64,
    paid_minor: i64,
    po_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_post_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_journal_doc_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_error: Option<String>,
}

impl From<PurchaseInvoiceSummary> for PurchaseInvoiceDto {
    fn from(p: PurchaseInvoiceSummary) -> Self {
        Self {
            id: p.id.to_string(),
            doc_number: p.doc_number,
            supplier_invoice_no: p.supplier_invoice_no,
            supplier_name: p.supplier_name,
            status: p.status,
            match_status: p.match_status,
            currency_code: p.currency_code,
            total_minor: p.total_minor,
            paid_minor: p.paid_minor,
            po_id: p.po_id.map(|id| id.to_string()),
            gl_post_status: None,
            gl_journal_doc_number: None,
            gl_error: None,
        }
    }
}

#[derive(Serialize)]
struct ReturnGlResultDto {
    doc_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    return_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_post_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_journal_doc_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_error: Option<String>,
}

#[derive(Deserialize)]
struct ReturnLineReq {
    product_id: String,
    quantity_scaled: i64,
    refund_minor: i64,
    restock: bool,
}

#[derive(Serialize)]
struct SalesReturnDetailLineDto {
    product_id: String,
    sku: String,
    product_name: String,
    quantity_scaled: i64,
    refund_minor: i64,
    restocked: bool,
    fulfilment_doc_no: Option<String>,
    fifo_restored_scaled: i64,
}

#[derive(Serialize)]
struct SalesReturnDetailDto {
    id: String,
    doc_number: String,
    fulfilment_doc_no: Option<String>,
    customer_name: Option<String>,
    reason: Option<String>,
    currency_code: String,
    total_refund_minor: i64,
    refund_method: Option<String>,
    created_at: i64,
    lines: Vec<SalesReturnDetailLineDto>,
}

impl From<axion_storage::SalesReturnDetail> for SalesReturnDetailDto {
    fn from(d: axion_storage::SalesReturnDetail) -> Self {
        Self {
            id: d.id.to_string(),
            doc_number: d.doc_number,
            fulfilment_doc_no: d.fulfilment_doc_no,
            customer_name: d.customer_name,
            reason: d.reason,
            currency_code: d.currency_code,
            total_refund_minor: d.total_refund_minor,
            refund_method: d.refund_method,
            created_at: d.created_at,
            lines: d
                .lines
                .into_iter()
                .map(|l| SalesReturnDetailLineDto {
                    product_id: l.product_id.to_string(),
                    sku: l.sku,
                    product_name: l.product_name,
                    quantity_scaled: l.quantity_scaled,
                    refund_minor: l.refund_minor,
                    restocked: l.restocked,
                    fulfilment_doc_no: l.fulfilment_doc_no,
                    fifo_restored_scaled: l.fifo_restored_scaled,
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct ReturnableFulfilmentLineDto {
    fulfilment_id: String,
    fulfilment_doc_no: String,
    so_doc_no: String,
    so_id: String,
    customer_name: String,
    product_id: String,
    sku: String,
    product_name: String,
    fulfilled_at_ms: i64,
    fulfilled_scaled: i64,
    returned_scaled: i64,
    remaining_returnable_scaled: i64,
    has_fifo_trace: bool,
}

impl From<axion_storage::ReturnableFulfilmentLine> for ReturnableFulfilmentLineDto {
    fn from(r: axion_storage::ReturnableFulfilmentLine) -> Self {
        Self {
            fulfilment_id: r.fulfilment_id.to_string(),
            fulfilment_doc_no: r.fulfilment_doc_no,
            so_doc_no: r.so_doc_no,
            so_id: r.so_id.to_string(),
            customer_name: r.customer_name,
            product_id: r.product_id.to_string(),
            sku: r.sku,
            product_name: r.product_name,
            fulfilled_at_ms: r.fulfilled_at_ms,
            fulfilled_scaled: r.fulfilled_scaled,
            returned_scaled: r.returned_scaled,
            remaining_returnable_scaled: r.remaining_returnable_scaled,
            has_fifo_trace: r.has_fifo_trace,
        }
    }
}

#[derive(Serialize)]
struct SalesReturnDto {
    id: String,
    doc_number: String,
    product_name: String,
    quantity_scaled: i64,
    refund_minor: i64,
    restocked: bool,
    reason: Option<String>,
    created_at: i64,
    fulfilment_doc_no: Option<String>,
    customer_name: Option<String>,
}

impl From<SalesReturnSummary> for SalesReturnDto {
    fn from(r: SalesReturnSummary) -> Self {
        Self {
            id: r.id.to_string(),
            doc_number: r.doc_number,
            product_name: r.product_name,
            quantity_scaled: r.quantity_scaled,
            refund_minor: r.refund_minor,
            restocked: r.restocked,
            reason: r.reason,
            created_at: r.created_at,
            fulfilment_doc_no: r.fulfilment_doc_no,
            customer_name: r.customer_name,
        }
    }
}

fn ok_json<T: Serialize>(data: T) -> (i32, String) {
    let env = FfiEnvelope {
        ok: true,
        data: Some(data),
        error: None,
    };
    let json = serde_json::to_string(&env).unwrap_or_else(|_| {
        r#"{"ok":false,"error":{"code":"SERIALIZATION","message":"failed"}}"#.to_owned()
    });
    (STATUS_OK, json)
}

fn err_json(status: i32, code: &'static str, message: String) -> (i32, String) {
    let env: FfiEnvelope<()> = FfiEnvelope {
        ok: false,
        data: None,
        error: Some(FfiError { code, message }),
    };
    let json = serde_json::to_string(&env).unwrap_or_else(|_| {
        r#"{"ok":false,"error":{"code":"SERIALIZATION","message":"failed"}}"#.to_owned()
    });
    (status, json)
}

fn map_storage_err(err: StorageError) -> (i32, String) {
    let (code, message) = match &err {
        StorageError::Domain(axion_domain::DomainError::Validation { message, .. }) => {
            ("VALIDATION_ERROR", message.clone())
        }
        StorageError::Domain(_) => ("VALIDATION_ERROR", err.to_string()),
        StorageError::NotFound(_) => ("NOT_FOUND", err.to_string()),
        StorageError::Conflict(_) => ("CONFLICT", err.to_string()),
        StorageError::MigrationChecksumMismatch { .. } => ("MIGRATION_ERROR", err.to_string()),
        StorageError::BackupVerificationFailed(_) | StorageError::BackupAlreadyExists(_) => {
            ("BACKUP_ERROR", err.to_string())
        }
        StorageError::Sqlite(_) | StorageError::Io(_) => ("STORAGE_ERROR", err.to_string()),
    };
    err_json(STATUS_ERROR, code, message)
}

/// Resolves the sales payment ID written by `record_sales_invoice_payment` (preferring
/// `idempotency_key` for deterministic retry matching) and posts it to the GL when
/// `auto_post_gl` is enabled. Never fails or rolls back a successfully recorded payment.
fn auto_post_sales_payment(
    db: &mut Database,
    bid: EntityId,
    invoice_id: EntityId,
    idempotency_key: Option<&str>,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let pid = match find_sales_payment_id(db, bid, invoice_id, idempotency_key) {
        Ok(Some(id)) => id,
        Ok(None) => {
            return (
                None,
                Some("FAILED".to_string()),
                None,
                Some("Recorded sales payment could not be resolved for GL posting.".to_string()),
            );
        }
        Err(e) => {
            return (None, Some("FAILED".to_string()), None, Some(e.to_string()));
        }
    };
    let pid_str = pid.to_string();
    let (status, je_no, err) = match get_auto_post_gl(db, bid) {
        Ok(true) => match post_sales_payment_to_gl(db, bid, pid) {
            Ok(je) => (Some("POSTED".to_string()), Some(je.doc_number), None),
            Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
        },
        Ok(false) => (Some("SKIPPED".to_string()), None, None),
        Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
    };
    (Some(pid_str), status, je_no, err)
}

/// Best-effort FIFO COGS GL posting immediately after sales fulfilment when `auto_post_gl` is enabled.
/// Zero-cost / no-FIFO-layer fulfilments return `SKIPPED` without failing the fulfilment.
fn auto_post_fulfilment_cogs(db: &mut Database, bid: EntityId, doc_no: &str) {
    if !matches!(get_auto_post_gl(db, bid), Ok(true)) {
        return;
    }
    if let Ok(Some(fid)) = find_fulfilment_id_by_doc_no(db, bid, doc_no) {
        let _ = post_cogs_for_fulfilment_to_gl(db, bid, fid);
    }
}

/// Best-effort Sales Return GL posting immediately after return creation when `auto_post_gl` is enabled.
fn auto_post_sales_return(
    db: &mut Database,
    bid: EntityId,
    doc_no: &str,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let rid = match find_sales_return_id_by_doc_no(db, bid, doc_no) {
        Ok(Some(id)) => id,
        Ok(None) => {
            return (
                None,
                Some("FAILED".to_string()),
                None,
                Some("Sales return record could not be resolved for GL posting.".to_string()),
            );
        }
        Err(e) => {
            return (None, Some("FAILED".to_string()), None, Some(e.to_string()));
        }
    };
    let rid_str = rid.to_string();
    let (status, je_no, err) = match get_auto_post_gl(db, bid) {
        Ok(true) => match post_sales_return_to_gl(db, bid, rid) {
            Ok(je) => (Some("POSTED".to_string()), Some(je.doc_number), None),
            Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
        },
        Ok(false) => (Some("SKIPPED".to_string()), None, None),
        Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
    };
    (Some(rid_str), status, je_no, err)
}

/// Best-effort Purchase Return GL posting immediately after return creation when `auto_post_gl` is enabled.
fn auto_post_purchase_return(
    db: &mut Database,
    bid: EntityId,
    doc_no: &str,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let rid = match find_purchase_return_id_by_doc_no(db, bid, doc_no) {
        Ok(Some(id)) => id,
        Ok(None) => {
            return (
                None,
                Some("FAILED".to_string()),
                None,
                Some("Purchase return record could not be resolved for GL posting.".to_string()),
            );
        }
        Err(e) => {
            return (None, Some("FAILED".to_string()), None, Some(e.to_string()));
        }
    };
    let rid_str = rid.to_string();
    let (status, je_no, err) = match get_auto_post_gl(db, bid) {
        Ok(true) => match post_purchase_return_to_gl(db, bid, rid) {
            Ok(je) => (Some("POSTED".to_string()), Some(je.doc_number), None),
            Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
        },
        Ok(false) => (Some("SKIPPED".to_string()), None, None),
        Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
    };
    (Some(rid_str), status, je_no, err)
}

fn parse_id(raw: &str, field: &str) -> Result<EntityId, (i32, String)> {
    EntityId::parse_str(raw).map_err(|_| {
        err_json(
            STATUS_BAD_REQUEST,
            "INVALID_ID",
            format!("Invalid {field} identifier."),
        )
    })
}

fn parse_opt_id(raw: Option<&str>, field: &str) -> Result<Option<EntityId>, (i32, String)> {
    match raw {
        Some(s) if !s.trim().is_empty() => Ok(Some(parse_id(s.trim(), field)?)),
        _ => Ok(None),
    }
}

fn dispatch_json(state: &mut EngineState, req_json: &str) -> (i32, String) {
    if let Some(result) =
        security::try_dispatch_security(&mut state.db, state.business.id, req_json)
    {
        return result;
    }
    if let Some(denied) =
        security::enforce_business_op_permission(&mut state.db, state.business.id, req_json)
    {
        return denied;
    }
    if let Some(result) = config::try_dispatch_config(&mut state.db, state.business.id, req_json) {
        return result;
    }
    if let Some(result) = dataprotection::try_dispatch_dataprotection(
        &mut state.db,
        state.business.id,
        &state.db_path,
        req_json,
    ) {
        return result;
    }
    if let Some(result) =
        operations::try_dispatch_operations(&mut state.db, state.business.id, req_json)
    {
        return result;
    }
    if let Some(result) =
        customer_crm::try_dispatch_customer_crm(&mut state.db, state.business.id, req_json)
    {
        return result;
    }
    if let Some(result) = supplier_payments::try_dispatch_supplier_payments(
        &mut state.db,
        state.business.id,
        req_json,
    ) {
        return result;
    }
    if let Some(result) = hsn_sac::try_dispatch_hsn_sac(&mut state.db, state.business.id, req_json)
    {
        return result;
    }
    if let Some(result) = accounting_integration::try_dispatch_accounting_integration(
        &mut state.db,
        state.business.id,
        req_json,
    ) {
        return result;
    }
    if let Some(result) = accounting::try_dispatch_accounting(
        &mut state.db,
        state.business.id,
        &state.business.currency_code,
        req_json,
    ) {
        return result;
    }
    let cmd: Command = match serde_json::from_str(req_json) {
        Ok(c) => c,
        Err(e) => {
            return err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid request JSON: {e}"),
            );
        }
    };
    let bid = state.business.id;

    match cmd {
        Command::GetBusinessContext => ok_json(BusinessDto::from(&state.business)),
        Command::ListUnits => match list_units(&state.db, bid) {
            Ok(v) => ok_json(v.into_iter().map(UnitDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        Command::CreateUnit {
            code,
            name,
            allow_fractional,
        } => match create_unit(&mut state.db, bid, &code, &name, allow_fractional) {
            Ok(u) => ok_json(UnitDto::from(u)),
            Err(e) => map_storage_err(e),
        },
        Command::ListCategories { include_archived } => {
            match list_categories(&state.db, bid, include_archived) {
                Ok(v) => ok_json(v.into_iter().map(CategoryDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateCategory { name, parent_id } => {
            let pid = match parse_opt_id(parent_id.as_deref(), "parent_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match create_category(&mut state.db, bid, &name, pid) {
                Ok(c) => ok_json(CategoryDto::from(c)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::UpdateCategory { id, name } => {
            let cid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match update_category(&mut state.db, bid, cid, &name) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ArchiveCategory { id } => {
            let cid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match archive_category(&mut state.db, bid, cid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RestoreCategory { id } => {
            let cid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match restore_category(&mut state.db, bid, cid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListBrands { include_archived } => {
            match list_brands(&state.db, bid, include_archived) {
                Ok(v) => ok_json(v.into_iter().map(BrandDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateBrand { name } => match create_brand(&mut state.db, bid, &name) {
            Ok(b) => ok_json(BrandDto::from(b)),
            Err(e) => map_storage_err(e),
        },
        Command::UpdateBrand { id, name } => {
            let brand_id = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match update_brand(&mut state.db, bid, brand_id, &name) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ArchiveBrand { id } => {
            let brand_id = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match archive_brand(&mut state.db, bid, brand_id) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListProducts {
            search,
            category_id,
            brand_id,
            status,
            sort_by,
            sort_dir,
            page,
            page_size,
        } => {
            let cid = match parse_opt_id(category_id.as_deref(), "category_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let brand = match parse_opt_id(brand_id.as_deref(), "brand_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let status_filter = match status.as_str() {
                "archived" => ProductStatusFilter::Archived,
                "all" => ProductStatusFilter::All,
                _ => ProductStatusFilter::Active,
            };
            let sort_field = match sort_by.as_str() {
                "sku" => ProductSortField::Sku,
                "sale_price" => ProductSortField::SalePrice,
                "updated_at" => ProductSortField::UpdatedAt,
                _ => ProductSortField::Name,
            };
            let direction = match sort_dir.as_str() {
                "desc" => SortDirection::Desc,
                _ => SortDirection::Asc,
            };
            let query = ProductQuery {
                business_id: bid,
                search: search.as_deref(),
                category_id: cid,
                brand_id: brand,
                status: status_filter,
                sort_by: sort_field,
                sort_dir: direction,
                page,
                page_size,
            };
            match list_products(&state.db, &query) {
                Ok(p) => ok_json(ProductPageDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetProduct { id } => {
            let pid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match get_product(&state.db, bid, pid) {
                Ok(Some(p)) => ok_json(ProductDto::from(p)),
                Ok(None) => err_json(STATUS_ERROR, "NOT_FOUND", "Product not found.".to_owned()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateProduct {
            category_id,
            brand_id,
            unit_id,
            sku,
            barcode,
            name,
            description,
            image_ref,
            currency_code,
            cost_price_minor,
            sale_price_minor,
            tax_rate_bps,
            reorder_level_scaled,
        } => {
            let cid = match parse_opt_id(category_id.as_deref(), "category_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let brand = match parse_opt_id(brand_id.as_deref(), "brand_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let uid = match parse_id(&unit_id, "unit_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = CreateProductInput {
                business_id: bid,
                category_id: cid,
                brand_id: brand,
                unit_id: uid,
                sku: &sku,
                barcode: barcode.as_deref(),
                name: &name,
                description: description.as_deref(),
                image_ref: image_ref.as_deref(),
                currency_code: &currency_code,
                cost_price_minor,
                sale_price_minor,
                tax_rate_bps,
                reorder_level_scaled,
            };
            match create_product(&mut state.db, &input) {
                Ok(p) => ok_json(ProductDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::UpdateProduct {
            id,
            category_id,
            brand_id,
            unit_id,
            sku,
            barcode,
            name,
            description,
            image_ref,
            currency_code,
            cost_price_minor,
            sale_price_minor,
            tax_rate_bps,
            reorder_level_scaled,
        } => {
            let pid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let cid = match parse_opt_id(category_id.as_deref(), "category_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let brand = match parse_opt_id(brand_id.as_deref(), "brand_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let uid = match parse_id(&unit_id, "unit_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = UpdateProductInput {
                business_id: bid,
                product_id: pid,
                category_id: cid,
                brand_id: brand,
                unit_id: uid,
                sku: &sku,
                barcode: barcode.as_deref(),
                name: &name,
                description: description.as_deref(),
                image_ref: image_ref.as_deref(),
                currency_code: &currency_code,
                cost_price_minor,
                sale_price_minor,
                tax_rate_bps,
                reorder_level_scaled,
            };
            match update_product(&mut state.db, &input) {
                Ok(p) => ok_json(ProductDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ArchiveProduct { id } => {
            let pid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match archive_product(&mut state.db, bid, pid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RestoreProduct { id } => {
            let pid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match restore_product(&mut state.db, bid, pid) {
                Ok(p) => ok_json(ProductDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::DeleteProduct { id } => {
            let pid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match delete_product(&mut state.db, bid, pid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetInventoryOverview => match get_inventory_overview(&state.db, bid) {
            Ok(o) => ok_json(InventoryOverviewDto::from(o)),
            Err(e) => map_storage_err(e),
        },
        Command::ListInventory {
            search,
            category_id,
            status,
            sort_by,
            sort_dir,
            page,
            page_size,
        } => {
            let cid = match parse_opt_id(category_id.as_deref(), "category_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let st = match status.as_str() {
                "in_stock" => StockStatusFilter::InStock,
                "low_stock" => StockStatusFilter::LowStock,
                "out_of_stock" => StockStatusFilter::OutOfStock,
                _ => StockStatusFilter::All,
            };
            let sf = match sort_by.as_str() {
                "sku" => InventorySortField::Sku,
                "on_hand" => InventorySortField::OnHand,
                "last_movement" => InventorySortField::LastMovement,
                _ => InventorySortField::Name,
            };
            let asc = sort_dir != "desc";
            let q = InventoryQuery {
                business_id: bid,
                search: search.as_deref(),
                category_id: cid,
                status: st,
                sort_by: sf,
                ascending: asc,
                page,
                page_size,
            };
            match list_inventory(&state.db, &q) {
                Ok(p) => ok_json(InventoryPageDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetProductStockDetail { product_id } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match get_product_stock_detail(&state.db, bid, pid) {
                Ok(Some(d)) => ok_json(ProductStockDetailDto::from(d)),
                Ok(None) => err_json(STATUS_ERROR, "NOT_FOUND", "Product not found.".to_owned()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordOpeningStock {
            product_id,
            quantity_scaled,
            reason,
            idempotency_key,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled,
                reason: reason.as_deref(),
                idempotency_key: idempotency_key.as_deref(),
            };
            match record_opening_stock(&mut state.db, &input) {
                Ok(m) => ok_json(StockMovementDto::from(m)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordStockIn {
            product_id,
            quantity_scaled,
            reason,
            idempotency_key,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled,
                reason: Some(&reason),
                idempotency_key: idempotency_key.as_deref(),
            };
            match record_stock_in(&mut state.db, &input) {
                Ok(m) => ok_json(StockMovementDto::from(m)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordStockOut {
            product_id,
            quantity_scaled,
            reason,
            idempotency_key,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled,
                reason: Some(&reason),
                idempotency_key: idempotency_key.as_deref(),
            };
            match record_stock_out(&mut state.db, &input) {
                Ok(m) => ok_json(StockMovementDto::from(m)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordStockAdjustment {
            product_id,
            quantity_scaled,
            reason,
            idempotency_key,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled,
                reason: Some(&reason),
                idempotency_key: idempotency_key.as_deref(),
            };
            match record_stock_adjustment(&mut state.db, &input) {
                Ok(m) => ok_json(StockMovementDto::from(m)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordDamagedGoods {
            product_id,
            quantity_scaled,
            reason,
            idempotency_key,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled,
                reason: Some(&reason),
                idempotency_key: idempotency_key.as_deref(),
            };
            match record_damaged_goods(&mut state.db, &input) {
                Ok(m) => ok_json(StockMovementDto::from(m)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordExpiredGoods {
            product_id,
            quantity_scaled,
            reason,
            idempotency_key,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = InventoryMovementInput {
                business_id: bid,
                product_id: pid,
                quantity_scaled,
                reason: Some(&reason),
                idempotency_key: idempotency_key.as_deref(),
            };
            match record_expired_goods(&mut state.db, &input) {
                Ok(m) => ok_json(StockMovementDto::from(m)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListStockMovements {
            product_id,
            movement_type,
            search,
            from_timestamp_ms,
            to_timestamp_ms,
            page,
            page_size,
        } => {
            let pid = match parse_opt_id(product_id.as_deref(), "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let q = MovementHistoryQuery {
                business_id: bid,
                product_id: pid,
                movement_type: movement_type.as_deref(),
                search: search.as_deref(),
                from_timestamp_ms,
                to_timestamp_ms,
                page,
                page_size,
            };
            match list_stock_movements(&state.db, &q) {
                Ok(p) => ok_json(MovementPageDto::from(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ReconcileInventory => match reconcile_inventory(&state.db, bid) {
            Ok(r) => ok_json(ReconciliationReportDto::from(r)),
            Err(e) => map_storage_err(e),
        },
        Command::ListSuppliers { search } => {
            match list_suppliers(&state.db, bid, search.as_deref()) {
                Ok(v) => ok_json(v.into_iter().map(SupplierDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateSupplier {
            supplier_code,
            name,
            contact_name,
            phone,
            email,
        } => match create_supplier(
            &mut state.db,
            bid,
            supplier_code.as_deref(),
            &name,
            contact_name.as_deref(),
            phone.as_deref(),
            email.as_deref(),
        ) {
            Ok(s) => ok_json(SupplierDto::from(s)),
            Err(e) => map_storage_err(e),
        },
        Command::ArchiveSupplier { id } => {
            let sid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match archive_supplier(&mut state.db, bid, sid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListCustomers { search } => {
            match list_customers(&state.db, bid, search.as_deref()) {
                Ok(v) => ok_json(v.into_iter().map(CustomerDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateCustomer {
            customer_code,
            customer_type,
            name,
            phone,
            email,
            credit_limit_minor,
        } => match create_customer(
            &mut state.db,
            bid,
            customer_code.as_deref(),
            &customer_type,
            &name,
            phone.as_deref(),
            email.as_deref(),
            credit_limit_minor,
        ) {
            Ok(c) => ok_json(CustomerDto::from(c)),
            Err(e) => map_storage_err(e),
        },
        Command::ListPurchaseOrders => match list_purchase_orders(&state.db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(PurchaseOrderDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        Command::CreatePurchaseOrder {
            supplier_id,
            currency_code,
            shipping_minor,
            notes,
            product_id,
            ordered_scaled,
            unit_cost_minor,
            discount_bps,
            tax_rate_bps,
        } => {
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let lines = [PoLineInput {
                product_id: pid,
                ordered_scaled,
                unit_cost_minor,
                discount_bps,
                tax_rate_bps,
            }];
            match create_purchase_order(
                &mut state.db,
                bid,
                sid,
                &currency_code,
                shipping_minor,
                notes.as_deref(),
                &lines,
            ) {
                Ok((id, doc_number, total_minor)) => ok_json(CreatedDocDto {
                    id: id.to_string(),
                    doc_number,
                    total_minor,
                    gl_post_status: None,
                    gl_journal_doc_number: None,
                    gl_error: None,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListPoItems { po_id } => {
            let id = match parse_id(&po_id, "po_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match list_po_items(&state.db, bid, id) {
                Ok(v) => ok_json(v.into_iter().map(PoItemDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ReceivePoGoods {
            po_id,
            po_item_id,
            product_id,
            accepted_scaled,
            rejected_scaled,
            unit_cost_minor,
            delivery_ref,
            idempotency_key,
        } => {
            let poid = match parse_id(&po_id, "po_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let itemid = match parse_id(&po_item_id, "po_item_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match receive_po_goods(
                &mut state.db,
                bid,
                poid,
                itemid,
                pid,
                accepted_scaled,
                rejected_scaled,
                unit_cost_minor,
                delivery_ref.as_deref(),
                idempotency_key.as_deref(),
            ) {
                Ok(doc_no) => ok_json(doc_no),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListSalesOrders => match list_sales_orders(&state.db, bid) {
            Ok(v) => ok_json(v.into_iter().map(SalesOrderDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        Command::CreateSalesOrder {
            customer_id,
            currency_code,
            shipping_minor,
            product_id,
            ordered_scaled,
            unit_price_minor,
            discount_bps,
            tax_rate_bps,
        } => {
            let cid = match parse_opt_id(customer_id.as_deref(), "customer_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let lines = [PoLineInput {
                product_id: pid,
                ordered_scaled,
                unit_cost_minor: unit_price_minor,
                discount_bps,
                tax_rate_bps,
            }];
            match create_sales_order(
                &mut state.db,
                bid,
                cid,
                &currency_code,
                shipping_minor,
                &lines,
            ) {
                Ok((id, doc_number, total_minor)) => ok_json(CreatedDocDto {
                    id: id.to_string(),
                    doc_number,
                    total_minor,
                    gl_post_status: None,
                    gl_journal_doc_number: None,
                    gl_error: None,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListSoItems { so_id } => {
            let id = match parse_id(&so_id, "so_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match list_so_items(&state.db, bid, id) {
                Ok(v) => ok_json(v.into_iter().map(SoItemDto::from).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::FulfilSalesOrderLine {
            so_id,
            so_item_id,
            product_id,
            quantity_scaled,
            idempotency_key,
        } => {
            let soid = match parse_id(&so_id, "so_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let itemid = match parse_id(&so_item_id, "so_item_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match fulfil_sales_order_line(
                &mut state.db,
                bid,
                soid,
                itemid,
                pid,
                quantity_scaled,
                idempotency_key.as_deref(),
            ) {
                Ok(doc_no) => {
                    auto_post_fulfilment_cogs(&mut state.db, bid, &doc_no);
                    ok_json(doc_no)
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListSalesInvoices => match list_sales_invoices(&state.db, bid) {
            Ok(v) => ok_json(v.into_iter().map(SalesInvoiceDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        Command::IssueSalesInvoice {
            customer_id,
            so_id,
            currency_code,
            total_minor,
            tax_minor,
        } => {
            let cid = match parse_opt_id(customer_id.as_deref(), "customer_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let soid = match parse_opt_id(so_id.as_deref(), "so_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match issue_sales_invoice(
                &mut state.db,
                bid,
                cid,
                soid,
                &currency_code,
                total_minor,
                tax_minor,
            ) {
                Ok((id, doc_number)) => {
                    let (gl_post_status, gl_journal_doc_number, gl_error) =
                        match get_auto_post_gl(&state.db, bid) {
                            Ok(true) => match post_sales_invoice_to_gl(&mut state.db, bid, id) {
                                Ok(je) => (Some("POSTED".to_string()), Some(je.doc_number), None),
                                Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
                            },
                            Ok(false) => (Some("SKIPPED".to_string()), None, None),
                            Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
                        };
                    ok_json(CreatedDocDto {
                        id: id.to_string(),
                        doc_number,
                        total_minor,
                        gl_post_status,
                        gl_journal_doc_number,
                        gl_error,
                    })
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordSalesInvoicePayment {
            invoice_id,
            method,
            currency_code,
            amount_minor,
            external_ref,
            idempotency_key,
        } => {
            let iid = match parse_id(&invoice_id, "invoice_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match record_sales_invoice_payment(
                &mut state.db,
                bid,
                iid,
                &method,
                &currency_code,
                amount_minor,
                external_ref.as_deref(),
                idempotency_key.as_deref(),
            ) {
                Ok(status) => {
                    let _ = auto_post_sales_payment(
                        &mut state.db,
                        bid,
                        iid,
                        idempotency_key.as_deref(),
                    );
                    ok_json(status)
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::RecordSalesInvoicePaymentWithGl {
            invoice_id,
            method,
            currency_code,
            amount_minor,
            external_ref,
            idempotency_key,
        } => {
            let iid = match parse_id(&invoice_id, "invoice_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match record_sales_invoice_payment(
                &mut state.db,
                bid,
                iid,
                &method,
                &currency_code,
                amount_minor,
                external_ref.as_deref(),
                idempotency_key.as_deref(),
            ) {
                Ok(invoice_status) => {
                    let (payment_id, gl_post_status, gl_journal_doc_number, gl_error) =
                        auto_post_sales_payment(
                            &mut state.db,
                            bid,
                            iid,
                            idempotency_key.as_deref(),
                        );
                    ok_json(SalesPaymentResultDto {
                        invoice_status,
                        payment_id,
                        gl_post_status,
                        gl_journal_doc_number,
                        gl_error,
                    })
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListRequisitions => match list_requisitions(&state.db, bid) {
            Ok(v) => ok_json(v.into_iter().map(RequisitionDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        Command::CreateRequisition {
            product_id,
            quantity_scaled,
            justification,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match create_requisition(
                &mut state.db,
                bid,
                pid,
                quantity_scaled,
                justification.as_deref(),
            ) {
                Ok(r) => ok_json(RequisitionDto::from(r)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::UpdateRequisitionStatus { id, status } => {
            let rid = match parse_id(&id, "id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match update_requisition_status(&mut state.db, bid, rid, &status) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListGrnItems => match list_grn_items(&state.db, bid) {
            Ok(v) => ok_json(v.into_iter().map(GrnItemDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        Command::CreatePurchaseReturn {
            grn_item_id,
            quantity_scaled,
            unit_cost_minor,
            reason,
            idempotency_key,
            original_invoice_id,
        } => {
            let gid = match parse_id(&grn_item_id, "grn_item_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let orig_inv = match parse_opt_id(original_invoice_id.as_deref(), "original_invoice_id")
            {
                Ok(v) => v,
                Err(e) => return e,
            };
            match create_purchase_return_with_invoice(
                &mut state.db,
                bid,
                gid,
                quantity_scaled,
                unit_cost_minor,
                &reason,
                idempotency_key.as_deref(),
                orig_inv,
            ) {
                Ok(doc_no) => {
                    let _ = auto_post_purchase_return(&mut state.db, bid, &doc_no);
                    ok_json(doc_no)
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreatePurchaseReturnWithGl {
            grn_item_id,
            quantity_scaled,
            unit_cost_minor,
            reason,
            idempotency_key,
            original_invoice_id,
        } => {
            let gid = match parse_id(&grn_item_id, "grn_item_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let orig_inv = match parse_opt_id(original_invoice_id.as_deref(), "original_invoice_id")
            {
                Ok(v) => v,
                Err(e) => return e,
            };
            match create_purchase_return_with_invoice(
                &mut state.db,
                bid,
                gid,
                quantity_scaled,
                unit_cost_minor,
                &reason,
                idempotency_key.as_deref(),
                orig_inv,
            ) {
                Ok(doc_no) => {
                    let (return_id, gl_post_status, gl_journal_doc_number, gl_error) =
                        auto_post_purchase_return(&mut state.db, bid, &doc_no);
                    ok_json(ReturnGlResultDto {
                        doc_number: doc_no,
                        return_id,
                        gl_post_status,
                        gl_journal_doc_number,
                        gl_error,
                    })
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListPurchaseInvoices => match list_purchase_invoices(&state.db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(PurchaseInvoiceDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        Command::CreatePurchaseInvoice {
            supplier_id,
            po_id,
            supplier_invoice_no,
            currency_code,
            total_minor,
            tax_minor,
        } => {
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let poid = match parse_opt_id(po_id.as_deref(), "po_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match create_purchase_invoice(
                &mut state.db,
                bid,
                sid,
                poid,
                &supplier_invoice_no,
                &currency_code,
                total_minor,
                tax_minor,
            ) {
                Ok(inv) => {
                    let inv_id = inv.id;
                    let mut dto = PurchaseInvoiceDto::from(inv);
                    let (status, je_no, err) = match get_auto_post_gl(&state.db, bid) {
                        Ok(true) => match post_purchase_invoice_to_gl(&mut state.db, bid, inv_id) {
                            Ok(je) => (Some("POSTED".to_string()), Some(je.doc_number), None),
                            Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
                        },
                        Ok(false) => (Some("SKIPPED".to_string()), None, None),
                        Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
                    };
                    dto.gl_post_status = status;
                    dto.gl_journal_doc_number = je_no;
                    dto.gl_error = err;
                    ok_json(dto)
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListReturnableFulfilments => match list_returnable_fulfilments(&state.db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(ReturnableFulfilmentLineDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        Command::CreateMultilineSalesReturn {
            fulfilment_id,
            lines,
            refund_method,
            reason,
            idempotency_key,
            original_invoice_id,
        } => {
            let fid = match parse_id(&fulfilment_id, "fulfilment_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let orig_inv = match parse_opt_id(original_invoice_id.as_deref(), "original_invoice_id")
            {
                Ok(v) => v,
                Err(e) => return e,
            };
            let mut parsed = Vec::with_capacity(lines.len());
            for l in lines {
                let pid = match parse_id(&l.product_id, "product_id") {
                    Ok(v) => v,
                    Err(e) => return e,
                };
                parsed.push(axion_storage::ReturnLineInput {
                    product_id: pid,
                    quantity_scaled: l.quantity_scaled,
                    refund_minor: l.refund_minor,
                    restock: l.restock,
                });
            }
            match create_multiline_sales_return_with_invoice(
                &mut state.db,
                bid,
                fid,
                &parsed,
                &refund_method,
                &reason,
                idempotency_key.as_deref(),
                orig_inv,
            ) {
                Ok(doc_no) => {
                    let _ = auto_post_sales_return(&mut state.db, bid, &doc_no);
                    ok_json(doc_no)
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateMultilineSalesReturnWithGl {
            fulfilment_id,
            lines,
            refund_method,
            reason,
            idempotency_key,
            original_invoice_id,
        } => {
            let fid = match parse_id(&fulfilment_id, "fulfilment_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let orig_inv = match parse_opt_id(original_invoice_id.as_deref(), "original_invoice_id")
            {
                Ok(v) => v,
                Err(e) => return e,
            };
            let mut parsed = Vec::with_capacity(lines.len());
            for l in lines {
                let pid = match parse_id(&l.product_id, "product_id") {
                    Ok(v) => v,
                    Err(e) => return e,
                };
                parsed.push(axion_storage::ReturnLineInput {
                    product_id: pid,
                    quantity_scaled: l.quantity_scaled,
                    refund_minor: l.refund_minor,
                    restock: l.restock,
                });
            }
            match create_multiline_sales_return_with_invoice(
                &mut state.db,
                bid,
                fid,
                &parsed,
                &refund_method,
                &reason,
                idempotency_key.as_deref(),
                orig_inv,
            ) {
                Ok(doc_no) => {
                    let (return_id, gl_post_status, gl_journal_doc_number, gl_error) =
                        auto_post_sales_return(&mut state.db, bid, &doc_no);
                    ok_json(ReturnGlResultDto {
                        doc_number: doc_no,
                        return_id,
                        gl_post_status,
                        gl_journal_doc_number,
                        gl_error,
                    })
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSalesReturnDetail { return_id } => {
            let rid = match parse_id(&return_id, "return_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match get_sales_return_detail(&state.db, bid, rid) {
                Ok(d) => ok_json(SalesReturnDetailDto::from(d)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::SetSupplierActive {
            supplier_id,
            is_active,
        } => {
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::set_supplier_active(&mut state.db, bid, sid, is_active) {
                Ok(()) => ok_json(is_active),
                Err(e) => map_storage_err(e),
            }
        }
        Command::TransitionPoStatus {
            po_id,
            target_status,
        } => {
            let pid = match parse_id(&po_id, "po_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::transition_purchase_order_status(
                &mut state.db,
                bid,
                pid,
                &target_status,
            ) {
                Ok(st) => ok_json(st),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSupplierDirectoryReport => {
            #[derive(Serialize)]
            struct Dto {
                supplier_code: String,
                name: String,
                contact_name: String,
                phone: String,
                email: String,
                is_active: bool,
                po_count: i64,
                total_po_minor: i64,
                outstanding_po_count: i64,
            }
            match axion_storage::get_supplier_directory_report(&state.db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            supplier_code: r.supplier_code,
                            name: r.name,
                            contact_name: r.contact_name,
                            phone: r.phone,
                            email: r.email,
                            is_active: r.is_active,
                            po_count: r.po_count,
                            total_po_minor: r.total_po_minor,
                            outstanding_po_count: r.outstanding_po_count,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetPurchaseOrderSummaryReport { outstanding_only } => {
            #[derive(Serialize)]
            struct Dto {
                doc_number: String,
                supplier_name: String,
                status: String,
                currency_code: String,
                ordered_scaled: i64,
                received_scaled: i64,
                outstanding_scaled: i64,
                total_minor: i64,
                created_at_ms: i64,
            }
            match axion_storage::get_purchase_order_summary_report(&state.db, bid, outstanding_only)
            {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            doc_number: r.doc_number,
                            supplier_name: r.supplier_name,
                            status: r.status,
                            currency_code: r.currency_code,
                            ordered_scaled: r.ordered_scaled,
                            received_scaled: r.received_scaled,
                            outstanding_scaled: r.outstanding_scaled,
                            total_minor: r.total_minor,
                            created_at_ms: r.created_at_ms,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetGoodsReceiptHistoryReport => {
            #[derive(Serialize)]
            struct Dto {
                grn_doc_no: String,
                po_doc_no: String,
                supplier_name: String,
                warehouse_code: String,
                sku: String,
                product_name: String,
                accepted_scaled: i64,
                rejected_scaled: i64,
                delivery_date_ms: i64,
            }
            match axion_storage::get_goods_receipt_history_report(&state.db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            grn_doc_no: r.grn_doc_no,
                            po_doc_no: r.po_doc_no,
                            supplier_name: r.supplier_name,
                            warehouse_code: r.warehouse_code,
                            sku: r.sku,
                            product_name: r.product_name,
                            accepted_scaled: r.accepted_scaled,
                            rejected_scaled: r.rejected_scaled,
                            delivery_date_ms: r.delivery_date_ms,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetPurchasePriceHistoryReport => {
            #[derive(Serialize)]
            struct Dto {
                received_at_ms: i64,
                grn_doc_no: String,
                supplier_name: String,
                sku: String,
                product_name: String,
                qty_received_scaled: i64,
                unit_cost_minor: i64,
                total_cost_minor: i64,
                currency_code: String,
            }
            match axion_storage::get_purchase_price_history_report(&state.db, bid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            received_at_ms: r.received_at_ms,
                            grn_doc_no: r.grn_doc_no,
                            supplier_name: r.supplier_name,
                            sku: r.sku,
                            product_name: r.product_name,
                            qty_received_scaled: r.qty_received_scaled,
                            unit_cost_minor: r.unit_cost_minor,
                            total_cost_minor: r.total_cost_minor,
                            currency_code: r.currency_code,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSupplierProfile { supplier_id } => {
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::get_supplier_profile(&state.db, bid, sid) {
                Ok(p) => ok_json(supplier_profile_dto(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateSupplierProfile {
            supplier_code,
            name,
            legal_name,
            contact_name,
            phone,
            email,
            website,
            tax_identifier,
            billing_address,
            shipping_address,
            city,
            state: st,
            country,
            postal_code,
            payment_terms_days,
            currency_code,
            credit_limit_minor,
            lead_time_days,
            notes,
        } => {
            let input = axion_storage::SupplierProfileInput {
                supplier_code,
                name,
                legal_name,
                contact_name,
                phone,
                email,
                website,
                tax_identifier,
                billing_address,
                shipping_address,
                city,
                state: st,
                country,
                postal_code,
                payment_terms_days,
                currency_code,
                credit_limit_minor,
                lead_time_days,
                notes,
            };
            match axion_storage::create_supplier_profile(&mut state.db, bid, &input) {
                Ok(p) => ok_json(supplier_profile_dto(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::UpdateSupplierProfile {
            supplier_id,
            supplier_code,
            name,
            legal_name,
            contact_name,
            phone,
            email,
            website,
            tax_identifier,
            billing_address,
            shipping_address,
            city,
            state: st,
            country,
            postal_code,
            payment_terms_days,
            currency_code,
            credit_limit_minor,
            lead_time_days,
            notes,
        } => {
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = axion_storage::SupplierProfileInput {
                supplier_code,
                name,
                legal_name,
                contact_name,
                phone,
                email,
                website,
                tax_identifier,
                billing_address,
                shipping_address,
                city,
                state: st,
                country,
                postal_code,
                payment_terms_days,
                currency_code,
                credit_limit_minor,
                lead_time_days,
                notes,
            };
            match axion_storage::update_supplier_profile(&mut state.db, bid, sid, &input) {
                Ok(p) => ok_json(supplier_profile_dto(p)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListSupplierProducts {
            supplier_id,
            search,
        } => {
            let sid = match supplier_id {
                Some(ref s) if !s.trim().is_empty() => match parse_id(s.trim(), "supplier_id") {
                    Ok(v) => Some(v),
                    Err(e) => return e,
                },
                _ => None,
            };
            match axion_storage::list_supplier_products(&state.db, bid, sid, search.as_deref()) {
                Ok(v) => ok_json(v.into_iter().map(supplier_product_dto).collect::<Vec<_>>()),
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateSupplierProduct {
            supplier_id,
            product_id,
            supplier_sku,
            moq_scaled,
            lead_time_days,
            currency_code,
            is_preferred,
            notes,
        } => {
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = axion_storage::SupplierProductInput {
                supplier_id: sid,
                product_id: pid,
                supplier_sku,
                moq_scaled,
                lead_time_days,
                currency_code,
                is_preferred,
                notes,
            };
            match axion_storage::create_supplier_product(&mut state.db, bid, &input) {
                Ok(r) => ok_json(supplier_product_dto(r)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::UpdateSupplierProduct {
            mapping_id,
            supplier_id,
            product_id,
            supplier_sku,
            moq_scaled,
            lead_time_days,
            currency_code,
            is_preferred,
            notes,
        } => {
            let mid = match parse_id(&mapping_id, "mapping_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let input = axion_storage::SupplierProductInput {
                supplier_id: sid,
                product_id: pid,
                supplier_sku,
                moq_scaled,
                lead_time_days,
                currency_code,
                is_preferred,
                notes,
            };
            match axion_storage::update_supplier_product(&mut state.db, bid, mid, &input) {
                Ok(r) => ok_json(supplier_product_dto(r)),
                Err(e) => map_storage_err(e),
            }
        }
        Command::DeleteSupplierProduct { mapping_id } => {
            let mid = match parse_id(&mapping_id, "mapping_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::delete_supplier_product(&mut state.db, bid, mid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSalesAnalyticsSummary {
            today_start_ms,
            today_end_ms,
        } => {
            #[derive(Serialize)]
            struct Dto {
                today_sales_minor: i64,
                today_invoice_count: i64,
                total_invoiced_minor: i64,
                total_collected_minor: i64,
                total_outstanding_minor: i64,
                unpaid_invoice_count: i64,
                partially_paid_invoice_count: i64,
                paid_invoice_count: i64,
                total_orders_count: i64,
                total_returns_count: i64,
                total_refunded_minor: i64,
            }
            match axion_storage::get_sales_analytics_summary(
                &state.db,
                bid,
                today_start_ms,
                today_end_ms,
            ) {
                Ok(s) => ok_json(Dto {
                    today_sales_minor: s.today_sales_minor,
                    today_invoice_count: s.today_invoice_count,
                    total_invoiced_minor: s.total_invoiced_minor,
                    total_collected_minor: s.total_collected_minor,
                    total_outstanding_minor: s.total_outstanding_minor,
                    unpaid_invoice_count: s.unpaid_invoice_count,
                    partially_paid_invoice_count: s.partially_paid_invoice_count,
                    paid_invoice_count: s.paid_invoice_count,
                    total_orders_count: s.total_orders_count,
                    total_returns_count: s.total_returns_count,
                    total_refunded_minor: s.total_refunded_minor,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListSalesInvoicePayments { invoice_id } => {
            #[derive(Serialize)]
            struct Dto {
                id: String,
                method: String,
                currency_code: String,
                amount_minor: i64,
                external_ref: Option<String>,
                created_at_ms: i64,
            }
            let iid = match parse_id(&invoice_id, "invoice_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::list_sales_invoice_payments(&state.db, bid, iid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|r| Dto {
                            id: r.id,
                            method: r.method,
                            currency_code: r.currency_code,
                            amount_minor: r.amount_minor,
                            external_ref: r.external_ref,
                            created_at_ms: r.created_at_ms,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSalesInvoiceDocument { invoice_id } => {
            #[derive(Serialize)]
            struct DocLineDto {
                product_name: String,
                sku: String,
                unit_code: String,
                quantity_scaled: i64,
                unit_price_minor: i64,
                discount_bps: i64,
                tax_rate_bps: i64,
                line_tax_minor: i64,
                line_total_minor: i64,
            }
            #[derive(Serialize)]
            struct InvDocDto {
                id: String,
                doc_number: String,
                status: String,
                currency_code: String,
                subtotal_minor: i64,
                discount_minor: i64,
                tax_minor: i64,
                shipping_minor: i64,
                total_minor: i64,
                paid_minor: i64,
                invoice_date_ms: i64,
                due_date_ms: Option<i64>,
                customer_name: Option<String>,
                customer_address: Option<String>,
                customer_phone: Option<String>,
                customer_email: Option<String>,
                customer_tax_id: Option<String>,
                notes: Option<String>,
                items: Vec<DocLineDto>,
            }
            let iid = match parse_id(&invoice_id, "invoice_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::get_sales_invoice_document(&state.db, bid, iid) {
                Ok(d) => ok_json(InvDocDto {
                    id: d.id,
                    doc_number: d.doc_number,
                    status: d.status,
                    currency_code: d.currency_code,
                    subtotal_minor: d.subtotal_minor,
                    discount_minor: d.discount_minor,
                    tax_minor: d.tax_minor,
                    shipping_minor: d.shipping_minor,
                    total_minor: d.total_minor,
                    paid_minor: d.paid_minor,
                    invoice_date_ms: d.invoice_date_ms,
                    due_date_ms: d.due_date_ms,
                    customer_name: d.customer_name,
                    customer_address: d.customer_address,
                    customer_phone: d.customer_phone,
                    customer_email: d.customer_email,
                    customer_tax_id: d.customer_tax_id,
                    notes: d.notes,
                    items: d
                        .items
                        .into_iter()
                        .map(|l| DocLineDto {
                            product_name: l.product_name,
                            sku: l.sku,
                            unit_code: l.unit_code,
                            quantity_scaled: l.quantity_scaled,
                            unit_price_minor: l.unit_price_minor,
                            discount_bps: l.discount_bps,
                            tax_rate_bps: l.tax_rate_bps,
                            line_tax_minor: l.line_tax_minor,
                            line_total_minor: l.line_total_minor,
                        })
                        .collect(),
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetPurchaseOrderDocument { po_id } => {
            #[derive(Serialize)]
            struct DocLineDto {
                product_name: String,
                sku: String,
                unit_code: String,
                quantity_scaled: i64,
                unit_price_minor: i64,
                discount_bps: i64,
                tax_rate_bps: i64,
                line_tax_minor: i64,
                line_total_minor: i64,
            }
            #[derive(Serialize)]
            struct PoDocDto {
                id: String,
                doc_number: String,
                status: String,
                currency_code: String,
                subtotal_minor: i64,
                discount_minor: i64,
                tax_minor: i64,
                shipping_minor: i64,
                total_minor: i64,
                order_date_ms: i64,
                expected_date_ms: Option<i64>,
                supplier_name: String,
                supplier_address: Option<String>,
                supplier_phone: Option<String>,
                supplier_email: Option<String>,
                supplier_tax_id: Option<String>,
                notes: Option<String>,
                items: Vec<DocLineDto>,
            }
            let pid = match parse_id(&po_id, "po_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::get_purchase_order_document(&state.db, bid, pid) {
                Ok(d) => ok_json(PoDocDto {
                    id: d.id,
                    doc_number: d.doc_number,
                    status: d.status,
                    currency_code: d.currency_code,
                    subtotal_minor: d.subtotal_minor,
                    discount_minor: d.discount_minor,
                    tax_minor: d.tax_minor,
                    shipping_minor: d.shipping_minor,
                    total_minor: d.total_minor,
                    order_date_ms: d.order_date_ms,
                    expected_date_ms: d.expected_date_ms,
                    supplier_name: d.supplier_name,
                    supplier_address: d.supplier_address,
                    supplier_phone: d.supplier_phone,
                    supplier_email: d.supplier_email,
                    supplier_tax_id: d.supplier_tax_id,
                    notes: d.notes,
                    items: d
                        .items
                        .into_iter()
                        .map(|l| DocLineDto {
                            product_name: l.product_name,
                            sku: l.sku,
                            unit_code: l.unit_code,
                            quantity_scaled: l.quantity_scaled,
                            unit_price_minor: l.unit_price_minor,
                            discount_bps: l.discount_bps,
                            tax_rate_bps: l.tax_rate_bps,
                            line_tax_minor: l.line_tax_minor,
                            line_total_minor: l.line_total_minor,
                        })
                        .collect(),
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetEnterpriseSalesInsights { from_ms, to_ms } => {
            #[derive(Serialize)]
            struct ProdRowDto {
                sku: String,
                product_name: String,
                qty_sold_scaled: i64,
                revenue_minor: i64,
                tax_minor: i64,
                invoice_count: i64,
            }
            #[derive(Serialize)]
            struct CustRowDto {
                customer_name: String,
                invoice_count: i64,
                total_invoiced_minor: i64,
                total_paid_minor: i64,
                outstanding_minor: i64,
            }
            #[derive(Serialize)]
            struct PmRowDto {
                method: String,
                payment_count: i64,
                total_minor: i64,
            }
            #[derive(Serialize)]
            struct InsightsDto {
                gross_sales_minor: i64,
                total_discount_minor: i64,
                total_tax_minor: i64,
                total_shipping_minor: i64,
                total_invoiced_minor: i64,
                total_refunded_minor: i64,
                net_sales_minor: i64,
                invoice_count: i64,
                average_order_value_minor: i64,
                top_products: Vec<ProdRowDto>,
                top_customers: Vec<CustRowDto>,
                payment_methods: Vec<PmRowDto>,
            }
            match axion_storage::get_enterprise_sales_insights(&state.db, bid, from_ms, to_ms) {
                Ok(d) => ok_json(InsightsDto {
                    gross_sales_minor: d.gross_sales_minor,
                    total_discount_minor: d.total_discount_minor,
                    total_tax_minor: d.total_tax_minor,
                    total_shipping_minor: d.total_shipping_minor,
                    total_invoiced_minor: d.total_invoiced_minor,
                    total_refunded_minor: d.total_refunded_minor,
                    net_sales_minor: d.net_sales_minor,
                    invoice_count: d.invoice_count,
                    average_order_value_minor: d.average_order_value_minor,
                    top_products: d
                        .top_products
                        .into_iter()
                        .map(|p| ProdRowDto {
                            sku: p.sku,
                            product_name: p.product_name,
                            qty_sold_scaled: p.qty_sold_scaled,
                            revenue_minor: p.revenue_minor,
                            tax_minor: p.tax_minor,
                            invoice_count: p.invoice_count,
                        })
                        .collect(),
                    top_customers: d
                        .top_customers
                        .into_iter()
                        .map(|c| CustRowDto {
                            customer_name: c.customer_name,
                            invoice_count: c.invoice_count,
                            total_invoiced_minor: c.total_invoiced_minor,
                            total_paid_minor: c.total_paid_minor,
                            outstanding_minor: c.outstanding_minor,
                        })
                        .collect(),
                    payment_methods: d
                        .payment_methods
                        .into_iter()
                        .map(|m| PmRowDto {
                            method: m.method,
                            payment_count: m.payment_count,
                            total_minor: m.total_minor,
                        })
                        .collect(),
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSalesByProductReport { from_ms, to_ms } => {
            #[derive(Serialize)]
            struct ProdRowDto {
                sku: String,
                product_name: String,
                qty_sold_scaled: i64,
                revenue_minor: i64,
                tax_minor: i64,
                invoice_count: i64,
            }
            match axion_storage::get_sales_by_product_report(&state.db, bid, from_ms, to_ms) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|p| ProdRowDto {
                            sku: p.sku,
                            product_name: p.product_name,
                            qty_sold_scaled: p.qty_sold_scaled,
                            revenue_minor: p.revenue_minor,
                            tax_minor: p.tax_minor,
                            invoice_count: p.invoice_count,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSalesByCustomerReport { from_ms, to_ms } => {
            #[derive(Serialize)]
            struct CustRowDto {
                customer_name: String,
                invoice_count: i64,
                total_invoiced_minor: i64,
                total_paid_minor: i64,
                outstanding_minor: i64,
            }
            match axion_storage::get_sales_by_customer_report(&state.db, bid, from_ms, to_ms) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(|c| CustRowDto {
                            customer_name: c.customer_name,
                            invoice_count: c.invoice_count,
                            total_invoiced_minor: c.total_invoiced_minor,
                            total_paid_minor: c.total_paid_minor,
                            outstanding_minor: c.outstanding_minor,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        Command::GetSalesOrderDetail { so_id } => {
            #[derive(Serialize)]
            struct LineDto {
                product_id: String,
                sku: String,
                product_name: String,
                ordered_scaled: i64,
                fulfilled_scaled: i64,
                unit_price_minor: i64,
                discount_bps: i64,
                tax_rate_bps: i64,
                line_tax_minor: i64,
                line_total_minor: i64,
            }
            #[derive(Serialize)]
            struct Dto {
                id: String,
                doc_number: String,
                customer_name: String,
                status: String,
                currency_code: String,
                subtotal_minor: i64,
                discount_minor: i64,
                tax_minor: i64,
                shipping_minor: i64,
                total_minor: i64,
                created_at_ms: i64,
                lines: Vec<LineDto>,
            }
            let sid = match parse_id(&so_id, "so_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            match axion_storage::get_sales_order_detail(&state.db, bid, sid) {
                Ok(d) => ok_json(Dto {
                    id: d.id,
                    doc_number: d.doc_number,
                    customer_name: d.customer_name,
                    status: d.status,
                    currency_code: d.currency_code,
                    subtotal_minor: d.subtotal_minor,
                    discount_minor: d.discount_minor,
                    tax_minor: d.tax_minor,
                    shipping_minor: d.shipping_minor,
                    total_minor: d.total_minor,
                    created_at_ms: d.created_at_ms,
                    lines: d
                        .lines
                        .into_iter()
                        .map(|l| LineDto {
                            product_id: l.product_id,
                            sku: l.sku,
                            product_name: l.product_name,
                            ordered_scaled: l.ordered_scaled,
                            fulfilled_scaled: l.fulfilled_scaled,
                            unit_price_minor: l.unit_price_minor,
                            discount_bps: l.discount_bps,
                            tax_rate_bps: l.tax_rate_bps,
                            line_tax_minor: l.line_tax_minor,
                            line_total_minor: l.line_total_minor,
                        })
                        .collect(),
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::ListSalesReturns => match list_sales_returns(&state.db, bid) {
            Ok(v) => ok_json(v.into_iter().map(SalesReturnDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        Command::CreateSalesReturn {
            product_id,
            quantity_scaled,
            refund_minor,
            refund_method,
            restock,
            reason,
            fulfilment_id,
            idempotency_key,
        } => {
            let pid = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let fid = match fulfilment_id {
                Some(ref s) if !s.trim().is_empty() => match parse_id(s.trim(), "fulfilment_id") {
                    Ok(v) => Some(v),
                    Err(e) => return e,
                },
                _ => None,
            };
            match create_sales_return_for_fulfilment(
                &mut state.db,
                bid,
                pid,
                quantity_scaled,
                refund_minor,
                &refund_method,
                restock,
                &reason,
                fid,
                idempotency_key.as_deref(),
            ) {
                Ok(doc_no) => {
                    auto_post_sales_return(&mut state.db, bid, &doc_no);
                    ok_json(doc_no)
                }
                Err(e) => map_storage_err(e),
            }
        }
        Command::CreateBackup { dest_path } => {
            match create_verified_backup(&state.db, &dest_path, true) {
                Ok(r) => ok_json(BackupReportDto {
                    path: r.path,
                    size_bytes: r.size_bytes,
                    sha256: r.sha256,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        Command::VerifyBackup { path } => match verify_backup_file(&path) {
            Ok(r) => ok_json(BackupReportDto {
                path: r.path,
                size_bytes: r.size_bytes,
                sha256: r.sha256,
            }),
            Err(e) => map_storage_err(e),
        },
        Command::GetReportsSummary => {
            let conn = state.db.connection();
            let bid_b = bid.as_bytes().as_slice();
            let total_so: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sales_orders WHERE business_id = ?1",
                    [bid_b],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let (invoiced, collected): (i64, i64) = conn
                .query_row(
                    "SELECT COALESCE(SUM(total_minor), 0), COALESCE(SUM(paid_minor), 0)
                     FROM sales_invoices WHERE business_id = ?1 AND status != 'CANCELLED'",
                    [bid_b],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or((0, 0));
            let (total_po, po_spend): (i64, i64) = conn
                .query_row(
                    "SELECT COUNT(*), COALESCE(SUM(total_minor), 0)
                     FROM purchase_orders WHERE business_id = ?1 AND status != 'CANCELLED'",
                    [bid_b],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or((0, 0));
            let (total_ret, refunded): (i64, i64) = conn
                .query_row(
                    "SELECT COUNT(*), COALESCE(SUM(total_return_minor), 0)
                     FROM returns WHERE business_id = ?1",
                    [bid_b],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or((0, 0));
            let ov = match get_inventory_overview(&state.db, bid) {
                Ok(o) => o,
                Err(e) => return map_storage_err(e),
            };
            ok_json(ReportsSummaryDto {
                total_sales_orders: total_so,
                total_invoiced_minor: invoiced,
                total_collected_minor: collected,
                total_due_minor: invoiced.saturating_sub(collected).max(0),
                total_purchase_orders: total_po,
                total_purchase_spend_minor: po_spend,
                total_returns_count: total_ret,
                total_refunded_minor: refunded,
                active_products: ov.total_active_products,
                low_stock_products: ov.low_stock_products,
                out_of_stock_products: ov.out_of_stock_products,
            })
        }
    }
}

#[derive(Serialize)]
struct BackupReportDto {
    path: String,
    size_bytes: u64,
    sha256: String,
}

#[derive(Serialize)]
struct ReportsSummaryDto {
    total_sales_orders: i64,
    total_invoiced_minor: i64,
    total_collected_minor: i64,
    total_due_minor: i64,
    total_purchase_orders: i64,
    total_purchase_spend_minor: i64,
    total_returns_count: i64,
    total_refunded_minor: i64,
    active_products: i64,
    low_stock_products: i64,
    out_of_stock_products: i64,
}

/// Returns the version of the `axion_core` C ABI contract.
///
/// Returns `0` only if an unexpected panic is caught at the FFI boundary.
///
/// # Safety
/// This symbol has no pointer arguments and performs no memory dereferences.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn axion_abi_version() -> u32 {
    catch_unwind(|| axion_domain::ABI_VERSION).unwrap_or(0)
}

/// Opens the local SQLite database, runs migrations, ensures a default business
/// and seeded units exist, and writes an opaque handle pointer into `out_handle`.
///
/// # Safety
/// - `db_path_ptr` must point to `db_path_len` readable UTF-8 bytes for the duration of the call.
/// - `out_handle` must be a valid, writable pointer to a `*mut AxionEngineHandle`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn axion_engine_open(
    db_path_ptr: *const u8,
    db_path_len: usize,
    out_handle: *mut *mut AxionEngineHandle,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if db_path_ptr.is_null() || out_handle.is_null() || db_path_len == 0 {
            return STATUS_INVALID_ARG;
        }
        // SAFETY: Caller guarantees pointer/length validity for this call.
        let bytes = unsafe { std::slice::from_raw_parts(db_path_ptr, db_path_len) };
        let Ok(path_str) = std::str::from_utf8(bytes) else {
            return STATUS_INVALID_ARG;
        };

        let mut db = match Database::open(path_str, DatabaseConfig::default()) {
            Ok(d) => d,
            Err(_) => return STATUS_ERROR,
        };
        if run_migrations(&mut db).is_err() {
            return STATUS_ERROR;
        }
        let business = match ensure_default_business(&mut db, "AXION Store", "USD", "UTC") {
            Ok(b) => b,
            Err(_) => return STATUS_ERROR,
        };
        let _ = axion_storage::ensure_default_international_config(&mut db, business.id);
        let _ = axion_storage::seed_default_accounts(&mut db, business.id, &business.currency_code);
        let _ = axion_storage::seed_default_security(&mut db, business.id);
        let _ = axion_storage::ensure_default_warehouse(&mut db, business.id);

        let handle = Box::new(AxionEngineHandle {
            state: Mutex::new(EngineState {
                db,
                business,
                db_path: std::path::PathBuf::from(path_str),
            }),
        });
        // SAFETY: Caller guarantees `out_handle` is non-null and writable.
        unsafe { *out_handle = Box::into_raw(handle) };
        STATUS_OK
    }))
    .unwrap_or(STATUS_PANIC)
}

/// Closes and frees an engine handle created by `axion_engine_open`.
///
/// # Safety
/// `handle` must be null or a pointer previously returned by `axion_engine_open`
/// that has not already been closed.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn axion_engine_close(handle: *mut AxionEngineHandle) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !handle.is_null() {
            // SAFETY: Ownership transfers back to Box and is dropped once.
            let _ = unsafe { Box::from_raw(handle) };
        }
    }));
}

/// Executes a UTF-8 JSON command against `handle` and returns a Rust-allocated
/// UTF-8 JSON response buffer that must be released via `axion_buffer_free`.
///
/// # Safety
/// - `handle` must be a valid live handle from `axion_engine_open`.
/// - `req_ptr` must point to `req_len` readable bytes.
/// - `out_ptr` and `out_len` must be valid writable pointers.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn axion_execute_json(
    handle: *mut AxionEngineHandle,
    req_ptr: *const u8,
    req_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() || req_ptr.is_null() || out_ptr.is_null() || out_len.is_null() {
            return STATUS_INVALID_ARG;
        }
        // SAFETY: Validated non-null pointers from caller contract.
        let req_bytes = unsafe { std::slice::from_raw_parts(req_ptr, req_len) };
        let (status, resp_json) = match std::str::from_utf8(req_bytes) {
            Ok(req_str) => {
                // SAFETY: Handle is live and synchronized via internal Mutex.
                let engine = unsafe { &*handle };
                match engine.state.lock() {
                    Ok(mut guard) => dispatch_json(&mut guard, req_str),
                    Err(_) => err_json(
                        STATUS_ERROR,
                        "LOCK_POISONED",
                        "Internal engine state lock poisoned.".to_owned(),
                    ),
                }
            }
            Err(_) => err_json(
                STATUS_INVALID_ARG,
                "INVALID_UTF8",
                "Request payload must be valid UTF-8.".to_owned(),
            ),
        };

        let mut buf = resp_json.into_bytes().into_boxed_slice();
        let len = buf.len();
        let ptr = buf.as_mut_ptr();
        std::mem::forget(buf);
        // SAFETY: Valid writable out pointers.
        unsafe {
            *out_ptr = ptr;
            *out_len = len;
        }
        status
    }))
    .unwrap_or(STATUS_PANIC)
}

/// Frees a UTF-8 buffer previously allocated by `axion_execute_json`.
///
/// # Safety
/// `(ptr, len)` must originate from `axion_execute_json` and be freed exactly once.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn axion_buffer_free(ptr: *mut u8, len: usize) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !ptr.is_null() && len > 0 {
            // SAFETY: Reconstructs the exact boxed slice leaked in `axion_execute_json`.
            let slice_ptr = std::ptr::slice_from_raw_parts_mut(ptr, len);
            let _ = unsafe { Box::from_raw(slice_ptr) };
        }
    }));
}

#[cfg(test)]
#[allow(unsafe_code, clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn exported_abi_version_matches_domain() {
        assert_eq!(axion_abi_version(), axion_domain::ABI_VERSION);
    }

    #[test]
    fn ffi_lifecycle_and_product_crud_round_trip() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("ffi_test.db");
        let path_bytes = db_path.to_str().unwrap().as_bytes();

        let mut handle: *mut AxionEngineHandle = std::ptr::null_mut();
        // SAFETY: Test passes valid stack pointers and slices.
        let rc = unsafe { axion_engine_open(path_bytes.as_ptr(), path_bytes.len(), &mut handle) };
        assert_eq!(rc, STATUS_OK);
        assert!(!handle.is_null());

        let exec = |json: &str| -> (i32, String) {
            let mut out_ptr: *mut u8 = std::ptr::null_mut();
            let mut out_len: usize = 0;
            // SAFETY: Valid handle and slices.
            let code = unsafe {
                axion_execute_json(
                    handle,
                    json.as_ptr(),
                    json.len(),
                    &mut out_ptr,
                    &mut out_len,
                )
            };
            assert!(!out_ptr.is_null());
            let slice = unsafe { std::slice::from_raw_parts(out_ptr, out_len) };
            let text = std::str::from_utf8(slice).unwrap().to_owned();
            unsafe { axion_buffer_free(out_ptr, out_len) };
            (code, text)
        };

        let (code, units_json) = exec(r#"{"op":"list_units"}"#);
        assert_eq!(code, STATUS_OK);
        let units_val: serde_json::Value = serde_json::from_str(&units_json).unwrap();
        let unit_id = units_val["data"][0]["id"].as_str().unwrap().to_owned();

        let create_req = format!(
            r#"{{"op":"create_product","unit_id":"{unit_id}","sku":"ffi-001","barcode":"00123456","name":"FFI Rice","currency_code":"USD","cost_price_minor":5000,"sale_price_minor":6500,"tax_rate_bps":500,"reorder_level_scaled":20000}}"#
        );
        let (code, created_json) = exec(&create_req);
        assert_eq!(code, STATUS_OK, "create failed: {created_json}");
        let created_val: serde_json::Value = serde_json::from_str(&created_json).unwrap();
        assert_eq!(created_val["data"]["sku"], "FFI-001");
        assert_eq!(created_val["data"]["barcode"], "00123456");

        // Malformed JSON returns structured error without crashing.
        let (bad_code, bad_json) = exec("{not-json");
        assert_eq!(bad_code, STATUS_BAD_REQUEST);
        assert!(bad_json.contains("BAD_REQUEST"));

        // SAFETY: Matches `axion_engine_open`.
        unsafe { axion_engine_close(handle) };
    }

    #[test]
    fn ffi_enforces_rbac_on_business_ops_once_owner_exists() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("ffi_rbac_test.db");
        let path_bytes = db_path.to_str().unwrap().as_bytes();

        let mut handle: *mut AxionEngineHandle = std::ptr::null_mut();
        // SAFETY: Valid stack pointers and slices.
        assert_eq!(
            unsafe { axion_engine_open(path_bytes.as_ptr(), path_bytes.len(), &mut handle) },
            STATUS_OK
        );

        let exec = |json: &str| -> (i32, String) {
            let mut out_ptr: *mut u8 = std::ptr::null_mut();
            let mut out_len: usize = 0;
            let code = unsafe {
                axion_execute_json(
                    handle,
                    json.as_ptr(),
                    json.len(),
                    &mut out_ptr,
                    &mut out_len,
                )
            };
            let slice = unsafe { std::slice::from_raw_parts(out_ptr, out_len) };
            let text = std::str::from_utf8(slice).unwrap().to_owned();
            unsafe { axion_buffer_free(out_ptr, out_len) };
            (code, text)
        };

        // 1. Setup initial Owner (locks down Phase 3–6 ops immediately)
        let (code, owner_json) = exec(
            r#"{"op":"setup_initial_owner","username":"owner","display_name":"Owner","password":"OwnerPass99!"}"#,
        );
        assert_eq!(code, STATUS_OK, "owner setup failed: {owner_json}");

        // 2. Calling list_accounts WITHOUT session_token must be REJECTED
        let (code, denied) = exec(r#"{"op":"list_accounts"}"#);
        assert_eq!(code, STATUS_ERROR);
        assert!(denied.contains("AUTH_REQUIRED"), "unexpected: {denied}");

        // 3. Sign in as Owner -> allowed to create Cashier and list accounts
        let (code, login_json) = exec(
            r#"{"op":"authenticate_user","username":"owner","password":"OwnerPass99!","device_label":"TEST"}"#,
        );
        assert_eq!(code, STATUS_OK, "login failed: {login_json}");
        let owner_token =
            serde_json::from_str::<serde_json::Value>(&login_json).unwrap()["data"]["token"]
                .as_str()
                .unwrap()
                .to_owned();

        let (code, accts_json) = exec(&format!(
            r#"{{"op":"list_accounts","session_token":"{owner_token}"}}"#
        ));
        assert_eq!(code, STATUS_OK, "owner list_accounts failed: {accts_json}");

        // 4. Create Cashier -> cashier CAN list_products, CANNOT list_accounts
        let (code, _) = exec(&format!(
            r#"{{"op":"create_user","session_token":"{owner_token}","username":"cashier","display_name":"Cashier","password":"CashierPass9!","role_code":"CASHIER"}}"#
        ));
        assert_eq!(code, STATUS_OK);
        let (_, cash_login) = exec(
            r#"{"op":"authenticate_user","username":"cashier","password":"CashierPass9!","device_label":"POS"}"#,
        );
        let cash_token =
            serde_json::from_str::<serde_json::Value>(&cash_login).unwrap()["data"]["token"]
                .as_str()
                .unwrap()
                .to_owned();

        let (code, denied_cash) = exec(&format!(
            r#"{{"op":"list_accounts","session_token":"{cash_token}"}}"#
        ));
        assert_eq!(code, STATUS_ERROR);
        assert!(
            denied_cash.contains("ACCESS_DENIED"),
            "unexpected: {denied_cash}"
        );

        let (code, _) = exec(&format!(
            r#"{{"op":"list_products","session_token":"{cash_token}"}}"#
        ));
        assert_eq!(code, STATUS_OK);

        // SAFETY: Matches `axion_engine_open`.
        unsafe { axion_engine_close(handle) };
    }
}
