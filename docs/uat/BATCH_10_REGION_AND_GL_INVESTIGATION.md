# AXION — Post Batch 10 Findings Investigation

- **Branch:** `investigate/batch10-region-gl-posting`
- **Base commit:** `98edd09` (`fix/batch10-complete-defect-closure`)
- **Mode:** Investigation only — **no application source code, schemas, tax calculations, or accounting workflows modified**
- **Safety:** `main` (`671f715`), `fix/batch10-complete-defect-closure` (`98edd09`), and frozen `feat/barcode-scanner-engine` (`8523509`) untouched; production database untouched.

---

## Finding 1 — Tax Region Mapping (`EU` vs `GB` / `DE`)

### Root Cause
`tax_profiles.region_code` is a **legacy coarse regional bucket**, not an ISO 3166-1 alpha-2 country code.

- `core/crates/axion-storage/src/config.rs:554-558` enforces a closed 5-value whitelist:
  ```rust
  if !matches!(region.as_str(), "US" | "CA" | "EU" | "IN" | "CUSTOM") {
      return Err(StorageError::Conflict(format!("unsupported tax region: {region}")));
  }
  ```
- `desktop/Axion.Desktop/ViewModels/SettingsViewModel.cs:39` mirrors the same hardcoded array:
  ```csharp
  public string[] TaxRegions { get; } = ["US", "CA", "EU", "IN", "CUSTOM"];
  ```
- `desktop/Axion.Desktop/Views/SettingsView.xaml:220` binds directly to `TaxRegions` (`ToolTip="Region: US, CA, EU, IN, CUSTOM"`).
- Meanwhile, `core/crates/axion-storage/src/country_registry.rs` (added in Global Tax Engine Phase 2) defines **33 countries** by ISO 3166-1 alpha-2 code (`GB`, `DE`, `US`, `CA`, `IN`, etc.) with distinct `tax_regime_code` metadata (`VAT`, `SALES_TAX`, `GST_HST_PST`, `GST`, `CUSTOM`).

### Impact & Severity
- **Severity:** **P2 (Medium — Country Identity & VAT Rule Ambiguity)**
- `GB` (United Kingdom, non-EU) and `DE` (Germany, EU) cannot be stored distinctly in `tax_profiles.region_code`; both must be stored under `EU` or `CUSTOM`, relying on `tax_components.jurisdiction` to distinguish them.
- Country-filtered tax profile selectors cannot reliably match `business_profiles.country_code` (`GB`/`DE`) directly against `tax_profiles.region_code` (`EU`).

### Recommended Architecture (Requires Approval Before Implementing)
1. Add nullable `country_code TEXT` (ISO 3166-1 alpha-2) to `tax_profiles` (or accept any valid ISO alpha-2 code from `country_registry::find_country` alongside legacy `EU`/`CUSTOM` for backward compatibility).
2. Keep `region_code` for backward compatibility with existing profiles and migrations; populate `country_code` on all newly created profiles.
3. Update `SettingsViewModel` / `SettingsView` to select `Country` from `country_registry` and show `tax_regime_code` metadata rather than conflating region with country.
4. Keep `tax_components.jurisdiction` for sub-national rules (e.g. `TX`, `BC`, `CA-ON`).

### Regression Test Plan
- Create profiles with `country_code` = `IN`, `US`, `CA`, `GB`, `DE` and verify persistence without forcing `GB`/`DE` into `EU`.
- Verify legacy profiles with `region_code = "EU"` still load, preview, and snapshot unchanged.
- Verify `SalesView` and `PurchasesView` filter/prioritize profiles matching the active business `country_code`.

---

## Finding 2 — Automatic GL Posting (`journal_entries = 0` on `IssueSalesInvoiceAsync`)

### Root Cause
The General Ledger posting engine is **fully implemented, balanced, and idempotent**, but **neither `issue_sales_invoice` nor `create_purchase_invoice` (nor their C# ViewModels) automatically invokes it**.

- `core/crates/axion-storage/src/commerce.rs:1369` (`issue_sales_invoice`) inserts `sales_invoices` and `sales_invoice_items` snapshots only. It never calls `post_sales_invoice_to_gl`.
- `core/crates/axion-storage/src/accounting_integration.rs:108` (`post_sales_invoice_to_gl`) and `:257` (`post_purchase_invoice_to_gl`) are exposed as standalone FFI commands (`core/crates/axion-ffi/src/accounting_integration.rs:67`) and C# service methods (`AccountingService.cs:180-184`).
- Zero callers of `PostSalesInvoiceToGlAsync` / `PostPurchaseInvoiceToGlAsync` exist in any WPF ViewModel (`SalesViewModel`, `PurchasesViewModel`, `AccountingViewModel`).
- Existing test `core/crates/axion-storage/tests/batch08_1_integration_e2e_tests.rs:88,130` explicitly calls `post_sales_invoice_to_gl` and `post_purchase_invoice_to_gl` separately after invoice creation.

### Classification
**Missing automatic orchestration / wiring gap (P2 — Workflow Completeness)** — **NOT** a broken GL calculation or journal persistence bug.

### Controlled Isolated-Database Reproduction Evidence
Database: `C:\Users\Matrics\AppData\Local\Temp\axion-gl-investigation\axion.db` (fresh isolated DB, `USD` default currency, `16` seeded accounts):

| Step | Action | Result |
|---|---|---|
| 1 | `CreateSalesOrderAsync` (`1 × $100.00 + 18% tax`) | `SO-00001`, `total=11800` |
| 2 | `IssueSalesInvoiceAsync` | `INV-00001`, `id=01a2bd7c-6834-73f7-89bd-222d27c480e2`, `total=11800` |
| 3 | `ListJournalEntriesAsync` immediately after issue | **`0` entries** (reproduced!) |
| 4 | `ListAccountsAsync` | `16` seeded system accounts |
| 5–6 | `PostSalesInvoiceToGlAsync(sinv.Id)` | `JE-00001`, `status=POSTED`, `total=11800` |
| 7 | `journal_lines` balance & mapping check | Dr `1200 Accounts Receivable` `11800` / Cr `4000 Sales Revenue` `10000` / Cr `2100 Output Tax Payable` `1800` (Balanced: `11800 == 11800`) |
| 8 | Repeat `PostSalesInvoiceToGlAsync(sinv.Id)` | **Idempotent (`True`)** — same ID `01a2bd7c-683b-7127-af73-f0de935b3d9d`, key `auto-sinv-01a2bd7c-6834-73f7-89bd-222d27c480e2` |
| 9a | `CreatePurchaseInvoiceAsync` (`$59.00` incl. `$9.00` tax) | `journal_entries` remained **`1`** (no auto-post on create) |
| 9b | `PostPurchaseInvoiceToGlAsync(pinv.Id)` (×2) | `JE-00002`, `POSTED`, **Idempotent (`True`)**: Dr `1300 Inventory Asset` `5000` + Dr `1400 Input Tax Receivable` `900` / Cr `2000 Accounts Payable` `5900` (Balanced: `5900 == 5900`) |

### Proposed Fix Options (Requires Approval Before Implementing)
- **Option A (Recommended — Atomic backend auto-post with opt-out config):** Trigger `post_sales_invoice_to_gl` / `post_purchase_invoice_to_gl` automatically when issuing sales invoices or creating purchase invoices (or add a business setting `auto_post_gl` defaulting to `true`), keeping explicit posting commands for backfill/manual retry.
- **Option B (Explicit UI trigger):** Add `"Post to GL"` buttons in `Sales Invoices` and `Supplier Invoices` views calling the existing `AccountingService.PostSalesInvoiceToGlAsync` / `PostPurchaseInvoiceToGlAsync` methods without changing invoice issuance transactions.

### Regression Test Plan
- Issue a Sales Invoice → verify `journal_entries` has 1 balanced `POSTED` entry (`1200` / `4000` / `2100`) and repeat posting is idempotent.
- Create a Purchase Invoice → verify `journal_entries` has 1 balanced `POSTED` entry (`1300` / `1400` / `2000`) and repeat posting is idempotent.
- Verify locked accounting period behavior and cancelled/void invoice rejection remain intact.
- Verify `get_gst_summary` reconciliation matches invoice snapshots vs GL tax accounts exactly.
