# AXION INVENTORY — FINAL REAL-WORLD ACCEPTANCE TEST REPORT

**Repository:** `D:\AXION-Inventory`  
**Feature Branch:** `feat/batch12-returns-cogs-auto-gl`  
**Code HEAD Tested:** `5ceac60` (direct descendant of `c4dc29e`; adds SQLite immutability triggers on `return_tax_snapshot_lines` + `v19 → v20` upgrade test)  
**Main Baseline:** `2de4845` (untouched)  
**Frozen Barcode Branch:** `feat/barcode-scanner-engine @ 8523509` (untouched)  
**Schema Version:** `v20` (`0001`–`0020`)  
**Production DB:** `C:\Users\Matrics\AppData\Local\AXION\data\axion.db` (`1,306,624` bytes, `2026-12-28 14:12:03 UTC` — **UNTOUCHED**)

---

## Executive Summary (Sections A–L)

| Section | Area | Result | Evidence |
| --- | --- | --- | --- |
| **A** | Application Launch & Isolation | **PASS** | `Axion.Desktop.exe` (Release, fresh `axion_core.dll` 6,915,072 bytes) launched via MCP `Release-v4`; `IsIsolated: true`; restart check `RESTART OK: True` |
| **B** | UI Navigation | **11/11 PASS** | Dashboard, Products, Inventory, Warehouses, Sales, Customers, Purchases, Suppliers, Accounting, Reports, Settings all open cleanly; `Settings_TimezoneCombo` = `UTC` |
| **C** | Business Workflows (Master Data, Purchases, Sales) | **PASS** | Unique-SKU products (`RWAT-A-54876`, `RWAT-B-54876`), Customer, Supplier, PO/GRN (2 FIFO layers), `PINV-00001`, `SPAY-00001`, `PRET-00001`, `SO-00001`, `SHP-00001`, `INV-00001`, partial `CASH` + remaining `BANK_TRANSFER` (`PAID`), overpayment guard, `SRET-00001` all verified live in WPF |
| **D** | Accounting & GL Reconciliation | **PASS** | Purchases run TB `14000 == 14000`; Sales Payment run TB `12000 == 12000`; Returns+FIFO COGS run TB `32000 == 32000`; Sales Return FIFO restoration run TB `10000 == 10000` |
| **E** | Tax Accounting (Migration `v20`) | **PASS (Automated)** / **UNVERIFIED (Live WPF Multi-Component Click-Through)** | `batch12_return_tax_accounting_tests` 3/3 PASS: exact `2100`/`1400` reversal, immutable snapshot triggers, zero rounding drift |
| **F** | Migration `v20` | **PASS** | Fresh install (`v20`, 20 migrations) + `v19 → v20` upgrade (`applied = 1`, `PRAGMA integrity_check = ok`, `pragma_foreign_key_check = 0`) |
| **G** | Full Regression Suite (`5ceac60`) | **PASS** | Rust `validate-rust.ps1`: PASS (0 warnings); Release FFI: PASS; .NET Debug/Release: 0 Warnings / 0 Errors; `Axion.Desktop.Tests`: **21/21 PASS**; `AXION.Automation.Mcp.Tests`: **15/15 PASS** (known transitive `NU1904` on `System.Drawing.Common 5.0.2`) |
| **H** | Defects | **Fixed: DEF-015, DEF-016**; **Open: None (P0/P1/P2)** | `DEF-015` (P3): clean `'Product name is required.'` verified live. `DEF-016` (P1): `create_purchase_return` resolves PO `unit_cost_minor` verified live (`PRET-00001` = `2000`). |
| **I** | Production DB Safety | **PASS** | `1,306,624` bytes, `LastWriteTimeUtc = 2026-12-28 14:12:03` — unchanged across all runs |
| **J** | Git Hygiene | **PASS** | Branch `feat/batch12-returns-cogs-auto-gl`, `main @ 2de4845`, `feat/barcode-scanner-engine @ 8523509` |
| **K** | Unverified Items | Explicitly listed below | Never claimed as PASS |
| **L** | Recommendation | **READY FOR MERGE REVIEW** | Awaiting explicit owner approval (do NOT merge automatically) |

---

## Verified Build & Executable Details

- **Release Executable:** `D:\AXION-Inventory\desktop\Axion.Desktop\bin\Release\net10.0-windows\Axion.Desktop.exe` (`162,304` bytes)
- **Native Rust FFI DLL:** `D:\AXION-Inventory\desktop\Axion.Desktop\bin\Release\net10.0-windows\axion_core.dll` (`6,915,072` bytes)
- **Automation MCP:** `D:\AXION-Inventory\infra\AXION.Automation.Mcp\bin\Release-v4\AXION.Automation.Mcp.exe`

---

## Verified Live Interactive WPF Journal Examples

1. **Full Sales & Customer Payment (`session-9c9bf846`):**
   - `JE-00001` (`SALES_INVOICE`, `POSTED`): Dr `1200` AR `6000` / Cr `4000` Revenue `6000`
   - `JE-00002` (`SALES_PAYMENT` `CASH`, `POSTED`): Dr `1000` Cash `2000` / Cr `1200` AR `2000` (`PARTIALLY_PAID`)
   - `JE-00003` (`SALES_PAYMENT` `BANK_TRANSFER`, `POSTED`): Dr `1010` Bank `4000` / Cr `1200` AR `4000` (`PAID`)
   - Trial Balance: **`12000 == 12000`**, `integrity_check = ok`, `foreign_key_check = []`.
2. **Purchase Return + 2-Layer FIFO COGS + Sales Invoice (`session-fbcdb2cd`):**
   - `JE-00001` (`PURCHASE_RETURN` `PRET-00001`, `POSTED`): Dr `2000` AP `2000` / Cr `1300` Inventory `2000`
   - `JE-00002` (`SALES_FULFILMENT_COGS` `SHP-00001`, `POSTED`): Dr `5000` COGS `9000` / Cr `1300` Inventory `9000` (exact `50000×1000 + 20000×2000`)
   - `JE-00003` (`SALES_INVOICE` `INV-00001`, `POSTED`): Dr `1200` AR `21000` / Cr `4000` Revenue `21000`
   - Trial Balance: **`32000 == 32000`**, `integrity_check = ok`, `foreign_key_check = []`.
3. **Sales Return + FIFO Layer Restoration (`SRET-00001`):**
   - `JE-00003` (`SALES_RETURN`, `POSTED`): Dr `1300` Inventory `2000` / Cr `5000` COGS `2000`
   - FIFO layer restored: `(50000, 50000, 1000, "OPEN")`
   - Trial Balance: **`10000 == 10000`**, `integrity_check = ok`, `foreign_key_check = []`.
4. **Migration `v20` Tax Reversal & Immutability (`batch12_return_tax_accounting_tests` 3/3):**
   - Partial Purchase Return (`$59.00`): Dr `2000` AP `5900` / Cr `1300` Inventory `5000` / Cr `1400` Input Tax `900`
   - Full Sales Return (`$59.00` CASH): Dr `4000` Revenue `5000` / Dr `2100` Output Tax `900` / Cr `1000` Cash `5900` + FIFO restock Dr `1300` `5000` / Cr `5000` `5000`
   - `UPDATE` / `DELETE` on `return_tax_snapshot_lines` aborted by SQLite triggers (`trg_return_tax_snap_no_update`, `trg_return_tax_snap_no_delete`).

---

## Explicitly Unverified Items

- **Multiple invoices per single SO/PO:** Current lookup uses the most recent non-cancelled invoice for the SO/PO (`ORDER BY created_at DESC, rowid DESC LIMIT 1`); explicit user invoice selection UI is a future enhancement.
- **Live WPF multi-component taxed return click-through:** Verified in Rust (`batch12_return_tax_accounting_tests`), not yet clicked through end-to-end with multi-component tax profiles inside WPF.
- **Inline `SKIPPED`/`POSTED` GL status banners on Return tabs:** Return ViewModels call `doc_no`-returning commands (Auto-GL OFF/backfill is verified on Invoices & Payments and in Rust/FFI tests).
- **Physical printer hardware, multi-monitor layouts, high-DPI scaling** (host is single 1920×1080 @ 96 DPI with no physical printer).
- **Product image upload dialog & backup/restore UI click-through** (covered by automated tests).
