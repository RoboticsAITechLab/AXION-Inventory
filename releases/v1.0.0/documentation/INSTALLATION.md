# Installation & Upgrade Guide — AXION Inventory v1.0.0

## System Requirements
- Windows 10 or Windows 11 (64-bit x64)
- No separate .NET SDK/runtime required (self-contained publish)
- Approx. 300 MB free disk space

## Portable Package
1. Extract `AXION-Inventory-Portable.zip` to a writable folder.
2. Double-click `Axion.Desktop.exe`.
3. On first launch, the local SQLite database is created and migrated automatically (v1–v12).

## Standard Installer (`.exe`)
The Inno Setup 6 script is provided at `infra/installer/AXION-Inventory.iss`.
Once Inno Setup 6 is installed, compile with:
```powershell
iscc.exe infra\installer\AXION-Inventory.iss
```
Output: `releases/v1.0.0/installer/AXION-Inventory-Setup.exe`

## Upgrades & Uninstallation
- Existing customer databases in `%LOCALAPPDATA%\KINETICLAB\AXION Inventory\` are preserved across upgrades and uninstalls.
- Automatic forward-only schema migrations (`0001`–`0012`) preserve historical records.
- Always take a backup in **Data Protection** before major upgrades.
