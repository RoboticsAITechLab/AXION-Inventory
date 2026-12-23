# Migrations (`core/crates/axion-storage/src/migrations.rs`)

- **Embedded Forward-Only SQL:** Migrations are compiled into the binary via `include_str!`. No loose `.sql` files are shipped beside the executable.
- **Checksums:** Every migration's SHA-256 checksum is computed and stored in `schema_migrations`.
- **Tamper Detection:** On startup, if an already-applied migration's checksum differs from the embedded SQL, `run_migrations` fails fast with `StorageError::MigrationChecksumMismatch`.
- **Transactional Execution:** Each pending migration runs inside its own `BEGIN IMMEDIATE` transaction, inserting into `schema_migrations` and updating `PRAGMA user_version` atomically. Failed migrations roll back completely.
- **Idempotency:** Repeated calls to `run_migrations` return `Ok(0)` without altering data.
