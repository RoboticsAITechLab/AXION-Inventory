# AXION Inventory — Phase 8 Engineering Report

**Module:** Enterprise Data Protection, Backup, Disaster Recovery & System Health Center  
**Status:** Core Infrastructure & WPF Data Protection Center Implemented & Verified (automated tests + Debug/Release builds passing; Phase 9 not started)

---

## 1. Implementation Summary

### Database Migration (`0007_data_protection.sql`)
- Forward-only SQLite migration registered as version `7` (`data_protection`) in [migrations.rs](file:///D:/AXION-Inventory/core/crates/axion-storage/src/migrations.rs). Historical migrations `0001`–`0006` were untouched.
- Added `STRICT` tables: `backup_manifests`, `backup_schedule`, `recovery_history`, and `maintenance_history`.

### Encryption & Key Management (`axion-storage/src/dataprotection.rs`)
- **AEAD Authenticated Encryption:** `AXENC1` format (`"AXENC1"` 6B magic + 16B random OS salt + 12B random OS nonce + **AES-256-GCM** ciphertext + 16B auth tag).
- Key derivation uses **Argon2id** (`argon2 = "0.5"`, minimum 8-char passphrase).
- Keys/passphrases are **never stored** in the backup file, database, or logs.
- Wrong passphrase or flipped ciphertext byte fails tag authentication immediately (verified by tests).

### Backup Engine & Verification
- Consistent WAL-aware snapshots via SQLite Online Backup API (`rusqlite::backup::Backup`) using temp files + atomic rename.
- **Level 1 verification:** file existence, byte size, SHA-256 manifest match, header/integrity check.
- **Level 2 isolated restore verification:** decrypts into an isolated temp file, opens SQLite read-only, runs `PRAGMA integrity_check` + `PRAGMA foreign_key_check`, deletes temp file. Never touches live production DB.
- **Retention guard:** `delete_managed_backup()` refuses to delete `is_protected = 1` backups or the sole remaining valid backup.

### Controlled Disaster Recovery
- `restore_managed_backup_to_path()` **always** creates a `PRE_RESTORE` safety backup of the live database before decrypting and staging recovery into the target path, verifying `PRAGMA integrity_check` before rename, and recording the result in `recovery_history`.

### Diagnostics, Maintenance & Storage Monitoring
- `run_database_diagnostics()` (SQLite version, schema version, migration count, `PRAGMA integrity_check`, `PRAGMA foreign_key_check`, live DB & WAL byte sizes, `Healthy` / `Warning` / `Critical`).
- `run_wal_checkpoint()` (`PRAGMA wal_checkpoint(PASSIVE)`).
- `run_database_optimize()` (`PRAGMA optimize;`).
- `get_storage_status()` (DB bytes, backup count, total backup bytes, oldest/latest timestamps, latest verification status).

### RBAC & FFI Integration
- Added 9 granular permissions to [security.rs](file:///D:/AXION-Inventory/core/crates/axion-domain/src/security.rs): `backup.view`, `backup.create`, `backup.verify`, `backup.restore`, `backup.delete`, `backup.schedule.manage`, `database.diagnostics`, `database.maintenance`, `database.recovery`.
- Wired FFI router [dataprotection.rs](file:///D:/AXION-Inventory/core/crates/axion-ffi/src/dataprotection.rs) into [lib.rs](file:///D:/AXION-Inventory/core/crates/axion-ffi/src/lib.rs) with mandatory Rust RBAC enforcement in [security.rs](file:///D:/AXION-Inventory/core/crates/axion-ffi/src/security.rs).

### WPF Data Protection Center
- [DataProtectionDtos.cs](file:///D:/AXION-Inventory/desktop/Axion.Services/DataProtectionDtos.cs), [DataProtectionService.cs](file:///D:/AXION-Inventory/desktop/Axion.Services/DataProtectionService.cs), [DataProtectionViewModel.cs](file:///D:/AXION-Inventory/desktop/Axion.Desktop/ViewModels/DataProtectionViewModel.cs), and [DataProtectionView.xaml](file:///D:/AXION-Inventory/desktop/Axion.Desktop/Views/DataProtectionView.xaml).
- Added **Data Protection** sidebar route with 5 functional tabs: Overview & Health, Backups (Create/Verify L1/Verify L2/Delete), Scheduler & Retention, Recovery Center (confirmed restore with safety backup + history), Diagnostics & Maintenance.

---

## 2. Verification Results

- `.\scripts\validate-rust.ps1`: **Passed (Exit 0)**
  - `cargo fmt --check`: Passed
  - `cargo clippy --all-targets -- -D warnings`: Passed (0 warnings)
  - `cargo test`: **53 passed, 0 failed, 1 ignored** (`axion-domain`: 27, `axion-ffi`: 3, `accounting_tests`: 2, `catalog_tests`: 4, `commerce_tests`: 3, `database_tests`: 7, `dataprotection_tests`: 2, `inventory_tests`: 2, `security_tests`: 3, `catalog_bench`: ignored)
- `.\scripts\validate-dotnet.ps1 -Configuration Debug`: **Passed (0 Warning(s), 0 Error(s), `dotnet format` clean)**.
- `dotnet build desktop/Axion.Inventory.slnx --configuration Release`: **Succeeded (0 Warning(s), 0 Error(s))**.
- Copied fresh `axion_core.dll` beside `desktop/Axion.Desktop/bin/Debug/net10.0-windows/Axion.Desktop.exe`.

---

## 3. Known Limitations & Honest Notes
- **Background scheduler while app is closed:** Schedule policy (`enabled`, `frequency`, `run_hour_utc`, `max_backups`, `encrypt_backups`) is persisted in SQLite (`backup_schedule`), but no Windows Task Scheduler / background service daemon is registered in Phase 8 — automated backups only execute when triggered by the running application.
- **Full Point-in-Time Recovery (PITR):** SQLite WAL + Online Backup snapshots are supported; continuous WAL-segment archiving for arbitrary-timestamp PITR is **not** implemented.
- **Live in-place replacement during restore:** The Recovery Center restores safely to a user-specified path after taking a `PRE_RESTORE` safety backup; swapping out the actively open `axion.db` file requires closing the app handle first.
- **Genuine incremental backup:** Not claimed — backups are consistent full SQLite Online Backup snapshots.
