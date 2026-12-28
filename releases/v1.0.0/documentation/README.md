# AXION Inventory v1.0.0

**Publisher:** KINETICLAB SOLUTIONS  
**Platform:** Windows 10 / 11 (x64)  
**Architecture:** Offline-first WPF desktop (.NET 10 self-contained) + Rust core (`axion_core.dll`) + Local SQLite

## Highlights
- Complete offline-first inventory, warehouse, FIFO costing, procurement, supplier, sales, multi-line returns, and double-entry accounting workflows.
- No mandatory internet connection or cloud account.
- Self-contained Windows x64 runtime — no separate .NET installation required.

## Data Storage
Customer data (SQLite database, logs, and backups) is stored outside `Program Files` under:
`%LOCALAPPDATA%\KINETICLAB\AXION Inventory\`

Uninstalling the application never deletes your local business database or backups.

## Quick Start
1. Extract `AXION-Inventory-Portable.zip` (or run `AXION-Inventory-Setup.exe` once compiled with Inno Setup 6).
2. Launch `Axion.Desktop.exe`.
3. Complete Business Profile, regional, currency, and tax configuration in **Settings**.
4. Create products, warehouses, suppliers, and start managing inventory and purchases.
