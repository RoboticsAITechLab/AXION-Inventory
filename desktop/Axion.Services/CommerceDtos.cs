using System.Text.Json.Serialization;

namespace Axion.Services;

public sealed record SupplierDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("supplier_code")] string? SupplierCode,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("contact_name")] string? ContactName,
    [property: JsonPropertyName("phone")] string? Phone,
    [property: JsonPropertyName("email")] string? Email,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("outstanding_minor")] long OutstandingMinor)
{
    public string FormattedOutstanding => $"{OutstandingMinor / 100.0m:F2}";
}

public sealed record SupplierProfileDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("supplier_code")] string? SupplierCode,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("legal_name")] string? LegalName,
    [property: JsonPropertyName("contact_name")] string? ContactName,
    [property: JsonPropertyName("phone")] string? Phone,
    [property: JsonPropertyName("email")] string? Email,
    [property: JsonPropertyName("website")] string? Website,
    [property: JsonPropertyName("tax_identifier")] string? TaxIdentifier,
    [property: JsonPropertyName("address")] string? Address,
    [property: JsonPropertyName("billing_address")] string? BillingAddress,
    [property: JsonPropertyName("shipping_address")] string? ShippingAddress,
    [property: JsonPropertyName("city")] string? City,
    [property: JsonPropertyName("state")] string? State,
    [property: JsonPropertyName("country")] string? Country,
    [property: JsonPropertyName("postal_code")] string? PostalCode,
    [property: JsonPropertyName("payment_terms_days")] long PaymentTermsDays,
    [property: JsonPropertyName("currency_code")] string? CurrencyCode,
    [property: JsonPropertyName("credit_limit_minor")] long CreditLimitMinor,
    [property: JsonPropertyName("lead_time_days")] long LeadTimeDays,
    [property: JsonPropertyName("notes")] string? Notes,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("outstanding_minor")] long OutstandingMinor);

public sealed record SupplierProductDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("supplier_id")] string SupplierId,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("supplier_sku")] string? SupplierSku,
    [property: JsonPropertyName("moq_scaled")] long MoqScaled,
    [property: JsonPropertyName("lead_time_days")] long LeadTimeDays,
    [property: JsonPropertyName("last_price_minor")] long LastPriceMinor,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("is_preferred")] bool IsPreferred,
    [property: JsonPropertyName("notes")] string? Notes,
    [property: JsonPropertyName("updated_at_ms")] long UpdatedAtMs)
{
    public string MoqDisplay => $"{MoqScaled / 10_000.0m:0.####}";
    public string LastPriceDisplay => ActiveCurrencyContext.FormatMinor(LastPriceMinor);
    public string PreferredDisplay => IsPreferred ? "Preferred" : "Standard";
}

public sealed record CustomerDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("customer_code")] string? CustomerCode,
    [property: JsonPropertyName("customer_type")] string CustomerType,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("phone")] string? Phone,
    [property: JsonPropertyName("email")] string? Email,
    [property: JsonPropertyName("credit_limit_minor")] long CreditLimitMinor,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("outstanding_minor")] long OutstandingMinor)
{
    public string FormattedCreditLimit => $"{CreditLimitMinor / 100.0m:F2}";
    public string FormattedOutstanding => $"{OutstandingMinor / 100.0m:F2}";
}

public sealed record PurchaseOrderDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("created_at")] long CreatedAt)
{
    public string FormattedTotal => $"{CurrencyCode} {TotalMinor / 100.0m:F2}";
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record SalesOrderDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("customer_name")] string? CustomerName,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("created_at")] long CreatedAt)
{
    public string CustomerDisplay => CustomerName ?? "Walk-in";
    public string FormattedTotal => $"{CurrencyCode} {TotalMinor / 100.0m:F2}";
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record SalesInvoiceDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("customer_name")] string? CustomerName,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("paid_minor")] long PaidMinor,
    [property: JsonPropertyName("created_at")] long CreatedAt,
    [property: JsonPropertyName("so_id")] string? SoId = null)
{
    public string CustomerDisplay => CustomerName ?? "Walk-in";
    public string FormattedTotal => $"{CurrencyCode} {TotalMinor / 100.0m:F2}";
    public string FormattedPaid => $"{CurrencyCode} {PaidMinor / 100.0m:F2}";
    public string FormattedDue => $"{CurrencyCode} {Math.Max(0, TotalMinor - PaidMinor) / 100.0m:F2}";
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record CreatedDocDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("gl_post_status")] string? GlPostStatus = null,
    [property: JsonPropertyName("gl_journal_doc_number")] string? GlJournalDocNumber = null,
    [property: JsonPropertyName("gl_error")] string? GlError = null);

public sealed record PoItemDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("ordered_scaled")] long OrderedScaled,
    [property: JsonPropertyName("received_scaled")] long ReceivedScaled,
    [property: JsonPropertyName("unit_cost_minor")] long UnitCostMinor)
{
    public long RemainingScaled => Math.Max(0, OrderedScaled - ReceivedScaled);
}

public sealed record SoItemDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("ordered_scaled")] long OrderedScaled,
    [property: JsonPropertyName("fulfilled_scaled")] long FulfilledScaled,
    [property: JsonPropertyName("unit_price_minor")] long UnitPriceMinor)
{
    public long RemainingScaled => Math.Max(0, OrderedScaled - FulfilledScaled);
}

public sealed record RequisitionDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("justification")] string? Justification,
    [property: JsonPropertyName("created_at")] long CreatedAt)
{
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record GrnItemDto(
    [property: JsonPropertyName("grn_id")] string GrnId,
    [property: JsonPropertyName("grn_number")] string GrnNumber,
    [property: JsonPropertyName("grn_item_id")] string GrnItemId,
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("accepted_scaled")] long AcceptedScaled,
    [property: JsonPropertyName("returned_scaled")] long ReturnedScaled,
    [property: JsonPropertyName("po_id")] string PoId = "")
{
    public long EligibleReturnScaled => Math.Max(0, AcceptedScaled - ReturnedScaled);
    public string AcceptedDisplay => $"{AcceptedScaled / 10_000.0m:0.####}";
    public string ReturnedDisplay => $"{ReturnedScaled / 10_000.0m:0.####}";
    public string EligibleDisplay => $"{EligibleReturnScaled / 10_000.0m:0.####}";
}

public sealed record PurchaseInvoiceDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("supplier_invoice_no")] string SupplierInvoiceNo,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("match_status")] string MatchStatus,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("paid_minor")] long PaidMinor,
    [property: JsonPropertyName("po_id")] string? PoId = null,
    [property: JsonPropertyName("gl_post_status")] string? GlPostStatus = null,
    [property: JsonPropertyName("gl_journal_doc_number")] string? GlJournalDocNumber = null,
    [property: JsonPropertyName("gl_error")] string? GlError = null)
{
    public string FormattedTotal => $"{CurrencyCode} {TotalMinor / 100.0m:F2}";
    public string FormattedPaid => $"{CurrencyCode} {PaidMinor / 100.0m:F2}";
    public string FormattedDue => $"{CurrencyCode} {Math.Max(0, TotalMinor - PaidMinor) / 100.0m:F2}";
    public string Label => $"{DocNumber} ({SupplierInvoiceNo}) — {SupplierName} [Due: {FormattedDue}]";
}

public sealed record ReturnGlResultDto(
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("return_id")] string? ReturnId = null,
    [property: JsonPropertyName("gl_post_status")] string? GlPostStatus = null,
    [property: JsonPropertyName("gl_journal_doc_number")] string? GlJournalDocNumber = null,
    [property: JsonPropertyName("gl_error")] string? GlError = null);

public sealed record SupplierAllocationInputDto(
    [property: JsonPropertyName("purchase_invoice_id")] string PurchaseInvoiceId,
    [property: JsonPropertyName("amount_minor")] long AmountMinor);

public sealed record PoLineEditDto(
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("ordered_scaled")] long OrderedScaled,
    [property: JsonPropertyName("unit_cost_minor")] long UnitCostMinor,
    [property: JsonPropertyName("discount_bps")] long DiscountBps,
    [property: JsonPropertyName("tax_rate_bps")] long TaxRateBps);

public sealed record SalesPaymentResultDto(
    [property: JsonPropertyName("invoice_status")] string InvoiceStatus,
    [property: JsonPropertyName("payment_id")] string? PaymentId,
    [property: JsonPropertyName("gl_post_status")] string? GlPostStatus = null,
    [property: JsonPropertyName("gl_journal_doc_number")] string? GlJournalDocNumber = null,
    [property: JsonPropertyName("gl_error")] string? GlError = null);

public sealed record SupplierPaymentCreatedDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("gl_post_status")] string? GlPostStatus = null,
    [property: JsonPropertyName("gl_journal_doc_number")] string? GlJournalDocNumber = null,
    [property: JsonPropertyName("gl_error")] string? GlError = null);

public sealed record SupplierPaymentDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("supplier_id")] string SupplierId,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("payment_date_ms")] long PaymentDateMs,
    [property: JsonPropertyName("method")] string Method,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("amount_minor")] long AmountMinor,
    [property: JsonPropertyName("allocated_minor")] long AllocatedMinor,
    [property: JsonPropertyName("unallocated_minor")] long UnallocatedMinor,
    [property: JsonPropertyName("reference_no")] string? ReferenceNo,
    [property: JsonPropertyName("notes")] string? Notes,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("reversed_at_ms")] long? ReversedAtMs,
    [property: JsonPropertyName("reversal_reason")] string? ReversalReason,
    [property: JsonPropertyName("created_at")] long CreatedAt)
{
    public string FormattedAmount => $"{CurrencyCode} {AmountMinor / 100.0m:F2}";
    public string FormattedAllocated => $"{CurrencyCode} {AllocatedMinor / 100.0m:F2}";
    public string FormattedUnallocated => $"{CurrencyCode} {UnallocatedMinor / 100.0m:F2}";
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(PaymentDateMs).ToLocalTime().ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.CurrentCulture);
    public string ReferenceDisplay => string.IsNullOrWhiteSpace(ReferenceNo) ? "—" : ReferenceNo;
}

public sealed record SupplierPaymentAllocationDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("payment_id")] string PaymentId,
    [property: JsonPropertyName("payment_doc_number")] string PaymentDocNumber,
    [property: JsonPropertyName("purchase_invoice_id")] string PurchaseInvoiceId,
    [property: JsonPropertyName("invoice_doc_number")] string InvoiceDocNumber,
    [property: JsonPropertyName("supplier_invoice_no")] string SupplierInvoiceNo,
    [property: JsonPropertyName("amount_minor")] long AmountMinor,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("created_at")] long CreatedAt,
    [property: JsonPropertyName("reversed_at_ms")] long? ReversedAtMs)
{
    public string FormattedAmount => ActiveCurrencyContext.FormatMinor(AmountMinor);
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record SupplierPayableDto(
    [property: JsonPropertyName("supplier_id")] string SupplierId,
    [property: JsonPropertyName("supplier_code")] string? SupplierCode,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("invoice_count")] long InvoiceCount,
    [property: JsonPropertyName("open_invoice_count")] long OpenInvoiceCount,
    [property: JsonPropertyName("total_invoiced_minor")] long TotalInvoicedMinor,
    [property: JsonPropertyName("total_paid_minor")] long TotalPaidMinor,
    [property: JsonPropertyName("outstanding_minor")] long OutstandingMinor,
    [property: JsonPropertyName("unallocated_payments_minor")] long UnallocatedPaymentsMinor,
    [property: JsonPropertyName("net_payable_minor")] long NetPayableMinor)
{
    public string CodeDisplay => string.IsNullOrWhiteSpace(SupplierCode) ? "—" : SupplierCode;
    public string FormattedInvoiced => ActiveCurrencyContext.FormatMinor(TotalInvoicedMinor);
    public string FormattedPaid => ActiveCurrencyContext.FormatMinor(TotalPaidMinor);
    public string FormattedOutstanding => ActiveCurrencyContext.FormatMinor(OutstandingMinor);
    public string FormattedUnallocated => ActiveCurrencyContext.FormatMinor(UnallocatedPaymentsMinor);
    public string FormattedNetPayable => ActiveCurrencyContext.FormatMinor(NetPayableMinor);
}

public sealed record ReturnableFulfilmentLineDto(
    [property: JsonPropertyName("fulfilment_id")] string FulfilmentId,
    [property: JsonPropertyName("fulfilment_doc_no")] string FulfilmentDocNo,
    [property: JsonPropertyName("so_doc_no")] string SoDocNo,
    [property: JsonPropertyName("so_id")] string SoId,
    [property: JsonPropertyName("customer_name")] string CustomerName,
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("fulfilled_at_ms")] long FulfilledAtMs,
    [property: JsonPropertyName("fulfilled_scaled")] long FulfilledScaled,
    [property: JsonPropertyName("returned_scaled")] long ReturnedScaled,
    [property: JsonPropertyName("remaining_returnable_scaled")] long RemainingReturnableScaled,
    [property: JsonPropertyName("has_fifo_trace")] bool HasFifoTrace)
{
    public string FulfilledQtyDisplay => $"{FulfilledScaled / 10_000.0m:0.####}";
    public string ReturnedQtyDisplay => $"{ReturnedScaled / 10_000.0m:0.####}";
    public string RemainingQtyDisplay => $"{RemainingReturnableScaled / 10_000.0m:0.####}";
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(FulfilledAtMs).ToLocalTime().ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.CurrentCulture);
    public string TraceDisplay => HasFifoTrace ? "FIFO Traced" : "No FIFO Layer";
    public string Label => $"{FulfilmentDocNo} | {SoDocNo} | {CustomerName} | {Sku} — {ProductName} (Rem: {RemainingQtyDisplay})";
}

public sealed record SalesReturnDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("quantity_scaled")] long QuantityScaled,
    [property: JsonPropertyName("refund_minor")] long RefundMinor,
    [property: JsonPropertyName("restocked")] bool Restocked,
    [property: JsonPropertyName("reason")] string? Reason,
    [property: JsonPropertyName("created_at")] long CreatedAt,
    [property: JsonPropertyName("fulfilment_doc_no")] string? FulfilmentDocNo = null,
    [property: JsonPropertyName("customer_name")] string? CustomerName = null)
{
    public string QtyDisplay => $"{QuantityScaled / 10_000.0m:0.####}";
    public string RefundDisplay => ActiveCurrencyContext.FormatMinor(RefundMinor);
    public string RestockedDisplay => Restocked ? "Yes" : "No";
    public string FulfilmentDisplay => string.IsNullOrWhiteSpace(FulfilmentDocNo) ? "Unlinked (Legacy)" : FulfilmentDocNo;
    public string CustomerDisplay => string.IsNullOrWhiteSpace(CustomerName) ? "—" : CustomerName;
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record ReturnLineRequestDto(
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("quantity_scaled")] long QuantityScaled,
    [property: JsonPropertyName("refund_minor")] long RefundMinor,
    [property: JsonPropertyName("restock")] bool Restock);

public sealed record SalesReturnDetailLineDto(
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("quantity_scaled")] long QuantityScaled,
    [property: JsonPropertyName("refund_minor")] long RefundMinor,
    [property: JsonPropertyName("restocked")] bool Restocked,
    [property: JsonPropertyName("fulfilment_doc_no")] string? FulfilmentDocNo,
    [property: JsonPropertyName("fifo_restored_scaled")] long FifoRestoredScaled)
{
    public string QtyDisplay => $"{QuantityScaled / 10_000.0m:0.####}";
    public string RefundDisplay => ActiveCurrencyContext.FormatMinor(RefundMinor);
    public string RestockedDisplay => Restocked ? "Restocked" : "Non-Restocked";
    public string FifoRestoredDisplay => $"{FifoRestoredScaled / 10_000.0m:0.####}";
}

public sealed record SalesReturnDetailDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("fulfilment_doc_no")] string? FulfilmentDocNo,
    [property: JsonPropertyName("customer_name")] string? CustomerName,
    [property: JsonPropertyName("reason")] string? Reason,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("total_refund_minor")] long TotalRefundMinor,
    [property: JsonPropertyName("refund_method")] string? RefundMethod,
    [property: JsonPropertyName("created_at")] long CreatedAt,
    [property: JsonPropertyName("lines")] List<SalesReturnDetailLineDto> Lines)
{
    public string TotalRefundDisplay => ActiveCurrencyContext.FormatMinor(TotalRefundMinor);
    public string FulfilmentDisplay => string.IsNullOrWhiteSpace(FulfilmentDocNo) ? "Unlinked (Legacy)" : FulfilmentDocNo;
    public string CustomerDisplay => string.IsNullOrWhiteSpace(CustomerName) ? "—" : CustomerName;
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record SupplierDirectoryReportDto(
    [property: JsonPropertyName("supplier_code")] string SupplierCode,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("contact_name")] string ContactName,
    [property: JsonPropertyName("phone")] string Phone,
    [property: JsonPropertyName("email")] string Email,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("po_count")] long PoCount,
    [property: JsonPropertyName("total_po_minor")] long TotalPoMinor,
    [property: JsonPropertyName("outstanding_po_count")] long OutstandingPoCount)
{
    public string StatusDisplay => IsActive ? "Active" : "Inactive";
    public string TotalPoDisplay => ActiveCurrencyContext.FormatMinor(TotalPoMinor);
}

public sealed record PurchaseOrderReportDto(
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("ordered_scaled")] long OrderedScaled,
    [property: JsonPropertyName("received_scaled")] long ReceivedScaled,
    [property: JsonPropertyName("outstanding_scaled")] long OutstandingScaled,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("created_at_ms")] long CreatedAtMs)
{
    public string OrderedDisplay => $"{OrderedScaled / 10_000.0m:0.####}";
    public string ReceivedDisplay => $"{ReceivedScaled / 10_000.0m:0.####}";
    public string OutstandingDisplay => $"{OutstandingScaled / 10_000.0m:0.####}";
    public string TotalDisplay => ActiveCurrencyContext.FormatMinor(TotalMinor);
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAtMs).LocalDateTime.ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.InvariantCulture);
}

public sealed record GoodsReceiptReportDto(
    [property: JsonPropertyName("grn_doc_no")] string GrnDocNo,
    [property: JsonPropertyName("po_doc_no")] string PoDocNo,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("warehouse_code")] string WarehouseCode,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("accepted_scaled")] long AcceptedScaled,
    [property: JsonPropertyName("rejected_scaled")] long RejectedScaled,
    [property: JsonPropertyName("delivery_date_ms")] long DeliveryDateMs)
{
    public string AcceptedDisplay => $"{AcceptedScaled / 10_000.0m:0.####}";
    public string RejectedDisplay => $"{RejectedScaled / 10_000.0m:0.####}";
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(DeliveryDateMs).LocalDateTime.ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.InvariantCulture);
}

public sealed record PurchasePriceHistoryReportDto(
    [property: JsonPropertyName("received_at_ms")] long ReceivedAtMs,
    [property: JsonPropertyName("grn_doc_no")] string GrnDocNo,
    [property: JsonPropertyName("supplier_name")] string SupplierName,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("qty_received_scaled")] long QtyReceivedScaled,
    [property: JsonPropertyName("unit_cost_minor")] long UnitCostMinor,
    [property: JsonPropertyName("total_cost_minor")] long TotalCostMinor,
    [property: JsonPropertyName("currency_code")] string CurrencyCode)
{
    public string QtyDisplay => $"{QtyReceivedScaled / 10_000.0m:0.####}";
    public string UnitCostDisplay => ActiveCurrencyContext.FormatMinor(UnitCostMinor);
    public string TotalCostDisplay => ActiveCurrencyContext.FormatMinor(TotalCostMinor);
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(ReceivedAtMs).LocalDateTime.ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.InvariantCulture);
}

public sealed record SalesAnalyticsSummaryDto(
    [property: JsonPropertyName("today_sales_minor")] long TodaySalesMinor,
    [property: JsonPropertyName("today_invoice_count")] long TodayInvoiceCount,
    [property: JsonPropertyName("total_invoiced_minor")] long TotalInvoicedMinor,
    [property: JsonPropertyName("total_collected_minor")] long TotalCollectedMinor,
    [property: JsonPropertyName("total_outstanding_minor")] long TotalOutstandingMinor,
    [property: JsonPropertyName("unpaid_invoice_count")] long UnpaidInvoiceCount,
    [property: JsonPropertyName("partially_paid_invoice_count")] long PartiallyPaidInvoiceCount,
    [property: JsonPropertyName("paid_invoice_count")] long PaidInvoiceCount,
    [property: JsonPropertyName("total_orders_count")] long TotalOrdersCount,
    [property: JsonPropertyName("total_returns_count")] long TotalReturnsCount,
    [property: JsonPropertyName("total_refunded_minor")] long TotalRefundedMinor)
{
    public string TodaySalesDisplay => ActiveCurrencyContext.FormatMinor(TodaySalesMinor);
    public string TotalInvoicedDisplay => ActiveCurrencyContext.FormatMinor(TotalInvoicedMinor);
    public string TotalCollectedDisplay => ActiveCurrencyContext.FormatMinor(TotalCollectedMinor);
    public string TotalOutstandingDisplay => ActiveCurrencyContext.FormatMinor(TotalOutstandingMinor);
    public string TotalRefundedDisplay => ActiveCurrencyContext.FormatMinor(TotalRefundedMinor);
}

public sealed record SalesInvoicePaymentDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("method")] string Method,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("amount_minor")] long AmountMinor,
    [property: JsonPropertyName("external_ref")] string? ExternalRef,
    [property: JsonPropertyName("created_at_ms")] long CreatedAtMs)
{
    public string AmountDisplay => ActiveCurrencyContext.FormatMinor(AmountMinor);
    public string ReferenceDisplay => string.IsNullOrWhiteSpace(ExternalRef) ? "—" : ExternalRef;
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAtMs).ToLocalTime().ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record SalesOrderDetailLineDto(
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("ordered_scaled")] long OrderedScaled,
    [property: JsonPropertyName("fulfilled_scaled")] long FulfilledScaled,
    [property: JsonPropertyName("unit_price_minor")] long UnitPriceMinor,
    [property: JsonPropertyName("discount_bps")] long DiscountBps,
    [property: JsonPropertyName("tax_rate_bps")] long TaxRateBps,
    [property: JsonPropertyName("line_tax_minor")] long LineTaxMinor,
    [property: JsonPropertyName("line_total_minor")] long LineTotalMinor)
{
    public string OrderedDisplay => $"{OrderedScaled / 10_000.0m:0.####}";
    public string FulfilledDisplay => $"{FulfilledScaled / 10_000.0m:0.####}";
    public string UnitPriceDisplay => ActiveCurrencyContext.FormatMinor(UnitPriceMinor);
    public string TaxDisplay => ActiveCurrencyContext.FormatMinor(LineTaxMinor);
    public string LineTotalDisplay => ActiveCurrencyContext.FormatMinor(LineTotalMinor);
}

public sealed record SalesOrderDetailDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("customer_name")] string CustomerName,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("subtotal_minor")] long SubtotalMinor,
    [property: JsonPropertyName("discount_minor")] long DiscountMinor,
    [property: JsonPropertyName("tax_minor")] long TaxMinor,
    [property: JsonPropertyName("shipping_minor")] long ShippingMinor,
    [property: JsonPropertyName("total_minor")] long TotalMinor,
    [property: JsonPropertyName("created_at_ms")] long CreatedAtMs,
    [property: JsonPropertyName("lines")] List<SalesOrderDetailLineDto> Lines);

public sealed record BackupReportDto(
    [property: JsonPropertyName("path")] string Path,
    [property: JsonPropertyName("size_bytes")] ulong SizeBytes,
    [property: JsonPropertyName("sha256")] string Sha256);

public sealed record ReportsSummaryDto(
    [property: JsonPropertyName("total_sales_orders")] long TotalSalesOrders,
    [property: JsonPropertyName("total_invoiced_minor")] long TotalInvoicedMinor,
    [property: JsonPropertyName("total_collected_minor")] long TotalCollectedMinor,
    [property: JsonPropertyName("total_due_minor")] long TotalDueMinor,
    [property: JsonPropertyName("total_purchase_orders")] long TotalPurchaseOrders,
    [property: JsonPropertyName("total_purchase_spend_minor")] long TotalPurchaseSpendMinor,
    [property: JsonPropertyName("total_returns_count")] long TotalReturnsCount,
    [property: JsonPropertyName("total_refunded_minor")] long TotalRefundedMinor,
    [property: JsonPropertyName("active_products")] long ActiveProducts,
    [property: JsonPropertyName("low_stock_products")] long LowStockProducts,
    [property: JsonPropertyName("out_of_stock_products")] long OutOfStockProducts)
{
    public string InvoicedDisplay => ActiveCurrencyContext.FormatMinor(TotalInvoicedMinor);
    public string CollectedDisplay => ActiveCurrencyContext.FormatMinor(TotalCollectedMinor);
    public string DueDisplay => ActiveCurrencyContext.FormatMinor(TotalDueMinor);
    public string SpendDisplay => ActiveCurrencyContext.FormatMinor(TotalPurchaseSpendMinor);
    public string RefundedDisplay => ActiveCurrencyContext.FormatMinor(TotalRefundedMinor);
}
