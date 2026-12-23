# Phase 5 Engineering Report — Procurement, Suppliers, Sales & Billing

**Date:** 2026-12-20  
**Repository:** `D:\AXION-Inventory`  
**Status:** Core schema, exact integer domain engine, atomic Rust storage transactions, and end-to-end Rust workflow tests implemented. FFI commands, WPF screens, printable invoice documents, and purchase/sales return service helpers remain pending follow-up work.

## 1. Implemented & Tested
- **Migration v4 (`core/crates/axion-storage/migrations/0004_procurement_sales_billing.sql`):**
  - `document_sequences` (concurrency-safe sequential numbering).
  - Extended `suppliers` and `customers` with master-data codes, types, terms, and unique partial code indexes.
  - `purchase_requisitions` / `purchase_requisition_items`
  - `purchase_orders` / `purchase_order_items`
  - `goods_receipts` / `goods_receipt_items` (with idempotency key)
  - `purchase_returns` / `purchase_return_items` (with idempotency key)
  - `purchase_invoices` (PO/GRN 3-way reference, duplicate supplier invoice guard)
  - `sales_orders` / `sales_order_items` (separate `reserved_scaled` — never creates false stock movements)
  - `sales_fulfilments` / `sales_fulfilment_items` (with idempotency key)
  - `sales_invoices` / `sales_invoice_items` (immutability trigger blocking deletion once issued)
  - Idempotency index on existing `payments` table (`idx_payments_idempotency`).
- **Rust Domain (`core/crates/axion-domain/src/commerce.rs`):**
  - Zero-float `i128`-intermediate `calculate_line_totals` & `calculate_document_totals` with explicit `RoundingMode::HalfEven`.
  - `format_document_number(prefix, seq, padding)`.
- **Rust Storage (`core/crates/axion-storage/src/commerce.rs`):**
  - Suppliers: `create_supplier`, `list_suppliers` (live payable balance), `archive_supplier` (blocked if referenced).
  - Customers: `create_customer`, `list_customers` (live receivable balance).
  - Procurement: `create_purchase_order`, `list_purchase_orders`, `receive_po_goods` (partial/full GRN updating existing `stock_movements` / `stock_balances` ledger atomically + idempotent replay).
  - Sales & Billing: `create_sales_order` (reservation without stock movement), `fulfil_sales_order_line` (atomic `SALE` ledger deduction + idempotency), `issue_sales_invoice`, `record_sales_invoice_payment` (partial/full/multi-method + idempotency + overpayment guard).
- **Integration Tests (`core/crates/axion-storage/tests/commerce_tests.rs`):**
  - Full PO → Partial/Full GRN → Idempotent Replay → Stock Ledger → Supplier Archive Protection workflow.
  - Full Customer → SO (reservation ≠ movement) → Fulfilment → Immutable Sales Invoice → Partial/Idempotent/Full Payments workflow.

## 2. Not Yet Implemented (Explicit Remaining Phase 5 Scope)
- FFI command bindings in `axion-ffi` for Phase 5 operations.
- C# `PartyService` / `CommerceService` and WPF screens for Suppliers, Customers, Purchases, Sales, Invoices, and Payments.
- Storage helper functions for Purchase Requisitions, Purchase Returns, Purchase Invoices (3-way match runner), and Sales Returns (restock vs non-restock).
- Printable PO / Sales Invoice document generation and tax component breakdown (CGST/SGST/IGST templates).
- **Phase 6 has NOT started.**
