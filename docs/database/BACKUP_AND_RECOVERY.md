# Backup and Recovery (`core/crates/axion-storage/src/backup.rs`)

AXION Inventory **never** copies a live WAL-enabled `.db` file blindly.

## Primitives Implemented
1. **`create_verified_backup(db, dest, overwrite)`**
   - Uses SQLite's **Online Backup API** (`rusqlite::backup::Backup`) to produce a transactionally consistent snapshot while WAL is active.
   - Refuses to overwrite an existing destination file unless `overwrite = true`.
   - Verifies `PRAGMA integrity_check` and computes SHA-256 + byte size before returning `BackupReport`.
2. **`verify_backup_file(path)`**
   - Opens the snapshot read-only, runs `PRAGMA integrity_check`, and returns its SHA-256 digest and byte size.
3. **`restore_verified_backup(backup_path, target_db_path)`**
   - Verifies the source backup *before* touching the target path.
   - Copies to a temporary `.restore_tmp` file, verifies it again, clears stale `-wal`/`-shm` sidecars, atomically renames into place, re-opens with WAL mode enabled, and verifies integrity.

Cloud backup upload/download is outside Phase 1 scope.
