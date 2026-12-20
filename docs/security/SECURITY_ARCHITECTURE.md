# Security Architecture

AXION Inventory handles sensitive commercial business records (sales, margins, customer contacts, tax IDs) and optionally synchronizes them to a multi-tenant cloud service. Security is designed around **defense-in-depth**, **least privilege**, and **local-first privacy**.

---

## 1. Threat Model Summary

| Asset | Threat | Mitigation |
|---|---|---|
| Local SQLite database | Unauthorized local Windows user reading business data | Windows NTFS ACLs restricted to app/user profile; optional SQLCipher encryption (U-01) |
| Cloud tokens / API secrets | Theft from plaintext config files or logs | Stored exclusively via **Windows DPAPI / Credential Manager** (`DataProtectionScope.CurrentUser`); redacted from logs |
| Local operator accounts | Weak passwords or shared cashier logins | Argon2id password hashing + RBAC permissions + audit logging on voids/refunds/discounts |
| Cloud multi-tenant data | Cross-tenant data leak from missing `WHERE tenant_id = ?` | **PostgreSQL Row-Level Security (RLS)** enforced at database engine level |
| Sync transport | Man-in-the-middle / payload tampering | TLS 1.3 only, strict certificate validation, no insecure HTTP fallback |
| Desktop binaries / updates | Tampered installer or SmartScreen malware warning | Code-signed installer & binaries (U-08); signed update manifest verification |
| Backups | Ransomware, disk failure, or corrupted overwrite | Versioned immutable backups, off-device/cloud copies, integrity check before pruning |
| Rust FFI boundary | Memory corruption or crash via malformed input / panic | `catch_unwind` at every export, bounds-checked slices, `SafeHandle` lifecycle |

---

## 2. Local Desktop Security

### 2.1 Secret & Token Storage (Windows DPAPI & Credential Manager)
- Per Microsoft Learn guidance, AXION Inventory **never** hardcodes encryption keys or stores plaintext tokens in JSON/INI/settings files.
- Cloud refresh tokens, device credentials, and any optional local DB encryption key material are protected using:
  - **Windows Credential Manager** (`CredWrite` / `CredRead`) for user-bound credentials, and/or
  - **`System.Security.Cryptography.ProtectedData` (DPAPI)** with `DataProtectionScope.CurrentUser` and application-specific entropy.
- Note: DPAPI protects data at rest against offline disk theft and other local user accounts; it does not isolate secrets from malware already executing as the active Windows user.

### 2.2 Local User Authentication & RBAC
- Local operator login is supported offline with zero cloud dependency.
- Passwords hashed with **Argon2id** (unique per-user random salt, memory-hard parameters tuned at implementation time).
- Role-based permissions (`OWNER`, `MANAGER`, `CASHIER`, `INVENTORY_CLERK`) enforced inside `axion-domain` (not just hidden in WPF UI buttons).
- Sensitive actions (price overrides, discounts above threshold, invoice voids, refunds, manual stock adjustments, backup restores, data exports) always record an immutable `audit_logs` entry with `actor_user_id`.

### 2.3 Database Location & File Permissions
- Store the live SQLite database under `%LOCALAPPDATA%\AXION\data\` (local NTFS disk, never `%APPDATA%` roaming profile, OneDrive, or network shares where WAL corrupts).
- Apply restrictive directory ACLs owned by the installing user/group.
- **Unresolved Decision U-01:** Evaluate SQLCipher (AES-256 page encryption) vs relying on OS BitLocker + NTFS ACLs before locking the Phase 1 storage crate.

### 2.4 Commercial Licensing (Etsy Distribution)
- Exact commercial licensing strategy is tracked in **Unresolved Decision U-02** (offline Ed25519-signed license file vs one-time online activation).
- Regardless of model, offline operation must **never** suddenly lock a paying customer out of their existing business data due to temporary internet failure.

---

## 3. Cloud Authentication & Device Management (Optional Subscription)

### 3.1 Identity & Token Flow
- **Access Tokens:** Short-lived signed JWTs (e.g., 15 minutes) containing `sub` (user ID), `tenant_id`, `device_id`, and `role`.
- **Refresh Tokens:** High-entropy opaque tokens stored **hashed** in PostgreSQL (`sync_devices` / `refresh_sessions`), **rotated on every use** with reuse detection that revokes the entire session family.
- **Device Binding:** Each desktop installation registers a unique `device_id` (UUIDv7) with a human-readable label (e.g., *"Front Counter PC"*). Owners can view active devices and **remotely revoke** a lost or stolen computer from the cloud dashboard or desktop settings.

### 3.2 Subscription Enforcement
- Entitlement checks happen on the cloud API before accepting sync uploads or backup storage.
- If a subscription expires:
  - The local desktop app **continues working offline with 100% local functionality**.
  - Cloud sync pauses gracefully and shows a non-blocking renewal banner.
  - Existing cloud data is retained for a documented grace period with export access before scheduled deletion.

---

## 4. Multi-Tenant Isolation (Cloud PostgreSQL RLS)

- Every tenant-owned table includes a non-null `tenant_id UUID` column.
- PostgreSQL **Row-Level Security (RLS)** is enabled on all tenant tables with policies checking `tenant_id = current_setting('app.current_tenant_id')::uuid`.
- `axion-cloud-store` runs every authenticated query inside a transaction that executes `SET LOCAL app.current_tenant_id = $1` before issuing SQL.
- The API server connects as a **non-superuser, non-`BYPASSRLS`** PostgreSQL role so policies cannot be bypassed accidentally.
- Automated integration tests explicitly verify that Tenant A cannot read, update, or inject rows targeting Tenant B.

---

## 5. Input Validation & API Hardening

- **FFI & API:** Strict deserialization, maximum payload size limits, field length limits, and parameterized SQL queries exclusively (`rusqlite` / `sqlx`—zero string-concatenated SQL).
- **Rate Limiting & Timeouts:** Tower middleware applies per-IP and per-tenant rate limits, request body limits, and execution timeouts on `axion-cloud-api`.
- **Logging Hygiene:** Structured logs explicitly exclude passwords, JWTs, refresh tokens, license keys, and full customer PII. Correlation IDs allow tracing issues safely.

---

## 6. Backup & Disaster Recovery

### 6.1 Local Backups
- **Method:** SQLite `VACUUM INTO` or Online Backup API (safe while the database is open in WAL mode; never copy raw `.db` files directly without checkpointing/API).
- **Verification:** Run `PRAGMA quick_check` on newly created backups and record SHA-256 checksum + `user_version` in a backup manifest.
- **Retention:** Rolling retention policy (e.g., daily for 14 days, weekly for 8 weeks, plus mandatory pre-migration snapshot).
- **Restore Workflow:**
  1. Validate target backup checksum and `PRAGMA integrity_check`.
  2. Stop background sync worker and acquire exclusive engine lock.
  3. Snapshot current database to a safety rollback file before replacing.
  4. Replace live database, clear stale `-wal`/`-shm` files, re-apply `PRAGMA journal_mode = WAL`, and run any required forward migrations.
  5. Reconcile `sync_cursors` so the restored device pulls/repairs missed state safely rather than silently overwriting newer cloud records.

### 6.2 Cloud Backups (Optional Paid Feature)
- Encrypted-at-rest managed PostgreSQL snapshots with point-in-time recovery (PITR).
- Client-initiated encrypted database snapshot export (optional add-on for customers who want full portable archives).

---

## 7. References

- Microsoft Learn — [ProtectedData Class (DPAPI)](https://learn.microsoft.com/dotnet/api/system.security.cryptography.protecteddata)
- Microsoft Learn — [Credentials Management (Windows Credential Manager)](https://learn.microsoft.com/windows/win32/secauthn/credentials-management)
- PostgreSQL Documentation — [Row Security Policies](https://www.postgresql.org/docs/current/ddl-rowsecurity.html)
- SQLite Documentation — [VACUUM INTO](https://www.sqlite.org/lang_vacuum.html)
