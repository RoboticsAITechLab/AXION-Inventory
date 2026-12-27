using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services;

public sealed record SalesProductReportDto(
    [property: JsonPropertyName("sku")] string Sku,
    [property: JsonPropertyName("product_name")] string ProductName,
    [property: JsonPropertyName("qty_sold_scaled")] long QtySoldScaled,
    [property: JsonPropertyName("revenue_minor")] long RevenueMinor,
    [property: JsonPropertyName("tax_minor")] long TaxMinor,
    [property: JsonPropertyName("invoice_count")] long InvoiceCount)
{
    public string QtyDisplay => (QtySoldScaled / 10_000m).ToString("0.####", CultureInfo.InvariantCulture);
    public string RevenueDisplay => ActiveCurrencyContext.FormatMinor(RevenueMinor);
    public string TaxDisplay => ActiveCurrencyContext.FormatMinor(TaxMinor);
}

public sealed record SalesCustomerReportDto(
    [property: JsonPropertyName("customer_name")] string CustomerName,
    [property: JsonPropertyName("invoice_count")] long InvoiceCount,
    [property: JsonPropertyName("total_invoiced_minor")] long TotalInvoicedMinor,
    [property: JsonPropertyName("total_paid_minor")] long TotalPaidMinor,
    [property: JsonPropertyName("outstanding_minor")] long OutstandingMinor)
{
    public string InvoicedDisplay => ActiveCurrencyContext.FormatMinor(TotalInvoicedMinor);
    public string PaidDisplay => ActiveCurrencyContext.FormatMinor(TotalPaidMinor);
    public string OutstandingDisplay => ActiveCurrencyContext.FormatMinor(OutstandingMinor);
}

public sealed record PaymentMethodBreakdownDto(
    [property: JsonPropertyName("method")] string Method,
    [property: JsonPropertyName("payment_count")] long PaymentCount,
    [property: JsonPropertyName("total_minor")] long TotalMinor)
{
    public string TotalDisplay => ActiveCurrencyContext.FormatMinor(TotalMinor);
}

public sealed record EnterpriseSalesInsightsDto(
    [property: JsonPropertyName("gross_sales_minor")] long GrossSalesMinor,
    [property: JsonPropertyName("total_discount_minor")] long TotalDiscountMinor,
    [property: JsonPropertyName("total_tax_minor")] long TotalTaxMinor,
    [property: JsonPropertyName("total_shipping_minor")] long TotalShippingMinor,
    [property: JsonPropertyName("total_invoiced_minor")] long TotalInvoicedMinor,
    [property: JsonPropertyName("total_refunded_minor")] long TotalRefundedMinor,
    [property: JsonPropertyName("net_sales_minor")] long NetSalesMinor,
    [property: JsonPropertyName("invoice_count")] long InvoiceCount,
    [property: JsonPropertyName("average_order_value_minor")] long AverageOrderValueMinor,
    [property: JsonPropertyName("top_products")] IReadOnlyList<SalesProductReportDto> TopProducts,
    [property: JsonPropertyName("top_customers")] IReadOnlyList<SalesCustomerReportDto> TopCustomers,
    [property: JsonPropertyName("payment_methods")] IReadOnlyList<PaymentMethodBreakdownDto> PaymentMethods)
{
    public string GrossSalesDisplay => ActiveCurrencyContext.FormatMinor(GrossSalesMinor);
    public string TotalDiscountDisplay => ActiveCurrencyContext.FormatMinor(TotalDiscountMinor);
    public string TotalTaxDisplay => ActiveCurrencyContext.FormatMinor(TotalTaxMinor);
    public string TotalInvoicedDisplay => ActiveCurrencyContext.FormatMinor(TotalInvoicedMinor);
    public string TotalRefundedDisplay => ActiveCurrencyContext.FormatMinor(TotalRefundedMinor);
    public string NetSalesDisplay => ActiveCurrencyContext.FormatMinor(NetSalesMinor);
    public string AovDisplay => ActiveCurrencyContext.FormatMinor(AverageOrderValueMinor);
}
