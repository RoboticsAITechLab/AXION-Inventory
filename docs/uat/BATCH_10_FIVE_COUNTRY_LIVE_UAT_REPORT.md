# AXION Inventory — Batch 10: 5-Country Live UI UAT Report

- **Branch:** `feat/batch10-five-country-live-uat` (branched from `main @ 671f715`)
- **MCP Server:** `axion-ui-automation` (`bin\Release-v3\AXION.Automation.Mcp.exe`)
- **Isolated Test Data Dir:** `C:\Users\Matrics\AppData\Local\Temp\axion-mcp-data\session-376920d4`
- **Database Verified:** `axion.db` (4,096 B, valid SQLite header), WAL (1,895,232 B), SHM (32,768 B); default `C:\Users\Matrics\AppData\Local\AXION` **untouched (`IsIsolated: true`)**.
- **Application Source Code Modified:** **NONE** (strict UAT-only branch).
- **Frozen Barcode Branch:** `feat/barcode-scanner-engine @ 8523509` — **untouched**.

---

## 1. Country-Wise Live UI & Backend Matrix

| Country | Settings Regime & Template (Live UI) | Tax Math & DB Engine (Automated + Real FFI) | Sales/Purchases Multi-Component UI | Overall Status |
|---|---|---|---|---|
| **India (INR / GST)** | Template `IN: CGST 0% + SGST 0%` verified live | **PASS** (`india_cgst_sgst_inclusive_sums_exact`, `GlobalTaxOracleTests` FFI `10001` odd gross) | **FAIL (`DEF-010`)** — flat `Tax %` input only | **PARTIAL / DEFECT FOUND** |
| **USA (USD / Sales Tax)** | **`US — United States`, `Sales Tax (SALES_TAX)`, `EIN`, `State`, `ZIP Code`, `+1`** verified live | **PASS** (`us_multicomponent_sales_tax_exclusive`, `GlobalTaxOracleTests` FFI TX `8.25%`) | **FAIL (`DEF-010`)** — flat `Tax %` input only | **PARTIAL / DEFECT FOUND** |
| **Canada (CAD / GST+PST)** | Template `CA: GST 0% + PST 0%` verified live | **PASS** (`universal_tax_engine_tests` GST 5% + PST 7%, `CA`+`USD` override) | **FAIL (`DEF-010`)** — flat `Tax %` input only | **PARTIAL / DEFECT FOUND** |
| **UK (GBP / VAT)** | Registry & currency formatting verified | **PASS** (`uk_gbp_vat_standard_reduced_zero_inclusive_and_exclusive`, `GlobalTaxOracleTests` FFI 20% `£1234.56`) | **FAIL (`DEF-010`)** — flat `Tax %` input only | **PARTIAL / DEFECT FOUND** |
| **Germany (EUR / VAT)** | Template `EU: VAT 0% (Inclusive)` verified live | **PASS** (`eu_vat_inclusive_zero_rounding_drift`, `GlobalTaxOracleTests` FFI €119.00 incl., `purchase_returns` inherits `EUR`) | **FAIL (`DEF-010`)** — flat `Tax %` input only | **PARTIAL / DEFECT FOUND** |

---

## 2. Live UI Module Verification (Screenshots Captured)

| Screen | Status | Key Evidence |
|---|---|---|
| **Database Isolation (`data_verify_isolation`)** | **PASS** | `IsIsolated: true`; default DB timestamp unchanged (`2026-12-28T14:12:03.3678337Z`) |
| **Settings (`Nav_Settings`)** | **PASS (with `DEF-009`)** | `Country`, `Currency`, `Tax ID Type`, `Tax Regime`, and `Tax Profile Templates` load live from `axion_core.dll` |
| **Customers (`Nav_Customers`)** | **PASS** | Neutral **`Tax ID`** label (zero `GSTIN`), `$0.00` receivables, persistent labels, 6 tabs clean |
| **Sales (`Nav_Sales`)** | **PASS (with `DEF-010`)** | `$0.00` across all 9 KPIs, zero `₹`/`INR`/`GST` hardcoding, crisp 5-tab layout |
| **Purchases (`Nav_Purchases`)** | **PASS (with `DEF-010`)** | `$0.00` KPIs, persistent labels, zero `₹`/`INR`/`GST`; **only flat `Tax %` field exposed** |
| **Accounting (`Nav_Accounting`)** | **PASS** | Neutral **`Tax & PDF Reports`**, **`Load Tax Summary`**, **`Tax PDF`**, **`OUTPUT TAX (2100)`**, **`INPUT TAX CREDIT (1400)`** |

---

## 3. Defects Discovered (Require Separate Fix Branch)

### **`DEF-010` — P1 (High): No Multi-Component `Tax Profile` Selector in Sales & Purchases UI**
- **Affected Modules:** `PurchasesView.xaml` (and `SalesView.xaml`)
- **Reproduction:** Open `Purchases → Purchase Orders` (or `Sales → Sales Orders`).
- **Expected:** Users can select a configured multi-component `Tax Profile` (e.g., `IN CGST+SGST`, `US State+Local`, `CA GST+PST`, `EU VAT Inclusive`) with automatic component breakdown snapshots stored in `tax_breakdown_lines`.
- **Actual:** Creation bar exposes only a single flat `Tax %` textbox (`0`).
- **Proposed Fix Branch:** `fix/batch10-tax-profile-ui-and-timezone` (wire optional `TaxProfile` ComboBox in Sales & Purchases + call `snapshot_tax_breakdown_for_line` on save).

### **`DEF-009` — P2 (Medium): `Timezone (IANA)` Editable `ComboBox` Renders Visually Blank When Set to `UTC`**
- **Affected Module:** `SettingsView.xaml` → `Business Profile` (`Settings_TimezoneCombo`)
- **Reproduction:** Launch fresh isolated AXION → click `Nav_Settings` → observe `Timezone (IANA)` control.
- **Expected:** Displays `UTC` visibly inside the input box.
- **Actual:** Visual screenshot renders blank even though UIA3 `read_element_text` returns `"UTC"`.
- **Proposed Fix Branch:** `fix/batch10-tax-profile-ui-and-timezone` (check `PART_EditableTextBox` / style template & binding update order).

### **`DEF-011` — P3 (Low): MCP Cold-Call `diagnostics_health_check` & Multi-Monitor Window Placement**
- First call to `diagnostics_health_check` threw a transient invocation error before succeeding on subsequent calls.
- Initial `launch_axion` placed `Nav_Settings` at `{x: -331, y: 1624}` until `focus_axion_window` moved it into view.

---

## 4. Merge Recommendation
**DO NOT merge `feat/batch10-five-country-live-uat` into `main` as a feature branch — it is a UAT evidence branch.**  
Approve creating **`fix/batch10-tax-profile-ui-and-timezone`** to resolve **`DEF-009`** and **`DEF-010`**, then re-run live 5-country Sales → PDF → GL → Return UAT.
