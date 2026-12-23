# AXION Inventory — Phase 7 Engineering Report

**Module:** Multi-User Management, RBAC & Business Security  
**Status:** Core Security Foundation Implemented & Verified (automated tests + Debug/Release builds passing; no Phase 8 started)

---

## 1. Implementation Summary

### Database Migration (`0006_security_rbac.sql`)
- Forward-only SQLite migration registered as version `6` (`security_rbac`) in [migrations.rs](file:///D:/AXION-Inventory/core/crates/axion-storage/src/migrations.rs). Historical migrations `0001`–`0005` were untouched.
- Added `STRICT` tables preserving v1 `users`/`user_roles` FK compatibility:
  - `security_roles`, `security_permissions`, `security_role_permissions`, `security_user_roles`
  - `security_user_profiles` (lockout counters, last login, email/phone, password metadata)
  - `security_sessions` (stores **SHA-256 hash** of opaque random token only — never plaintext)
  - `security_approval_requests` (with SQLite `CHECK (decided_by_user_id IS NULL OR decided_by_user_id != requested_by_user_id)` enforcing separation of duties)
  - `security_policies` (configurable lockout, TTL, idle timeout, concurrent sessions, approval thresholds)
  - `security_events` (append-only audit log with triggers blocking `UPDATE` and `DELETE`)

### Rust Domain (`axion-domain/src/security.rs`)
- Complete granular permission catalog (`ALL_PERMISSIONS`: 23 permissions across `inventory`, `procurement`, `sales`, `accounting`, `payments`, `reports`, `security`).
- 8 least-privilege default roles: `OWNER`, `ADMINISTRATOR`, `MANAGER`, `ACCOUNTANT`, `INVENTORY_MANAGER`, `PROCUREMENT_OFFICER`, `SALES_EXECUTIVE`, `CASHIER`.
- Strict **default-deny** `evaluate_permission()`, `validate_username()`, `validate_password_strength()`, `check_separation_of_duties()`, and `validate_workflow_type()`.

### Rust Storage (`axion-storage/src/security.rs`)
- **Argon2id** password hashing (`argon2 = "0.5"`, OS CSPRNG salt via `getrandom`), PHC string storage, constant-time verification. Zero plaintext passwords stored or logged.
- **No default password or hidden backdoor:** `has_any_user()` + `setup_initial_owner()` (refuses to run once any user exists).
- **Bug caught & fixed during testing:** `authenticate_user()` now returns `Ok(Err(...))` inside `with_write_tx` so failed login counters, account lockout timestamps, and `FAILED`/`DENIED` security audit events are committed instead of rolled back!
- Live permission evaluation against SQLite on every `authorize_session()` call (revoking a role permission takes effect immediately — zero stale caches).
- Session lifecycle: absolute TTL, idle timeout, concurrent session cap (revokes oldest), manual revocation, immediate revocation on user deactivation.
- Approval workflow engine (`submit_approval_request`, `decide_approval_request`) enforcing separation of duties in both Rust and SQLite.

### Rust FFI (`axion-ffi/src/security.rs`)
- Modular router integrated into [lib.rs](file:///D:/AXION-Inventory/core/crates/axion-ffi/src/lib.rs) keeping `ABI_VERSION = 1` intact.
- Auto-seeds permission catalog, 8 default roles, and default policy on `axion_engine_open` (never creates a default user/password).
- Every protected security command enforces `authorize_session()` inside trusted Rust before returning data or mutating state.

### .NET 10 WPF Desktop
- [SecurityDtos.cs](file:///D:/AXION-Inventory/desktop/Axion.Services/SecurityDtos.cs) & [SecurityService.cs](file:///D:/AXION-Inventory/desktop/Axion.Services/SecurityService.cs) (session tokens held strictly in memory for the active process; never written plaintext to disk).
- [SecurityViewModel.cs](file:///D:/AXION-Inventory/desktop/Axion.Desktop/ViewModels/SecurityViewModel.cs) & [SecurityView.xaml](file:///D:/AXION-Inventory/desktop/Axion.Desktop/Views/SecurityView.xaml) under new **Security & Users** sidebar route with 6 tabs: Sign In & Setup, Users, Roles & Permissions, Approvals, Sessions, Audit Events.

---

## 2. Threat-Model Security Review (Self-Review; Not an External Pen-Test)

| Risk | Mitigation Implemented | Remaining Consideration |
| --- | --- | --- |
| Weak / default credentials | Argon2id + OS salt; no default user; 8+ char letter+digit policy | Consider configurable stronger password rules |
| Brute-force login | Committed failed-attempt counter + temporary lockout (`security_policies`) | Local DB owner could reset file if unencrypted (see SQLCipher open decision `U-01`) |
| Stale permissions after revocation | Live SQLite permission lookup on every `authorize_session` | Add indexed cache only if profiled latency justifies it |
| Privilege escalation / self-approval | Default-deny catalog; Rust `check_separation_of_duties` + SQLite `CHECK` | Wire `session_token` authorization into earlier Phase 3–6 FFI commands in hardening pass |
| Token theft from disk | Plaintext tokens never stored in SQLite (SHA-256 only) or config files | Use Windows DPAPI if persistent "remember me" tokens are ever added |
| Audit log tampering | SQLite triggers abort `UPDATE` / `DELETE` on `security_events` | Local OS admin could still alter unencrypted SQLite file |

---

## 3. Verification Results

- `.\scripts\doctor.ps1`: **All prerequisites OK** (`git 2.56.1`, `rustc/cargo 1.100.1`, `dotnet 10.0.404`).
- `.\scripts\validate-rust.ps1`: **Passed (Exit 0)**
  - `cargo fmt --check`: Passed
  - `cargo clippy --all-targets -- -D warnings`: Passed (0 warnings)
  - `cargo test`: **50 passed, 0 failed, 1 ignored** (`axion-domain`: 27, `axion-ffi`: 2, `accounting_tests`: 2, `catalog_tests`: 4, `commerce_tests`: 3, `database_tests`: 7, `inventory_tests`: 2, `security_tests`: 3, `catalog_bench`: ignored)
- `.\scripts\validate-dotnet.ps1 -Configuration Debug`: **Passed (0 Warning(s), 0 Error(s), `dotnet format` clean)**.
- `dotnet build desktop/Axion.Inventory.slnx --configuration Release`: **Succeeded (0 Warning(s), 0 Error(s))**.
- Copied fresh `axion_core.dll` beside `desktop/Axion.Desktop/bin/Debug/net10.0-windows/Axion.Desktop.exe`.

---

## 4. Known Limitations / Follow-ups (Not Yet Wired)
- **Phase 3–6 FFI command gating:** All Phase 7 security commands require valid `session_token` and Rust permission checks; retrofitting mandatory `session_token` checks across every Phase 3–6 catalog/inventory/commerce/accounting FFI command is a recommended next hardening step so existing workflows enforce login once Owner setup is complete.
- **Persistent DPAPI token storage:** Tokens are intentionally kept in memory only (no plaintext files). Adding Windows DPAPI persistence (`System.Security.Cryptography.ProtectedData`) is optional if cross-restart session persistence is desired.
- **Role permission editor UI & custom role creation form:** Implemented in Rust storage + FFI (`create_custom_role`, `set_role_permissions`, `assign_role_to_user`); WPF UI currently displays roles and full permission catalog read-only.
- **External penetration test:** Not performed.
