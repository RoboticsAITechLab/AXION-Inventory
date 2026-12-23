# Open Database Decisions (Requiring Stakeholder Approval)

These policy decisions are intentionally **not** silently hardcoded in Phase 1. The schema accommodates any chosen option without destructive redesign.

## 1. Local SQLite Encryption at Rest (U-01)
- **Option A — Plain SQLite + Windows BitLocker / NTFS ACLs:** Zero extra native build complexity, simplest backup/recovery tooling.
- **Option B — SQLCipher (AES-256 page encryption) + DPAPI-protected key:** Protects data at rest even on non-BitLocker home Windows PCs; adds OpenSSL/SQLCipher build maintenance and key-recovery obligations.
- **Status:** Open. No encryption is claimed or enabled in Phase 1.

## 2. Inventory Valuation Method
- **FIFO (First-In, First-Out):** Accurate physical cost layering for perishable/batch goods; higher computation complexity for purchase/customer returns and offline multi-device sync order.
- **Weighted Average Cost (WAC):** Simpler running average calculation, lower storage footprint; sensitive to retroactive backdated purchase entries during offline sync.
- **Schema Readiness:** `stock_movements.unit_cost_minor` and `sale_items.unit_cost_snapshot_minor` support either method cleanly.
- **Status:** Open.

## 3. Negative Stock Policy
- **Strict Prevention:** Blocks sales when `on_hand_scaled < sale_qty`; risks blocking real counter sales if stock counts lag or during offline multi-device sales.
- **Permission-Controlled Override:** Manager/Owner role can override with an audit log entry.
- **Allow With Warning:** Always completes counter sale, flags negative balance for reconciliation (aligns best with offline multi-device sync).
- **Schema Readiness:** `stock_balances.on_hand_scaled` intentionally omits `CHECK (on_hand_scaled >= 0)` so the domain policy can be enforced cleanly once approved.
- **Status:** Open.
