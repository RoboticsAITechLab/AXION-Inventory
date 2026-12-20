# Commercial Licensing Architecture

This document defines the production-grade licensing architecture for **AXION Inventory**: a **one-time perpetual desktop license** paired with an **optional recurring cloud subscription**, supporting secure offline verification without embedding private signing keys in the desktop binary.

> **Scope:** Architecture design only. No real license keys, keypairs, or licensing servers are created or deployed during this phase.

---

## 1. Clear Separation of Four Distinct Concerns

Commercial software teams frequently conflate trust, malware, reputation, and licensing. AXION Inventory enforces strict separation:

| Concern | Question Answered | Mechanism | Owned By |
|---|---|---|---|
| **1. Code Signing** | *Who published this binary, and was it tampered with since signing?* | Authenticode X.509 **OV Certificate** (Microsoft Trusted Root CA) + RFC 3161 timestamp | Build/Release Pipeline |
| **2. Malware Detection** | *Does this binary exhibit malicious signatures or behaviors?* | Microsoft Defender Antivirus / heuristic & cloud ML scanning | Microsoft Defender / WDSI |
| **3. Publisher Reputation** | *Has this publisher/file hash earned sufficient global trust history?* | Windows Defender SmartScreen telemetry across downloads & executions | Microsoft SmartScreen |
| **4. Product Licensing** | *Has this customer paid for this edition, device count, or cloud tier?* | **Ed25519-signed offline license token** + optional cloud entitlement API | AXION Licensing Service |

*A valid Authenticode certificate does **not** grant licensing rights, guarantee zero false positives, or immediately silence SmartScreen on a brand-new binary.*

---

## 2. Commercial Model Overview (Proposed Product Decisions)

> **Status:** Proposed product decisions finalized at the architecture level. None of these workflows or services are implemented or deployed yet.

| Offering | Billing | Core Capabilities | Offline Guarantee |
|---|---|---|---|
| **AXION Desktop License (Professional)** | **One-time purchase** (Etsy / direct) | Single perpetual **Professional** edition; **maximum 2 registered PCs per business**; full local inventory, billing, purchases, returns, reporting, local backups | Works **indefinitely offline** with a valid signed offline license token |
| **AXION Cloud Subscription** *(Optional)* | **Recurring** (monthly / annual) | Automated cloud backup, incremental multi-device sync, remote device management | Strictly opt-in; **expiry never deletes or locks local business data** |

### Two Independent Entitlements
Desktop license entitlement (`desktop_perpetual`) and cloud subscription entitlement (`cloud_sync`) are evaluated **independently**:
- A customer with a valid perpetual `desktop_perpetual` license and **no** `cloud_sync` subscription retains 100% local functionality.
- If `cloud_sync` expires or fails payment, cloud sync and cloud backup pause gracefully and display a non-blocking banner. Local SQLite reads, writes, sales, billing, printing, local backups, and **local data export** remain fully accessible.

---

## 3. Cryptographic Architecture (No Private Keys in Client)

### Asymmetric Signing (`Ed25519`)
- **Signing Private Key:** Stored **only** on the server side inside a protected secrets manager / HSM (never checked into Git, never shipped in the desktop installer, never accessible to client code).
- **Verification Public Key(s):** Embedded as read-only constants inside `axion-domain` (Rust) as a small **key ring** indexed by `kid` (Key ID), allowing seamless key rotation without breaking already-issued offline licenses.
- **Why Ed25519:** Compact 64-byte signatures, fast deterministic verification, strong security margin, native Rust ecosystem support (`ed25519-dalek` or equivalent at implementation time), and zero risk of client-side key extraction enabling forged licenses.

> **Important Security Reality:** Embedding a public key prevents *forging* valid license tokens for arbitrary machines or tiers. It cannot mathematically prevent an attacker with a debugger from patching the client's local `if is_licensed` check. Avoid invasive, fragile DRM/anti-tamper drivers that trigger antivirus false positives; prioritize honest customer UX, clean auditability, and cloud-side enforcement for paid cloud features.

---

## 4. License Key, Account & Device Model

### 4.1 Entities (Conceptual — Server Side)
- **`customer_accounts`**: Customer email (verified), display name, purchase source (`ETSY`, `DIRECT`), order reference.
- **`licenses`**: Unique `license_id` (UUIDv7), human-readable `license_key` (e.g., `AXION-XXXX-XXXX-XXXX-XXXX`, high-entropy Base32 Crockford with checksum digit, avoiding ambiguous chars `0/O/1/I`), `account_id`, `edition`, `max_devices` (configurable integer, e.g., `1`, `2`, `5`), `major_version_scope` (e.g., `1.x` or lifetime updates), `status` (`ACTIVE`, `SUSPENDED`, `REFUNDED_REVOKED`).
- **`license_activations`**: `activation_id`, `license_id`, `device_id` (installation UUIDv7), `device_fingerprint_hash` (salted/hashed stable hardware summary), `device_label` (e.g., *"Counter PC 1"*), `activated_at`, `last_seen_at`, `deactivated_at` (nullable).
- **`cloud_subscriptions`**: Separate entitlement linked to `account_id` (`plan`, `status` [`ACTIVE`, `PAST_DUE`, `CANCELLED`, `EXPIRED`], `current_period_end`, `max_sync_devices`, `grace_until`).

### 4.2 Device Fingerprint Hygiene
- Combine coarse, privacy-preserving Windows machine identifiers (e.g., `MachineGuid` + primary disk/BIOS serial hashed with SHA-256 + app salt) rather than raw MAC addresses or USB serials that change on dock/Wi-Fi swaps.
- Hash the fingerprint before sending to the server—never transmit raw hardware serials in plaintext.
- Allow tolerant matching or self-service reactivation so legitimate Windows updates or SSD upgrades do not trap paying merchants.

---

## 5. Offline License Token Format

When a device activates (or receives a manually imported offline activation file), the licensing service issues a compact, **Ed25519-signed license token** (e.g., canonical JSON payload + signature wrapped in Base64url or COSE/JWS-style envelope):

| Field | Purpose |
|---|---|
| `token_version` | Schema version (e.g., `1`) |
| `kid` | Public key ID used to verify the signature |
| `license_id` | Server-assigned UUIDv7 |
| `activation_id` | Specific device seat binding |
| `edition` | e.g., `STANDARD`, `PRO` |
| `max_version` | Highest major version covered (e.g., `1.x`, or `null` for lifetime) |
| `device_id` | Installation UUIDv7 |
| `device_fp_hash` | Bound device fingerprint hash |
| `issued_at` | UTC epoch timestamp |
| `offline_grace_until` | `null` for pure perpetual offline, or optional periodic check-in timestamp if configured by policy |
| `features` | Explicit entitlement flags (e.g., `["local_core", "multi_user"]`) |

### Local Storage & Validation
- Store the signed token protected via **Windows DPAPI (`DataProtectionScope.CurrentUser`)** or inside the local app data store alongside a backup copy in `business_settings` so backups reflect license state without exposing account credentials.
- Validate strictly inside `axion-domain` (Rust) on startup and before gated actions:
  1. Look up embedded public key matching `kid`.
  2. Verify Ed25519 signature over canonical payload bytes.
  3. Verify `device_id` and `device_fp_hash` match the current machine.
  4. Verify `edition` / `max_version` covers the running binary.
  5. If network is unreachable or licensing servers are down: **continue working normally** under the valid local token. Never fail closed on transient network failure.

### Clock-Tamper Handling (Pragmatic)
- Store a local monotonic `last_verified_utc` watermark inside SQLite. If the system clock appears to jump backwards drastically, log a diagnostic warning rather than silently breaking a legitimate merchant whose CMOS battery died or timezone changed. Strict expiry applies only to **cloud subscriptions**, enforced server-side.

---

## 6. Activation, Recovery, Deactivation & Transfer Flows

```mermaid
sequenceDiagram
    participant User as Merchant
    participant App as Axion.Desktop / axion-domain
    participant Lic as Licensing API (Server)
    participant HSM as Server Ed25519 Signing Key

    User->>App: Enter License Key (from Etsy order)
    App->>App: Generate/read device_id + hashed fingerprint
    App->>Lic: POST /v1/licenses/activate (key, device_id, fp_hash, label)
    Lic->>Lic: Verify key status & active seats < max_devices
    Lic->>HSM: Sign canonical license token payload
    HSM-->>Lic: Ed25519 signature + kid
    Lic-->>App: Signed Offline License Token
    App->>App: Verify signature with embedded public key & persist via DPAPI
    App-->>User: Activated (works fully offline thereafter)
```

### 6.0 Etsy Purchase Verification & Key Issuance (Proposed)
- **Initial Launch (Manual Verification):** After a verified Etsy order payment, the seller verifies the order ID and buyer email manually and issues a unique `AXION-...` license key linked to the customer's account.
- **Future Automation (Etsy Seller API):** Planned future integration with the Etsy Seller API to automate order payment verification and unique license issuance.
- **Zero Client Key Exposure:** Regardless of manual or automated issuance, the Ed25519 private signing key **never** leaves the server/HSM and is never embedded in the desktop client.

### 6.1 Air-Gapped / Strictly Offline Activation (Fallback)
For retail PCs with no internet access:
1. App exports a tiny **Activation Request File** (`axion-request.json` containing `license_key`, `device_id`, `fp_hash`, `device_label`).
2. Merchant uploads it from a phone or another PC on the self-service portal.
3. Portal validates seat limit and offers a downloadable **Signed License File** (`axion-license.lic`).
4. Merchant imports `axion-license.lic` into AXION Inventory; verified offline using the embedded Ed25519 public key.

### 6.2 Deactivation, Transfer Limits & Hardware-Failure Recovery
- **Seat Policy (Proposed):** Each perpetual **Professional** license permits a maximum of **2 registered PCs per business**.
- **Normal Transfer:** Merchant clicks *"Deactivate This Device"* in Settings → app notifies licensing API to mark seat `deactivated_at`, removes local token (leaving **all business data untouched**), and frees the seat immediately for the new PC.
- **Self-Service Device Management & Transfer Portal:** Merchant logs into the account portal (email magic link / OTP) to view registered PCs, deactivate old machines, and transfer seats.
- **Self-Service Transfer Limits & Manual Recovery:** Self-service remote transfers are rate-limited (e.g., max 2 remote resets per 90 days) to curb abuse. For genuine **hardware failure** (dead motherboard/SSD) exceeding the self-service limit, merchants request a manual support review using their purchase email and Etsy order receipt ID.
- **Account Recovery:** Lost license keys are recovered via verified purchase email + Etsy order receipt ID on the account portal.
- **Refund / Chargeback Revocation:** Server marks `license.status = REFUNDED_REVOKED`, blocking future activations, cloud sync, and updates. Existing offline local business data remains readable/exportable for legal accounting retention (see unresolved policy decision **L-03**).

### 6.3 Cloud Subscription Expiry, Grace Period & Deletion Policy (Proposed)
Cloud subscription expiry affects **only** `cloud_sync`—never `desktop_perpetual` or local SQLite data:
1. **Pre-Expiration Notifications:** Send automated reminders before renewal/expiry (proposed schedule: **14 days**, **7 days**, and **1 day** before expiration, plus an expiry notice).
2. **At Expiration:** Cloud sync and automated cloud backup **pause immediately**. The desktop app continues full local operation with a non-blocking status banner.
3. **30-Day Cloud-Data Grace Period (Proposed):** Existing cloud-hosted backups and sync history are retained read-only for **30 days** post-expiration.
   - During the grace period, merchants can **export their cloud data** or **renew their subscription** to immediately resume sync without re-uploading everything.
4. **Post-Grace Deletion Policy:** Send final warnings before the 30-day grace window closes (e.g., **7 days** and **1 day** prior to deletion). After the grace period expires without renewal, cloud-hosted backups/sync data are permanently purged per legal/privacy policy (local SQLite databases on customer PCs are **never** touched or deleted).

---

## 7. Unresolved Commercial & Legal Decisions

| ID | Decision | Status / Options to Confirm |
|---|---|---|
| **L-01** | **Etsy Key Delivery Workflow** | **Proposed:** Initial manual verification + future Etsy Seller API automation (webhook/polling details & SLA to finalize before Phase 3) |
| **L-02** | **Upgrade & Major Version Policy** | **Open:** Perpetual v1.x (paid major upgrades to v2.0) vs lifetime free updates for early buyers |
| **L-03** | **Refund / Revocation Behavior** | **Open:** Soft read-only/export mode vs blocking new invoices after refund confirmation (accounting data must stay exportable) |
| **L-04** | **Seat Limits & Pricing Tiers** | **Proposed:** One perpetual **Professional** license with max **2 registered PCs per business** (pricing & extra-seat add-ons open) |
| **L-05** | **Self-Service Portal Hosting** | **Open:** Part of `axion-cloud-api` web portal vs third-party MoR/licensing backend (e.g., Keygen, Lemon Squeezy, Paddle) |
| **L-06** | **Offline Check-In Policy** | **Open:** Pure perpetual offline token (zero forced phone-home — best for Etsy trust) vs optional annual refresh |
| **L-07** | **EULA, Privacy Policy & GST/Tax Compliance (India)** | **Open (Legal/CA):** Indian GST applicability for digital software sales via Etsy, EULA jurisdiction, DPDP Act/GDPR data-retention & cloud deletion wording |
