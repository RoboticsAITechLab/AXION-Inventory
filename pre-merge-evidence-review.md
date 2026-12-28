# AXION — Pre-Merge Independent Evidence Review

- **Branch:** `feat/global-tax-engine-internationalization`
- **Commit:** `f28c109`
- **Mode:** READ-ONLY (no source changes, no commits, no merges, no installers)

## Final Decision
**INSUFFICIENT EVIDENCE**

## Honest Check-by-Check Audit

| # | Check | Status | Exact Evidence |
|---|---|---|---|
| 1 | `GlobalTaxOracleTests` exist and execute (13 test cases) | **PASS** | `tests/desktop/Axion.Desktop.Tests/GlobalTaxOracleTests.cs` — 8 exclusive `[InlineData]` + 4 inclusive `[InlineData]` + 1 timezone test = **13/13 executed** inside `Axion.Desktop.Tests` (27/27 total passed). |
| 2 | `GlobalTaxOracleTests` test production code (not self-contained oracle) | **FAIL** | **Honest finding:** `ExclusiveTax_Oracle_Matches_Expected_Bankers_Rounding` and `InclusiveTax_Oracle_Conserves_Gross_Total` only compare hardcoded expected integers against local `OracleExclusiveTax` / `OracleInclusiveSplit` helpers — they do **not** call `axion_core.dll` via FFI. Only `Timezone_Utc_Applies_And_Never_Becomes_Blank` calls production `ActiveCurrencyContext.Apply`. |
| 3 | Non-zero tax calculations for India, USA, Canada, UK, Germany | **PASS (Automated Rust)** | `core/crates/axion-domain/src/tax_engine.rs` (5 unit tests) + `core/crates/axion-storage/tests/universal_tax_engine_tests.rs` (2 integration tests): US TX 6.25% + Austin 2.00% = $8.25 on $100.00; EU DE 19% inclusive on €119.00 = €100.00 base + €19.00 tax; CA GST 5% + PST 7% = CA$24.00 on CA$200.00; IN CGST 9% + SGST 9% inclusive on ₹100.01 sums exact. **UK (GBP)** is covered by country registry/currency tests only, not a dedicated non-zero VAT calculation test. |
| 4 | End-to-end consistency (Rust → FFI → SQLite → Invoice → PDF → Accounting) | **NOT VERIFIED** | Individual layers pass automated tests (`universal_tax_engine_tests`, `batch08_1_integration_e2e_tests`, `FinancialPdfTests`), but no single live UI E2E run executed all 5 countries through Sales Invoice → PDF → Accounting GL reconciliation in one pass. |
| 5 | Inclusive/exclusive, multi-component, rounding, exempt, 0/2/3-decimal currencies | **PASS (Rust)** | `axion-domain::tax_engine::tests` (`eu_vat_inclusive_zero_rounding_drift`, `india_cgst_sgst_inclusive_sums_exact`, `exempt_and_zero_three_decimal_currencies`, `rejects_invalid_rates_and_negative_amounts`) + `GlobalConfigTests.cs`. |
| 6 | Historical invoice snapshot immutability | **PASS (Automated)** | `global_country_config_tests::changing_country_and_currency_preserves_historical_invoices` — USD invoice total & currency unchanged after switching to `IN`/`INR`. |
| 7 | Purchase, receiving, purchase return, sales return workflows | **PASS (Automated)** | `part3_purchase_tests`, `commerce_tests`, `fifo_valuation_tests`, `hardening_tests`, `purchase_return_inherits_parent_po_currency_not_hardcoded_inr` (`EUR` preserved). Live UI click-through: **NOT VERIFIED**. |
| 8 | Database migration compatibility (v1–v18), FKs, fresh install | **PASS** | `database_tests.rs` (7/7), `PRAGMA integrity_check = ok`, `pragma_foreign_key_check = 0`, live fresh DB via MCP 2.0 (`ValidSqliteHeader: true`). |
| 9 | DEF-001 through DEF-008 verification | **PASS** | All 8 defects verified against source and live MCP 2.0 screenshots/outputs (`data_verify_isolation`, `Nav_Settings`, `Nav_Accounting`, `Settings_TimezoneCombo = "UTC"`). |
| 10 | Hardcoded INR/₹/GST/timezone/float scan | **PASS (Known Residuals)** | No floating-point money math; `purchase_returns` `'INR'` fixed. Remaining `INR`/`₹` references are in unit tests and doc comments only. `accounting_integration.rs` `basis_note` and `AccountingView.xaml` labels neutralized in `cea0f31`. |
