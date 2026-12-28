# AXION Acceptance Test Report — Batch 10 — 5-Country Live UI UAT (IN, US, CA, UK, DE)

- **Session ID:** `a66a6b5e060c`
- **Started (UTC):** 2026-12-28T16:09:44.6562944+00:00
- **Ended (UTC):** 2026-12-28T16:10:58.8244584+00:00
- **Isolated Data Dir:** `C:\Users\Matrics\AppData\Local\Temp\axion-mcp-data\session-53ec8634`
- **Summary:** 0 passed, 2 failed (2 total)

| # | Step | Status | Details | Screenshot |
|---:|---|---|---|---|
| 1 | DEF-010: Multi-component Tax Profile selector gap in Sales/Purchases UI | **FAIL** | DEF-010 (P1): Purchases/Sales forms expose only a flat Tax % TextBox and do not expose a multi-component Tax Profile selector (CGST+SGST, State+Local, GST+PST, VAT-inclusive). Live screenshot evidence captured in b10-purchases. | `failure-DEF-010Multi-componentTaxProfileselectorgapinSalesPurchasesUI-20261228-161058-356.png` |
| 2 | DEF-009: Timezone ComboBox visual blank render in Settings | **FAIL** | DEF-009 (P2): Settings -> Business Profile -> Timezone (IANA) editable ComboBox renders visually blank when set to UTC in Debug screenshot (b10-settings-start / b10-products), despite UIA3 read_element_text returning 'UTC'. | `failure-DEF-009TimezoneComboBoxvisualblankrenderinSettings-20261228-161058-537.png` |
