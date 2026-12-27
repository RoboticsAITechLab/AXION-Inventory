using System.Text.Json.Serialization;

namespace Axion.Services;

public sealed record CustomerDashboardDto(
    [property: JsonPropertyName("total_customers")] long TotalCustomers,
    [property: JsonPropertyName("active_customers")] long ActiveCustomers,
    [property: JsonPropertyName("archived_customers")] long ArchivedCustomers,
    [property: JsonPropertyName("customers_with_balance")] long CustomersWithBalance,
    [property: JsonPropertyName("total_receivables_minor")] long TotalReceivablesMinor,
    [property: JsonPropertyName("open_activities")] long OpenActivities,
    [property: JsonPropertyName("overdue_activities")] long OverdueActivities,
    [property: JsonPropertyName("group_count")] long GroupCount)
{
    public string FormattedReceivables => ActiveCurrencyContext.FormatMinor(TotalReceivablesMinor);
}

public sealed record CustomerGroupDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("description")] string? Description,
    [property: JsonPropertyName("default_discount_bps")] long DefaultDiscountBps,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("member_count")] long MemberCount)
{
    public string DiscountDisplay => $"{DefaultDiscountBps / 100.0m:0.##}%";
    public string StatusDisplay => IsActive ? "Active" : "Inactive";
    public string Label => $"{Name} ({DiscountDisplay})";
}

public sealed record CustomerProfileDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("customer_code")] string? CustomerCode,
    [property: JsonPropertyName("customer_type")] string CustomerType,
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("phone")] string? Phone,
    [property: JsonPropertyName("email")] string? Email,
    [property: JsonPropertyName("tax_identifier")] string? TaxIdentifier,
    [property: JsonPropertyName("credit_limit_minor")] long CreditLimitMinor,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("is_archived")] bool IsArchived,
    [property: JsonPropertyName("group_id")] string? GroupId,
    [property: JsonPropertyName("group_name")] string? GroupName,
    [property: JsonPropertyName("company_name")] string? CompanyName,
    [property: JsonPropertyName("contact_person")] string? ContactPerson,
    [property: JsonPropertyName("billing_address")] string? BillingAddress,
    [property: JsonPropertyName("shipping_address")] string? ShippingAddress,
    [property: JsonPropertyName("payment_terms_days")] long PaymentTermsDays,
    [property: JsonPropertyName("preferred_currency")] string? PreferredCurrency,
    [property: JsonPropertyName("default_discount_bps")] long DefaultDiscountBps,
    [property: JsonPropertyName("notes")] string? Notes,
    [property: JsonPropertyName("outstanding_minor")] long OutstandingMinor);

public sealed record CustomerTransactionDto(
    [property: JsonPropertyName("doc_type")] string DocType,
    [property: JsonPropertyName("doc_id")] string DocId,
    [property: JsonPropertyName("doc_number")] string DocNumber,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("amount_minor")] long AmountMinor,
    [property: JsonPropertyName("timestamp_ms")] long TimestampMs)
{
    public string FormattedAmount => $"{CurrencyCode} {AmountMinor / 100.0m:F2}";
    public string DateDisplay => DateTimeOffset.FromUnixTimeMilliseconds(TimestampMs).ToLocalTime().ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record CustomerReceivableDto(
    [property: JsonPropertyName("customer_id")] string CustomerId,
    [property: JsonPropertyName("customer_code")] string? CustomerCode,
    [property: JsonPropertyName("customer_name")] string CustomerName,
    [property: JsonPropertyName("group_name")] string? GroupName,
    [property: JsonPropertyName("invoice_count")] long InvoiceCount,
    [property: JsonPropertyName("total_invoiced_minor")] long TotalInvoicedMinor,
    [property: JsonPropertyName("total_paid_minor")] long TotalPaidMinor,
    [property: JsonPropertyName("outstanding_minor")] long OutstandingMinor,
    [property: JsonPropertyName("credit_limit_minor")] long CreditLimitMinor,
    [property: JsonPropertyName("available_credit_minor")] long AvailableCreditMinor,
    [property: JsonPropertyName("utilization_bps")] long UtilizationBps,
    [property: JsonPropertyName("credit_status")] string CreditStatus)
{
    public string CodeDisplay => string.IsNullOrWhiteSpace(CustomerCode) ? "—" : CustomerCode;
    public string GroupDisplay => string.IsNullOrWhiteSpace(GroupName) ? "—" : GroupName;
    public string FormattedInvoiced => ActiveCurrencyContext.FormatMinor(TotalInvoicedMinor);
    public string FormattedPaid => ActiveCurrencyContext.FormatMinor(TotalPaidMinor);
    public string FormattedOutstanding => ActiveCurrencyContext.FormatMinor(OutstandingMinor);
    public string FormattedLimit => CreditLimitMinor > 0 ? ActiveCurrencyContext.FormatMinor(CreditLimitMinor) : "No Limit";
    public string FormattedAvailable => CreditLimitMinor > 0 ? ActiveCurrencyContext.FormatMinor(AvailableCreditMinor) : "—";
    public string UtilizationDisplay => CreditLimitMinor > 0 ? $"{UtilizationBps / 100.0m:0.#}%" : "—";
}

public sealed record CrmActivityDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("customer_id")] string CustomerId,
    [property: JsonPropertyName("customer_name")] string CustomerName,
    [property: JsonPropertyName("activity_type")] string ActivityType,
    [property: JsonPropertyName("subject")] string Subject,
    [property: JsonPropertyName("description")] string? Description,
    [property: JsonPropertyName("due_date_ms")] long? DueDateMs,
    [property: JsonPropertyName("priority")] string Priority,
    [property: JsonPropertyName("status")] string Status,
    [property: JsonPropertyName("completed_at_ms")] long? CompletedAtMs,
    [property: JsonPropertyName("created_at")] long CreatedAt)
{
    public string DueDisplay => DueDateMs.HasValue
        ? DateTimeOffset.FromUnixTimeMilliseconds(DueDateMs.Value).ToLocalTime().ToString("yyyy-MM-dd", System.Globalization.CultureInfo.CurrentCulture)
        : "—";
    public string CreatedDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).ToLocalTime().ToString("g", System.Globalization.CultureInfo.CurrentCulture);
}

public sealed record CustomerSkuPriceDto(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("customer_id")] string CustomerId,
    [property: JsonPropertyName("customer_name")] string CustomerName,
    [property: JsonPropertyName("product_id")] string ProductId,
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("pricing_type")] string PricingType,
    [property: JsonPropertyName("fixed_price_minor")] long? FixedPriceMinor,
    [property: JsonPropertyName("discount_bps")] long DiscountBps,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("effective_from_ms")] long? EffectiveFromMs,
    [property: JsonPropertyName("effective_to_ms")] long? EffectiveToMs,
    [property: JsonPropertyName("is_active")] bool IsActive,
    [property: JsonPropertyName("updated_at")] long UpdatedAt)
{
    public string ValueDisplay => PricingType == "FIXED_PRICE" && FixedPriceMinor.HasValue
        ? $"{CurrencyCode} {FixedPriceMinor.Value / 100.0m:F2}"
        : $"{DiscountBps / 100.0m:0.##}% off";
    public string StatusDisplay => IsActive ? "Active" : "Inactive";
    public string FromDisplay => EffectiveFromMs.HasValue
        ? DateTimeOffset.FromUnixTimeMilliseconds(EffectiveFromMs.Value).ToLocalTime().ToString("yyyy-MM-dd", System.Globalization.CultureInfo.CurrentCulture)
        : "—";
    public string ToDisplay => EffectiveToMs.HasValue
        ? DateTimeOffset.FromUnixTimeMilliseconds(EffectiveToMs.Value).ToLocalTime().ToString("yyyy-MM-dd", System.Globalization.CultureInfo.CurrentCulture)
        : "—";
}

public sealed record ResolvedCustomerPriceDto(
    [property: JsonPropertyName("unit_price_minor")] long UnitPriceMinor,
    [property: JsonPropertyName("discount_bps")] long DiscountBps,
    [property: JsonPropertyName("currency_code")] string CurrencyCode,
    [property: JsonPropertyName("source")] string Source);
