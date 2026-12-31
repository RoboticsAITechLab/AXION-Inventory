# AXION Inventory — Module Completion Matrix

Updated to reflect schema **v20** (`0001`–`0020`), Global Tax Engine, Batch 10 (Country Identity & Auto-GL for Invoices), Batch 11 (Payment & Settlement Auto-GL Orchestration), Batch 12 (Returns & FIFO COGS Auto-GL, Return Tax Accounting v20, Multi-Invoice `original_invoice_id`, `DEF-015`/`DEF-016` fixes), and Batch 13 (SO/PO-scoped Return Invoice Filtering & Inline Return GL Status Banners).

| Module | UI | Backend | Database | Integration | Tests | Notes | Priority | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dashboard | Complete | Complete | Live SQLite | Wired | Verified | Live KPIs, alerts & movements | High | A — Complete |
| Product Management | Complete | Complete | v1–v2, v16 | Wired | `catalog_tests` + live WPF (`ProductForm_*`) | Leading-zero barcodes, HSN/SAC codes, full `ProductFormDialog` AutomationIds | High | A — Complete |
| Inventory Management | Complete | Complete | v1, v3, v10 | Wired | `inventory_tests`, `fifo_valuation_tests`, `batch12_returns_cogs_gl_tests` | Immutable ledger, FIFO valuation, COGS GL & reconciliation | High | A — Complete |
| Warehouse Management | Complete | Complete | v8, v11 | Wired | `operations_tests`, `hardening_tests` | Multi-warehouse + FIFO transfers | High | A — Complete |
| Supplier Management | Complete | Complete | v1, v4, v12 | Wired | `part3_purchase_tests` | Extended profiles, catalogue, archive protection | High | A — Complete |
| Customer Management | Complete | Complete | v1, v4, v14, v15 | Wired | `batch07_crm_e2e_tests`, `batch07_pricing_e2e_tests` | CRM, groups, credit limits, SKU pricing matrix | High | A — Complete |
| Purchase Management | Complete | Complete | v4, v12, v13 | Wired | `batch06_e2e_tests`, `Batch11PaymentAutoGlTests`, `Batch12ReturnsCogsAutoGlTests` | PO, Req, GRN, Return, 3-way match, Invoice, Payment & Return Auto-GL | High | A — Complete |
| Sales Management | Complete | Complete | v4, v18 | Wired | `part4_sales_tests`, `Batch11PaymentAutoGlTests`, `Batch12ReturnsCogsAutoGlTests` | SO, Fulfilment (FIFO COGS GL), Invoice snapshot, Multi-component Tax, Returns GL, Payment Auto-GL | High | A — Complete |
| Stock Verification | Complete | Complete | v8 | Wired | `operations_tests` | Physical counts → immutable ledger | High | A — Complete |
| Accounting & BI | Complete | Complete | v5, v19 | Wired | `accounting_tests`, `batch08_1_integration_e2e_tests`, `Batch10*`, `Batch11*`, `Batch12*` | CoA, Journals, GL, TB, P&L, BS, AR/AP, Auto-GL (Invoices, Payments, Returns, FIFO COGS), `auto_post_gl` | High | A — Complete |
| Reports & Analytics | Complete | Complete | Live SQLite | Wired | `FinancialPdfTests`, `DocumentEngineTests` | Live summaries, CSV, QuestPDF financial statements & documents | Medium | A — Complete |
| Global Config & Tax Engine | Complete | Complete | v9, v17, v18, v19 | Wired | `global_country_config_tests`, `universal_tax_engine_tests`, `GlobalTaxOracleTests` | 33 countries, ISO `country_code`, 0/2/3-dp currencies, multi-component snapshots | High | A — Complete |
| Security, RBAC & Auth | Complete | Complete | v6 | Wired | `security_tests` + FFI test | Argon2id, DPAPI, FFI RBAC, role editor | High | A — Complete |
| Data Protection & DR | Complete | Complete | v7 | Wired | `dataprotection_tests` | AES-256-GCM+Argon2id, L1/L2 verify, safety restore | High | A — Complete |
| Settings & Admin | Complete | Complete | Local + v9, v17, v19 | Wired | Live WPF verified | Light/Dark, Country/Currency, Timezone, `AutoPostGl`, Document Settings | Medium | A — Complete |
| UI Automation (MCP 2.0) | Complete | Complete | N/A | 32 tools | `AXION.Automation.Mcp.Tests` (15/15) | `Release-v4`, `PART_SelectedContentHost`, `AXION_DATA_DIR` isolation | Medium | A — Complete |
| AI Integration Layer | N/A (Optional) | Complete (Boundary) | N/A | Contracts | Verified | Disabled-by-default `IAiProvider` | Medium | Complete (Boundary) |
| Cloud Sync (`sync_outbox`) | Pending | Pending | v1 schema only | Deferred | Not started | Phase 4 (optional cloud subscription) | Low | Deferred (Phase 4) |
| Commercial Licensing / Signing | Pending | Pending | N/A | Deferred | Not started | Phase 3 (packaging & Etsy launch) | Low | Deferred (Phase 3) |
