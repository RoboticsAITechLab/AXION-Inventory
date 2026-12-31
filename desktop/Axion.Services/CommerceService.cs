namespace Axion.Services;

/// <summary>
/// Async facade for Suppliers, Customers, Purchase Orders, Sales Orders, and Invoices.
/// Shares the single Rust native engine session owned by <see cref="CatalogService"/>.
/// </summary>
public sealed class CommerceService
{
    private readonly CatalogService _session;

    public CommerceService(CatalogService session)
    {
        _session = session;
    }

    public Task<CoreResult<List<SupplierDto>>> ListSuppliersAsync(string? search = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SupplierDto>>(new { op = "list_suppliers", search }, ct);

    public Task<CoreResult<SupplierDto>> CreateSupplierAsync(
        string? supplierCode, string name, string? contactName, string? phone, string? email, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SupplierDto>(new
        {
            op = "create_supplier",
            supplier_code = supplierCode,
            name,
            contact_name = contactName,
            phone,
            email
        }, ct);

    public Task<CoreResult<bool>> ArchiveSupplierAsync(string id, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "archive_supplier", id }, ct);

    public Task<CoreResult<List<CustomerDto>>> ListCustomersAsync(string? search = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CustomerDto>>(new { op = "list_customers", search }, ct);

    public Task<CoreResult<CustomerDto>> CreateCustomerAsync(
        string? customerCode, string customerType, string name, string? phone, string? email, long creditLimitMinor, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CustomerDto>(new
        {
            op = "create_customer",
            customer_code = customerCode,
            customer_type = customerType,
            name,
            phone,
            email,
            credit_limit_minor = creditLimitMinor
        }, ct);

    public Task<CoreResult<List<PurchaseOrderDto>>> ListPurchaseOrdersAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<PurchaseOrderDto>>(new { op = "list_purchase_orders" }, ct);

    public Task<CoreResult<CreatedDocDto>> CreatePurchaseOrderAsync(
        string supplierId,
        string currencyCode,
        long shippingMinor,
        string? notes,
        string productId,
        long orderedScaled,
        long unitCostMinor,
        long discountBps,
        long taxRateBps,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CreatedDocDto>(new
        {
            op = "create_purchase_order",
            supplier_id = supplierId,
            currency_code = currencyCode,
            shipping_minor = shippingMinor,
            notes,
            product_id = productId,
            ordered_scaled = orderedScaled,
            unit_cost_minor = unitCostMinor,
            discount_bps = discountBps,
            tax_rate_bps = taxRateBps
        }, ct);

    public Task<CoreResult<List<PoItemDto>>> ListPoItemsAsync(string poId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<PoItemDto>>(new { op = "list_po_items", po_id = poId }, ct);

    public Task<CoreResult<string>> ReceivePoGoodsAsync(
        string poId, string poItemId, string productId, long acceptedScaled, long rejectedScaled, long unitCostMinor, string? deliveryRef, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "receive_po_goods",
            po_id = poId,
            po_item_id = poItemId,
            product_id = productId,
            accepted_scaled = acceptedScaled,
            rejected_scaled = rejectedScaled,
            unit_cost_minor = unitCostMinor,
            delivery_ref = deliveryRef,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<List<SalesOrderDto>>> ListSalesOrdersAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SalesOrderDto>>(new { op = "list_sales_orders" }, ct);

    public Task<CoreResult<CreatedDocDto>> CreateSalesOrderAsync(
        string? customerId,
        string currencyCode,
        long shippingMinor,
        string productId,
        long orderedScaled,
        long unitPriceMinor,
        long discountBps,
        long taxRateBps,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CreatedDocDto>(new
        {
            op = "create_sales_order",
            customer_id = customerId,
            currency_code = currencyCode,
            shipping_minor = shippingMinor,
            product_id = productId,
            ordered_scaled = orderedScaled,
            unit_price_minor = unitPriceMinor,
            discount_bps = discountBps,
            tax_rate_bps = taxRateBps
        }, ct);

    public Task<CoreResult<List<SoItemDto>>> ListSoItemsAsync(string soId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SoItemDto>>(new { op = "list_so_items", so_id = soId }, ct);

    public Task<CoreResult<string>> FulfilSalesOrderLineAsync(
        string soId, string soItemId, string productId, long quantityScaled, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "fulfil_sales_order_line",
            so_id = soId,
            so_item_id = soItemId,
            product_id = productId,
            quantity_scaled = quantityScaled,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<List<SalesInvoiceDto>>> ListSalesInvoicesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SalesInvoiceDto>>(new { op = "list_sales_invoices" }, ct);

    public Task<CoreResult<CreatedDocDto>> IssueSalesInvoiceAsync(
        string? customerId, string? soId, string currencyCode, long totalMinor, long taxMinor, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CreatedDocDto>(new
        {
            op = "issue_sales_invoice",
            customer_id = customerId,
            so_id = soId,
            currency_code = currencyCode,
            total_minor = totalMinor,
            tax_minor = taxMinor
        }, ct);

    public Task<CoreResult<string>> RecordSalesInvoicePaymentAsync(
        string invoiceId, string method, string currencyCode, long amountMinor, string? externalRef, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "record_sales_invoice_payment",
            invoice_id = invoiceId,
            method,
            currency_code = currencyCode,
            amount_minor = amountMinor,
            external_ref = externalRef,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<SalesPaymentResultDto>> RecordSalesInvoicePaymentWithGlAsync(
        string invoiceId, string method, string currencyCode, long amountMinor, string? externalRef, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SalesPaymentResultDto>(new
        {
            op = "record_sales_invoice_payment_with_gl",
            invoice_id = invoiceId,
            method,
            currency_code = currencyCode,
            amount_minor = amountMinor,
            external_ref = externalRef,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<List<RequisitionDto>>> ListRequisitionsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<RequisitionDto>>(new { op = "list_requisitions" }, ct);

    public Task<CoreResult<RequisitionDto>> CreateRequisitionAsync(
        string productId, long quantityScaled, string? justification, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<RequisitionDto>(new
        {
            op = "create_requisition",
            product_id = productId,
            quantity_scaled = quantityScaled,
            justification
        }, ct);

    public Task<CoreResult<bool>> UpdateRequisitionStatusAsync(string id, string status, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "update_requisition_status", id, status }, ct);

    public Task<CoreResult<List<GrnItemDto>>> ListGrnItemsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<GrnItemDto>>(new { op = "list_grn_items" }, ct);

    public Task<CoreResult<string>> CreatePurchaseReturnAsync(
        string grnItemId,
        long quantityScaled,
        long unitCostMinor,
        string reason,
        string idempotencyKey,
        string? originalInvoiceId = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "create_purchase_return",
            grn_item_id = grnItemId,
            quantity_scaled = quantityScaled,
            unit_cost_minor = unitCostMinor,
            reason,
            idempotency_key = idempotencyKey,
            original_invoice_id = originalInvoiceId
        }, ct);

    public Task<CoreResult<ReturnGlResultDto>> CreatePurchaseReturnWithGlAsync(
        string grnItemId,
        long quantityScaled,
        long unitCostMinor,
        string reason,
        string idempotencyKey,
        string? originalInvoiceId = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ReturnGlResultDto>(new
        {
            op = "create_purchase_return_with_gl",
            grn_item_id = grnItemId,
            quantity_scaled = quantityScaled,
            unit_cost_minor = unitCostMinor,
            reason,
            idempotency_key = idempotencyKey,
            original_invoice_id = originalInvoiceId
        }, ct);

    public Task<CoreResult<List<PurchaseInvoiceDto>>> ListPurchaseInvoicesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<PurchaseInvoiceDto>>(new { op = "list_purchase_invoices" }, ct);

    public Task<CoreResult<PurchaseInvoiceDto>> CreatePurchaseInvoiceAsync(
        string supplierId, string? poId, string supplierInvoiceNo, string currencyCode, long totalMinor, long taxMinor, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<PurchaseInvoiceDto>(new
        {
            op = "create_purchase_invoice",
            supplier_id = supplierId,
            po_id = poId,
            supplier_invoice_no = supplierInvoiceNo,
            currency_code = currencyCode,
            total_minor = totalMinor,
            tax_minor = taxMinor
        }, ct);

    public Task<CoreResult<List<ReturnableFulfilmentLineDto>>> ListReturnableFulfilmentsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<ReturnableFulfilmentLineDto>>(new { op = "list_returnable_fulfilments" }, ct);

    public Task<CoreResult<List<SalesReturnDto>>> ListSalesReturnsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SalesReturnDto>>(new { op = "list_sales_returns" }, ct);

    public Task<CoreResult<string>> CreateMultilineSalesReturnAsync(
        string fulfilmentId,
        IReadOnlyList<ReturnLineRequestDto> lines,
        string refundMethod,
        string reason,
        string idempotencyKey,
        string? originalInvoiceId = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "create_multiline_sales_return",
            fulfilment_id = fulfilmentId,
            lines,
            refund_method = refundMethod,
            reason,
            idempotency_key = idempotencyKey,
            original_invoice_id = originalInvoiceId
        }, ct);

    public Task<CoreResult<ReturnGlResultDto>> CreateMultilineSalesReturnWithGlAsync(
        string fulfilmentId,
        IReadOnlyList<ReturnLineRequestDto> lines,
        string refundMethod,
        string reason,
        string idempotencyKey,
        string? originalInvoiceId = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ReturnGlResultDto>(new
        {
            op = "create_multiline_sales_return_with_gl",
            fulfilment_id = fulfilmentId,
            lines,
            refund_method = refundMethod,
            reason,
            idempotency_key = idempotencyKey,
            original_invoice_id = originalInvoiceId
        }, ct);

    public Task<CoreResult<SalesReturnDetailDto>> GetSalesReturnDetailAsync(
        string returnId,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SalesReturnDetailDto>(
            new { op = "get_sales_return_detail", return_id = returnId }, ct);

    public Task<CoreResult<bool>> SetSupplierActiveAsync(
        string supplierId,
        bool isActive,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(
            new { op = "set_supplier_active", supplier_id = supplierId, is_active = isActive }, ct);

    public Task<CoreResult<string>> TransitionPoStatusAsync(
        string poId,
        string targetStatus,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(
            new { op = "transition_po_status", po_id = poId, target_status = targetStatus }, ct);

    public Task<CoreResult<List<SupplierDirectoryReportDto>>> GetSupplierDirectoryReportAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SupplierDirectoryReportDto>>(new { op = "get_supplier_directory_report" }, ct);

    public Task<CoreResult<List<PurchaseOrderReportDto>>> GetPurchaseOrderSummaryReportAsync(bool outstandingOnly = false, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<PurchaseOrderReportDto>>(
            new { op = "get_purchase_order_summary_report", outstanding_only = outstandingOnly }, ct);

    public Task<CoreResult<List<GoodsReceiptReportDto>>> GetGoodsReceiptHistoryReportAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<GoodsReceiptReportDto>>(new { op = "get_goods_receipt_history_report" }, ct);

    public Task<CoreResult<List<PurchasePriceHistoryReportDto>>> GetPurchasePriceHistoryReportAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<PurchasePriceHistoryReportDto>>(new { op = "get_purchase_price_history_report" }, ct);

    public Task<CoreResult<SupplierProfileDto>> GetSupplierProfileAsync(string supplierId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SupplierProfileDto>(new { op = "get_supplier_profile", supplier_id = supplierId }, ct);

    public Task<CoreResult<SupplierProfileDto>> CreateSupplierProfileAsync(object payload, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SupplierProfileDto>(payload, ct);

    public Task<CoreResult<SupplierProfileDto>> UpdateSupplierProfileAsync(object payload, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SupplierProfileDto>(payload, ct);

    public Task<CoreResult<List<SupplierProductDto>>> ListSupplierProductsAsync(string? supplierId = null, string? search = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SupplierProductDto>>(new { op = "list_supplier_products", supplier_id = supplierId, search }, ct);

    public Task<CoreResult<SupplierProductDto>> CreateSupplierProductAsync(
        string supplierId, string productId, string? supplierSku, long moqScaled, long leadTimeDays,
        string currencyCode, bool isPreferred, string? notes, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SupplierProductDto>(new
        {
            op = "create_supplier_product",
            supplier_id = supplierId,
            product_id = productId,
            supplier_sku = supplierSku,
            moq_scaled = moqScaled,
            lead_time_days = leadTimeDays,
            currency_code = currencyCode,
            is_preferred = isPreferred,
            notes
        }, ct);

    public Task<CoreResult<SupplierProductDto>> UpdateSupplierProductAsync(
        string mappingId, string supplierId, string productId, string? supplierSku, long moqScaled, long leadTimeDays,
        string currencyCode, bool isPreferred, string? notes, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SupplierProductDto>(new
        {
            op = "update_supplier_product",
            mapping_id = mappingId,
            supplier_id = supplierId,
            product_id = productId,
            supplier_sku = supplierSku,
            moq_scaled = moqScaled,
            lead_time_days = leadTimeDays,
            currency_code = currencyCode,
            is_preferred = isPreferred,
            notes
        }, ct);

    public Task<CoreResult<bool>> DeleteSupplierProductAsync(string mappingId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "delete_supplier_product", mapping_id = mappingId }, ct);

    public Task<CoreResult<SalesAnalyticsSummaryDto>> GetSalesAnalyticsSummaryAsync(
        long todayStartMs, long todayEndMs, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SalesAnalyticsSummaryDto>(new
        {
            op = "get_sales_analytics_summary",
            today_start_ms = todayStartMs,
            today_end_ms = todayEndMs
        }, ct);

    public Task<CoreResult<List<SalesInvoicePaymentDto>>> ListSalesInvoicePaymentsAsync(
        string invoiceId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SalesInvoicePaymentDto>>(
            new { op = "list_sales_invoice_payments", invoice_id = invoiceId }, ct);

    public Task<CoreResult<SalesOrderDetailDto>> GetSalesOrderDetailAsync(
        string soId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SalesOrderDetailDto>(
            new { op = "get_sales_order_detail", so_id = soId }, ct);

    public Task<CoreResult<string>> CreateSalesReturnForFulfilmentAsync(
        string fulfilmentId,
        string productId,
        long quantityScaled,
        long refundMinor,
        string refundMethod,
        bool restock,
        string reason,
        string idempotencyKey,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "create_sales_return",
            fulfilment_id = fulfilmentId,
            product_id = productId,
            quantity_scaled = quantityScaled,
            refund_minor = refundMinor,
            refund_method = refundMethod,
            restock,
            reason,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<string>> CreateSalesReturnAsync(
        string productId, long quantityScaled, long refundMinor, string refundMethod, bool restock, string reason, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "create_sales_return",
            product_id = productId,
            quantity_scaled = quantityScaled,
            refund_minor = refundMinor,
            refund_method = refundMethod,
            restock,
            reason
        }, ct);

    public Task<CoreResult<ReportsSummaryDto>> GetReportsSummaryAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ReportsSummaryDto>(new { op = "get_reports_summary" }, ct);

    public Task<CoreResult<BackupReportDto>> CreateBackupAsync(string destPath, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BackupReportDto>(new { op = "create_backup", dest_path = destPath }, ct);

    public Task<CoreResult<BackupReportDto>> VerifyBackupAsync(string path, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BackupReportDto>(new { op = "verify_backup", path }, ct);

    public Task<CoreResult<Documents.SalesInvoiceDocument>> GetSalesInvoiceDocumentAsync(string invoiceId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<Documents.SalesInvoiceDocument>(new { op = "get_sales_invoice_document", invoice_id = invoiceId }, ct);

    public Task<CoreResult<Documents.PurchaseOrderDocument>> GetPurchaseOrderDocumentAsync(string poId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<Documents.PurchaseOrderDocument>(new { op = "get_purchase_order_document", po_id = poId }, ct);

    public Task<CoreResult<EnterpriseSalesInsightsDto>> GetEnterpriseSalesInsightsAsync(long fromMs, long toMs, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<EnterpriseSalesInsightsDto>(new { op = "get_enterprise_sales_insights", from_ms = fromMs, to_ms = toMs }, ct);

    public Task<CoreResult<List<SalesProductReportDto>>> GetSalesByProductReportAsync(long fromMs, long toMs, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SalesProductReportDto>>(new { op = "get_sales_by_product_report", from_ms = fromMs, to_ms = toMs }, ct);

    public Task<CoreResult<List<SalesCustomerReportDto>>> GetSalesByCustomerReportAsync(long fromMs, long toMs, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SalesCustomerReportDto>>(new { op = "get_sales_by_customer_report", from_ms = fromMs, to_ms = toMs }, ct);

    public Task<CoreResult<long>> UpdateDraftPurchaseOrderAsync(
        string poId, long shippingMinor, string? notes, IReadOnlyList<PoLineEditDto> lines, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<long>(new
        {
            op = "update_draft_purchase_order",
            po_id = poId,
            shipping_minor = shippingMinor,
            notes,
            lines
        }, ct);

    public Task<CoreResult<string>> ReceivePoGoodsToWarehouseAsync(
        string poId, string poItemId, string warehouseId, string productId,
        long acceptedScaled, long rejectedScaled, long unitCostMinor,
        string? deliveryRef, string idempotencyKey, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "receive_po_goods_to_warehouse",
            po_id = poId,
            po_item_id = poItemId,
            warehouse_id = warehouseId,
            product_id = productId,
            accepted_scaled = acceptedScaled,
            rejected_scaled = rejectedScaled,
            unit_cost_minor = unitCostMinor,
            delivery_ref = deliveryRef,
            idempotency_key = idempotencyKey
        }, ct);

    public Task<CoreResult<SupplierPaymentCreatedDto>> RecordSupplierPaymentAsync(
        string supplierId, long? paymentDateMs, string method, string currencyCode, long amountMinor,
        string? referenceNo, string? notes, string idempotencyKey,
        IReadOnlyList<SupplierAllocationInputDto> allocations, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SupplierPaymentCreatedDto>(new
        {
            op = "record_supplier_payment",
            supplier_id = supplierId,
            payment_date_ms = paymentDateMs,
            method,
            currency_code = currencyCode,
            amount_minor = amountMinor,
            reference_no = referenceNo,
            notes,
            idempotency_key = idempotencyKey,
            allocations
        }, ct);

    public Task<CoreResult<long>> AllocateSupplierPaymentAsync(
        string paymentId, IReadOnlyList<SupplierAllocationInputDto> allocations, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<long>(new
        {
            op = "allocate_supplier_payment",
            payment_id = paymentId,
            allocations
        }, ct);

    public Task<CoreResult<string>> ReverseSupplierPaymentAsync(
        string paymentId, string reason, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<string>(new
        {
            op = "reverse_supplier_payment",
            payment_id = paymentId,
            reason
        }, ct);

    public Task<CoreResult<List<SupplierPaymentDto>>> ListSupplierPaymentsAsync(
        string? supplierId = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SupplierPaymentDto>>(new
        {
            op = "list_supplier_payments",
            supplier_id = supplierId
        }, ct);

    public Task<CoreResult<List<SupplierPaymentAllocationDto>>> ListSupplierPaymentAllocationsAsync(
        string? paymentId = null, string? purchaseInvoiceId = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SupplierPaymentAllocationDto>>(new
        {
            op = "list_supplier_payment_allocations",
            payment_id = paymentId,
            purchase_invoice_id = purchaseInvoiceId
        }, ct);

    public Task<CoreResult<List<SupplierPayableDto>>> ListSupplierPayablesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SupplierPayableDto>>(new { op = "list_supplier_payables" }, ct);

    public Task<CoreResult<List<WarehouseDto>>> ListWarehousesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<WarehouseDto>>(new { op = "list_warehouses" }, ct);

    // Batch 07: Customer & CRM Management
    public Task<CoreResult<CustomerDashboardDto>> GetCustomerDashboardSummaryAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CustomerDashboardDto>(new { op = "get_customer_dashboard_summary" }, ct);

    public Task<CoreResult<List<CustomerGroupDto>>> ListCustomerGroupsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CustomerGroupDto>>(new { op = "list_customer_groups" }, ct);

    public Task<CoreResult<CustomerGroupDto>> CreateCustomerGroupAsync(
        string name, string? description, long defaultDiscountBps, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CustomerGroupDto>(new
        {
            op = "create_customer_group",
            name,
            description,
            default_discount_bps = defaultDiscountBps
        }, ct);

    public Task<CoreResult<bool>> UpdateCustomerGroupAsync(
        string groupId, string name, string? description, long defaultDiscountBps, bool isActive, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "update_customer_group",
            group_id = groupId,
            name,
            description,
            default_discount_bps = defaultDiscountBps,
            is_active = isActive
        }, ct);

    public Task<CoreResult<CustomerProfileDto>> GetCustomerProfileAsync(string customerId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CustomerProfileDto>(new { op = "get_customer_profile", customer_id = customerId }, ct);

    public Task<CoreResult<CustomerProfileDto>> UpdateCustomerProfileAsync(object payload, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CustomerProfileDto>(payload, ct);

    public Task<CoreResult<bool>> SetCustomerActiveAsync(string customerId, bool isActive, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "set_customer_active", customer_id = customerId, is_active = isActive }, ct);

    public Task<CoreResult<bool>> ArchiveCustomerAsync(string customerId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "archive_customer", customer_id = customerId }, ct);

    public Task<CoreResult<bool>> RestoreCustomerAsync(string customerId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "restore_customer", customer_id = customerId }, ct);

    public Task<CoreResult<List<CustomerTransactionDto>>> ListCustomerTransactionsAsync(string customerId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CustomerTransactionDto>>(new { op = "list_customer_transactions", customer_id = customerId }, ct);

    public Task<CoreResult<List<CustomerReceivableDto>>> ListCustomerReceivablesAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CustomerReceivableDto>>(new { op = "list_customer_receivables" }, ct);

    public Task<CoreResult<List<CrmActivityDto>>> ListCrmActivitiesAsync(string? customerId = null, string? status = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CrmActivityDto>>(new { op = "list_crm_activities", customer_id = customerId, status }, ct);

    public Task<CoreResult<CrmActivityDto>> CreateCrmActivityAsync(
        string customerId, string activityType, string subject, string? description, long? dueDateMs, string priority, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CrmActivityDto>(new
        {
            op = "create_crm_activity",
            customer_id = customerId,
            activity_type = activityType,
            subject,
            description,
            due_date_ms = dueDateMs,
            priority
        }, ct);

    public Task<CoreResult<bool>> UpdateCrmActivityStatusAsync(string activityId, string status, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "update_crm_activity_status", activity_id = activityId, status }, ct);

    public Task<CoreResult<List<CustomerSkuPriceDto>>> ListCustomerSkuPricesAsync(
        string? customerId = null, bool includeInactive = true, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<CustomerSkuPriceDto>>(new
        {
            op = "list_customer_sku_prices",
            customer_id = customerId,
            include_inactive = includeInactive
        }, ct);

    public Task<CoreResult<CustomerSkuPriceDto>> CreateCustomerSkuPriceAsync(
        string customerId, string productId, string pricingType, long? fixedPriceMinor,
        long discountBps, string currencyCode, long? effectiveFromMs = null, long? effectiveToMs = null,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<CustomerSkuPriceDto>(new
        {
            op = "create_customer_sku_price",
            customer_id = customerId,
            product_id = productId,
            pricing_type = pricingType,
            fixed_price_minor = fixedPriceMinor,
            discount_bps = discountBps,
            currency_code = currencyCode,
            effective_from_ms = effectiveFromMs,
            effective_to_ms = effectiveToMs
        }, ct);

    public Task<CoreResult<bool>> SetCustomerSkuPriceActiveAsync(string ruleId, bool isActive, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "set_customer_sku_price_active",
            rule_id = ruleId,
            is_active = isActive
        }, ct);

    public Task<CoreResult<ResolvedCustomerPriceDto>> ResolveCustomerProductPriceAsync(
        string? customerId, string productId, long? asOfMs = null, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ResolvedCustomerPriceDto>(new
        {
            op = "resolve_customer_product_price",
            customer_id = customerId,
            product_id = productId,
            as_of_ms = asOfMs
        }, ct);

    public Task<CoreResult<ProductPageDto>> ListActiveProductsPageAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<ProductPageDto>(new
        {
            op = "list_products",
            status = "active",
            sort_by = "name",
            sort_dir = "asc",
            page = 1,
            page_size = 200
        }, ct);
}
