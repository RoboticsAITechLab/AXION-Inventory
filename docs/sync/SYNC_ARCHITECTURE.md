# Synchronization Architecture

Cloud synchronization in AXION Inventory is **strictly optional** and built on an **offline-first, event-driven transactional outbox** design. Local writes always commit immediately to SQLite and never wait on the network.

---

## 1. Design Goals

1. **Zero offline degradation:** Desktop works identically whether disconnected for 5 minutes or 5 months.
2. **At-least-once safe delivery:** Network retries never duplicate sales, payments, or stock movements.
3. **No silent inventory loss:** Naive Last-Write-Wins (LWW) is forbidden for stock quantities and financial records.
4. **Incremental bandwidth efficiency:** Devices exchange only new events since their last committed cursor.
5. **Explicit conflict visibility:** Business-rule conflicts (such as multi-device overselling) are preserved for merchant reconciliation, never dropped.

---

## 2. End-to-End Sync Flow

```mermaid
sequenceDiagram
    participant UI as Axion.Desktop (WPF)
    participant Core as axion-domain / axion-storage
    participant DB as Local SQLite (WAL)
    participant Worker as axion-sync-client
    participant API as axion-cloud-api (Axum)
    participant PG as PostgreSQL (RLS)

    UI->>Core: FinalizeSaleCommand
    Core->>DB: BEGIN IMMEDIATE
    Core->>DB: Insert sales, sale_items, stock_movements, payments, audit_logs
    Core->>DB: Insert sync_outbox (event_id=UUIDv7, idempotency_key, PENDING)
    Core->>DB: COMMIT
    Core-->>UI: Success (immediate local update)

    Note over Worker,API: Async, only when online & subscribed
    Worker->>DB: Select batch PENDING from sync_outbox ORDER BY seq_id
    Worker->>API: POST /v1/sync/push (batch + device_id + idempotency_keys)
    API->>PG: BEGIN + SET LOCAL app.current_tenant_id
    API->>PG: Deduplicate by idempotency_key, validate invariants, append global ledger
    API->>PG: Assign monotonic server_seq cursor + COMMIT
    API-->>Worker: Per-event ACK (ACCEPTED | DUPLICATE | REJECTED_INVARIANT)
    Worker->>DB: Mark ACKED / store REJECTED in sync_conflicts

    Worker->>API: GET /v1/sync/pull?cursor=<last_server_seq>&limit=200
    API->>PG: Fetch tenant events > cursor (excluding or tagged by device_id)
    API-->>Worker: Ordered events + next_cursor + has_more
    Worker->>DB: BEGIN IMMEDIATE: apply idempotently + update sync_cursors + COMMIT
```

---

## 3. Event Envelope Structure

Every outbox item and sync payload uses a versioned JSON envelope (defined in `shared/contracts/`):

| Field | Purpose |
|---|---|
| `schema_version` | Payload schema version (e.g., `1`) for forward/backward compatibility |
| `event_id` | Client-generated **UUIDv7** (time-ordered, globally unique) |
| `idempotency_key` | Unique key ensuring safe retries across dropped HTTP acknowledgements |
| `tenant_id` | Cloud tenant identifier (assigned when linked to cloud) |
| `device_id` | Originating installation UUIDv7 |
| `actor_user_id` | Local operator who initiated the action |
| `event_type` | e.g., `product.upserted`, `sale.finalized`, `stock.movement_recorded`, `payment.recorded`, `return.finalized` |
| `entity_type` / `entity_id` | Target aggregate type and UUIDv7 |
| `occurred_at_ms` | Local UTC epoch milliseconds (audit metadata; **not** used as sole ordering authority) |
| `base_version` | Expected aggregate version (used for optimistic concurrency on mutable metadata) |
| `payload` | Event-specific canonical JSON body (integer money, scaled integer quantities) |

---

## 4. Ordering & Cursors

- **Never rely on client wall-clock time** for global sync ordering (desktop PCs frequently have clock skew).
- **Local Outbox Ordering:** Strictly ordered by local SQLite auto-increment `seq_id`.
- **Cloud Pull Ordering:** Strictly ordered by PostgreSQL server-assigned monotonic `server_seq` (`BIGINT` / `GENERATED ALWAYS AS IDENTITY`).
- **Cursor Checkpointing:** `sync_cursors` is updated inside the **same SQLite transaction** that applies pulled remote events, preventing skipped or half-applied batches on crash.
- **Bootstrap / New Device Sync:** A newly linked device pulls from `cursor = 0` in paginated batches until caught up (`has_more = false`).

---

## 5. Idempotency & Retry Policy

- Cloud table `sync_events` enforces a unique constraint on `(tenant_id, idempotency_key)`.
- If a client retries a batch whose ACK was lost on the network, the server returns `DUPLICATE` with the original `server_seq` so the client marks its outbox row `ACKED` cleanly.
- **Transient Failures** (timeouts, HTTP `429`, `5xx`, offline): Exponential backoff with jitter (e.g., 5s → 15s → 60s → 5m → 30m max).
- **Permanent Client Errors** (e.g., revoked device `401`, expired subscription `402`, malformed schema `400`): Pause sync worker cleanly and surface a clear status badge in the desktop UI. Never loop aggressively.

---

## 6. Conflict Resolution Strategy (Domain-Specific)

Different entities require different conflict semantics:

| Entity Category | Examples | Sync Strategy | Conflict Handling |
|---|---|---|---|
| **Immutable Ledger / Financials** | `sales`, `sale_items`, `payments`, `returns`, `refunds`, `purchases`, `audit_logs` | **Append-only union** | No overwrite possible. Two offline sales on two devices both append with unique UUIDv7 IDs and device-prefixed document numbers. |
| **Inventory Stock** | `stock_movements` → `stock_balances` | **Commutative delta ops** | Devices sync *signed deltas* (`-2`, `+10`), never absolute totals (`stock = 8`). Server sums deltas globally. If combined stock goes negative (oversell while offline), the sale is **preserved** (real money changed hands!) and flagged in `sync_conflicts` for manager reconciliation/adjustment. |
| **Mutable Catalog & Parties** | `products`, `categories`, `customers`, `suppliers` | **Optimistic versioned upsert + field merge** | Compare `base_version`. Non-overlapping field edits auto-merge. Same-field conflicts default to **server-accepted latest commit** with the losing edit preserved in `sync_conflicts` + audit log so staff can review (e.g., price edits). |
| **Settings & Sequences** | `business_settings` | **Versioned LWW with audit** | Latest server-committed update wins for global store metadata; `document_sequences` remain **per-device** so they never conflict. |

### Why Negative Stock Is Flagged, Not Deleted
In real retail stores, if Cashier A and Cashier B both sell the last item offline, the customer has already paid and walked out with the product. Rejecting and erasing the finalized sale record would break cash-drawer reconciliation and accounting. Preserving the immutable sale and surfacing an **Oversell / Stock Reconciliation Alert** matches real-world accounting discipline.

---

## 7. Sync Observability in Desktop UI

Merchants see a minimal, clear status indicator in the desktop status bar:
- **Offline (Local Mode)** — normal for unsubscribed or offline shops.
- **Synced** — timestamp of last successful push/pull + pending count `0`.
- **Syncing…** — active batch count.
- **Attention Needed** — count of `sync_conflicts` or paused reason (auth expired, subscription inactive, network error).
