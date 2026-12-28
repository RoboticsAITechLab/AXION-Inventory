# Release Notes — AXION Inventory v1.0.0

**Source commit:** `4b739ea` (`main`)  
**Build configuration:** Release (`win-x64`, self-contained `.NET 10` + Rust `axion_core.dll` release build)

## What's Included
- Part 1: International Business Profile, Regional Settings, Multi-Currency, Tax Profiles, Cloud Readiness contracts.
- Part 2: Complete Inventory Management, Multi-Warehouse FIFO costing, Cost-Preserving Transfers, Multi-Line Restocked & Non-Restocked Sales Returns, FIFO Layer Drill-Down & Audit CSV Exports.
- Part 3: Extended Supplier Profile CRUD, Supplier Product Catalogue (`supplier_products`) CRUD with GRN-only last purchase price, validated PO lifecycle transitions, and 5 Purchase/Supplier CSV exports.
- Database schema version `12` (`0001`–`0012`).

## Known Limitations
- **Code signing:** Release binaries are currently unsigned. Windows SmartScreen warnings may appear on first launch.
- **Installer compilation:** Inno Setup 6 (`ISCC.exe`) is not installed on the build machine; `infra/installer/AXION-Inventory.iss` is ready to compile.
- **Clean VM test:** Clean isolated Windows VM testing has not been performed in this session.
