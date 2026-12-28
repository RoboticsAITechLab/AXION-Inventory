# Pre-Merge Country Workflow Matrix (`f28c109`)

| Country | Tax Regime | Automated Math | DB Snapshot / Config | Live Settings UI | Live Sales→PDF→GL E2E |
|---|---|---|---|---|---|
| **India** | GST (CGST/SGST/IGST) | **PASS** (`india_cgst_sgst_inclusive_sums_exact`) | **PASS** (`global_country_config_tests`) | **PASS** (Template visible) | **NOT VERIFIED** |
| **USA** | Sales Tax (State+Local) | **PASS** (`us_multicomponent_sales_tax_exclusive`) | **PASS** (`universal_tax_engine_tests`) | **PASS** (`US`, `EIN`, `SALES_TAX`) | **NOT VERIFIED** |
| **Canada** | GST / PST / HST | **PASS** (`universal_tax_engine_tests`) | **PASS** (`CA`+`USD` override) | **PASS** (Template visible) | **NOT VERIFIED** |
| **UK** | VAT | **NOT VERIFIED** (no dedicated VAT calc test) | **PASS** (`GB` registry) | **NOT VERIFIED** | **NOT VERIFIED** |
| **Germany** | VAT (Inclusive) | **PASS** (`eu_vat_inclusive_zero_rounding_drift`) | **PASS** (`purchase_returns` `EUR`) | **PASS** (Template visible) | **NOT VERIFIED** |
