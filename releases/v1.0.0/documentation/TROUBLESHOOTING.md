# Troubleshooting — AXION Inventory v1.0.0

- **Application fails to launch:** Ensure all files from the archive were extracted into the same folder, including `axion_core.dll` next to `Axion.Desktop.exe`.
- **Missing native DLL (`DllNotFoundException: axion_core`):** Verify `axion_core.dll` (x64 Release) is in the application folder and is not quarantined by antivirus software.
- **SmartScreen warning on first launch:** Click **More info → Run anyway** (build is currently unsigned).
- **Database issues or recovery:** Restore a verified backup via **Data Protection** or inspect `%LOCALAPPDATA%\KINETICLAB\AXION Inventory\`.
- **Permission errors:** Do not run the portable app from a read-only folder.
