# AXION — Final Multi-Invoice Accounting Audit & Fix Report

**Branch:** `feat/batch12-returns-cogs-auto-gl`  
**Previous Code HEAD:** `5ceac60` (report commit `d810859`)  
**Main Baseline:** `2de4845` (untouched)  
**Frozen Barcode Branch:** `feat/barcode-scanner-engine @ 8523509` (untouched)  
**Schema Version:** `v20` (`0001`–`0020`, no new migration required — `original_invoice_id` already exists on `returns` and `purchase_returns`)  
**Production DB:** `C:\Users\Matrics\AppData\Local\AXION\data\axion.db` (`1,306,624` bytes, `2026-12-28 14:12:03 UTC` — **UNTOUCHED**)

---

## 1. Original Root Cause

Both `create_multiline_sales_return` (`commerce_returns.rs`) and `create_purchase_return` (`commerce.rs`) resolved the source invoice using:

```sql
ORDER BY created_at DESC, rowid DESC
LIMIT 1
```

When multiple non-cancelled invoices existed against a single Sales Order or Purchase Order, a return silently attached to the **latest** invoice and could consume the wrong invoice's tax snapshot.

---

## 2. Root-Cause Fix

Eliminated the `ORDER BY created_at DESC, rowid DESC LIMIT 1` fallback completely in both modules:

- **[commerce_returns.rs](file:///d:/AXION-Inventory/core/crates/axion-storage/src/commerce_returns.rs):**
  - Added `create_multiline_sales_return_with_invoice(..., original_invoice_id: Option<EntityId>)`.
  - When `original_invoice_id` is `Some(id)`: validates it exists, is not `CANCELLED`/`VOID`, and belongs to the exact same `so_id` as the fulfilment.
  - When `original_invoice_id` is `None`: queries up to 2 non-cancelled invoices for the `so_id`:
    - `0` → unlinked (`original_invoice_id = NULL`, `tax_minor = 0`).
    - `1` → unambiguous exact match.
    - `≥ 2` → **rejected** with `StorageError::Conflict("Multiple sales invoices exist for this sales order. Specify the exact original_invoice_id to prevent reversing tax from the wrong invoice.")`.
- **[commerce.rs](file:///d:/AXION-Inventory/core/crates/axion-storage/src/commerce.rs):**
  - Added `create_purchase_return_with_invoice(..., original_invoice_id: Option<EntityId>)` with the identical exact validation and ambiguity-rejection rules against `po_id`.
- **[lib.rs](file:///d:/AXION-Inventory/core/crates/axion-storage/src/lib.rs):** Re-exported both `*_with_invoice` functions.
- **[lib.rs (axion-ffi)](file:///d:/AXION-Inventory/core/crates/axion-ffi/src/lib.rs):** Added optional `#[serde(default)] original_invoice_id: Option<String>` to `Command::CreatePurchaseReturn` and `Command::CreateMultilineSalesReturn`.
- **[CommerceService.cs](file:///d:/AXION-Inventory/desktop/Axion.Services/CommerceService.cs):** Added optional `string? originalInvoiceId = null` to `CreatePurchaseReturnAsync` and `CreateMultilineSalesReturnAsync`.
- **[CommerceViewModels.cs](file:///d:/AXION-Inventory/desktop/Axion.Desktop/ViewModels/CommerceViewModels.cs):** Added `EligiblePurchaseReturnInvoices` / `SelectedPurchaseReturnInvoiceId` and `EligibleSalesReturnInvoices` / `SelectedSalesReturnInvoiceId` (excludes `CANCELLED`/`VOID`; auto-selects **only** when `Count == 1`, leaves unselected when multiple exist).
- **[PurchasesView.xaml](file:///d:/AXION-Inventory/desktop/Axion.Desktop/Views/PurchasesView.xaml) & [SalesView.xaml](file:///d:/AXION-Inventory/desktop/Axion.Desktop/Views/SalesView.xaml):** Added `Purchases_ReturnInvoiceCombo` and `Sales_ReturnInvoiceCombo` (`Original Invoice` selector).

---

## 3. Automated Test Evidence

Added `multi_invoice_per_order_rejects_ambiguous_and_links_exact_source_invoice` in [batch12_return_tax_accounting_tests.rs](file:///d:/AXION-Inventory/core/crates/axion-storage/tests/batch12_return_tax_accounting_tests.rs):

- **Scenario A (Multiple Sales Invoices on ONE SO):**
  - Invoice A (`$100.00` net + `$18.00` tax = `$118.00`) & Invoice B (`$50.00` net + `$9.00` tax = `$59.00`).
  - Return without `original_invoice_id` → **REJECTED** (`"Multiple sales invoices"`).
  - Return with unrelated `original_invoice_id` → **REJECTED**.
  - Return against Invoice A → links ONLY to Invoice A (`tax_minor = 900`).
  - Return against Invoice B → links ONLY to Invoice B (`tax_minor = 900`).
  - Cross-invoice tax consumption check: `SUM(tax_minor)` for Invoice A = `900`, for Invoice B = `900`.
- **Scenario B (Multiple Purchase Invoices on ONE PO):**
  - Invoice A (`$100.00` net + `$18.00` input tax = `$118.00`) & Invoice B (`$50.00` net + `$9.00` input tax = `$59.00`).
  - Return without `original_invoice_id` → **REJECTED** (`"Multiple purchase invoices"`).
  - Return with unrelated `original_invoice_id` → **REJECTED**.
  - Return against Invoice A → links ONLY to Invoice A (`tax_minor = 900`).
  - Return against Invoice B → links ONLY to Invoice B (`tax_minor = 900`).

---

## 4. Full Verification Results

| Gate | Result |
| --- | --- |
| Sales multi-invoice association | **PASS** |
| Purchase multi-invoice association | **PASS** |
| WPF invoice-picker dropdown (`Purchases_ReturnInvoiceCombo`, `Sales_ReturnInvoiceCombo`) | **PASS** (verified live in Release WPF via MCP `Release-v4`: both enabled `ComboBox` controls found, selectable, and propagate `original_invoice_id` through FFI) |
| Live WPF multi-invoice Sales Return (`SO-00001` → `INV-00001` & `INV-00002`) | **PASS** — explicitly selected **`INV-00001`** (`01A2C83F1BA77332803D748DB41032A7`) in `Sales_ReturnInvoiceCombo` → **`SRET-00001`** persisted **`original_invoice_id = 01A2C83F1BA77332803D748DB41032A7`** (NOT latest `INV-00002` `01A2C83F219C733588DDCA6B7FFB2F76`!). 6/6 GL journals `POSTED`; TB **`55000 == 55000`**; `integrity_check = ok`; `foreign_key_check = []`. |
| Live WPF multi-invoice Purchase Return guard (`PO-00001` → `GRN-00001`, `PINV-00001`/`PINV-00002` unlinked) | **PASS (Guard)** / **NOT TESTED (PO-linked UI creation)** — `Supplier Invoices (3-Way Match)` creates unlinked invoices (`po_id = NULL`), and backend strictly rejected associating unlinked `PINV-00001` with `GRN-00001`. PO-linked multi-invoice association is verified in Rust (`batch12_return_tax_accounting_tests`). |
| Migration verification (`v20` fresh + `v19 → v20` upgrade) | **PASS** |
| Rust validation (`validate-rust.ps1`) | **PASS** (0 warnings; `batch12_return_tax_accounting_tests` 4/4 PASS) |
| Release FFI (`cargo build --release -p axion-ffi`) | **PASS** |
| .NET Debug (`Axion.Inventory.slnx`) | **PASS** (0 Warnings, 0 Errors) |
| .NET Release (`Axion.Inventory.slnx`) | **PASS** (0 Warnings, 0 Errors) |
| Desktop tests (`Axion.Desktop.Tests`, real `axion_core.dll`) | **21/21 PASS** |
| MCP tests (`AXION.Automation.Mcp.Tests`) | **15/15 PASS** (known transitive `NU1904` on `System.Drawing.Common 5.0.2`) |
| SQLite integrity & foreign keys | **PASS** |
| Production DB safety | **PASS** (untouched: `1,306,624` bytes, `2026-12-28 14:12:03 UTC`) |

---

## 5. Final Verdict

- **Final accounting risk:** **CLOSED** (no silent latest-invoice fallback remains anywhere in return tax association; ambiguous returns fail safely instead of corrupting another invoice's tax snapshot).
- **Merge recommendation:** **READY FOR MERGE REVIEW** (do NOT merge without explicit owner approval).
