# Database Architecture (Phase 1 Implemented)

AXION Inventory uses **embedded SQLite** (`rusqlite` with `bundled` and `backup` features) as its primary local source of truth.

## Ownership Rule
**Rust (`core/crates/axion-storage`) is the sole owner of local SQLite.** C# (`desktop/`) must never open SQLite, run SQL, or modify database files.

## Connection & Pragmas (`core/crates/axion-storage/src/connection.rs`)
- **`PRAGMA journal_mode = WAL;`** — concurrent readers alongside one writer.
- **`PRAGMA foreign_keys = ON;`** — enforced on every connection outside a transaction.
- **`PRAGMA busy_timeout = 5000;`** — graceful wait on transient lock contention.
- **`PRAGMA temp_store = MEMORY;`** — keeps transient sort/index temp data in RAM.
- **`PRAGMA synchronous = FULL;`** *(default)* — chosen over `NORMAL` for commercial retail billing so committed transactions survive sudden power loss or OS crash. `SynchronousMode::Normal` is exposed if a merchant explicitly accepts power-loss risk for higher write throughput.
- **`STRICT` tables** — every table enforces strict column types at runtime.

## Data Storage Location
- Live database files must be stored under Windows `%LOCALAPPDATA%\AXION\data\`, never inside the repository, installation directory, roaming profile, or cloud-sync folders (OneDrive/Dropbox).

## Sync Readiness (No Sync Worker in Phase 1)
- Every entity uses locally generated **UUIDv7** 16-byte `BLOB` IDs.
- Tables include `business_id`, `created_at` / `updated_at` (UTC epoch milliseconds), `device_id` where relevant, and `version` on mutable metadata.
- `sync_outbox` and `sync_cursors` tables are provisioned so future phases commit business writes and sync events in the same SQLite transaction.
