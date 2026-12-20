# Windows Trust, Code Signing & Update Architecture

This document defines the Authenticode code-signing, release integrity, Microsoft Defender / SmartScreen trust, and secure auto-update architecture for **AXION Inventory**, specifically accounting for **India-based commercial distribution**.

> **Scope:** Research and architecture only. No certificates are purchased and no signing keys are provisioned in this phase.

---

## 1. Critical Research Finding: India-Based Code Signing

Verified against official Microsoft Learn and CA/Browser Forum documentation:

1. **Azure Artifact Signing (formerly Trusted Signing) Is Unavailable for India Public Trust:**
   - Official Microsoft Learn prerequisites explicitly exclude **India** from Public Trust identity validation for both organizations and individuals (Public Trust currently covers US, Canada, EU, UK, Australia, New Zealand, Japan, South Korea, Singapore, Switzerland, Norway, and Israel for organizations; US/Canada only for individuals).
   - *Private Trust* has no geographic restriction, **but is NOT publicly trusted by Windows SmartScreen** for external customers.
2. **CA/Browser Forum Hardware Key Requirements (Effective June 1, 2023):**
   - Under CA/Browser Forum Baseline Requirements for Publicly-Trusted Code Signing Certificates (Ballots CSC-13/CSC-17 and subsequent updates), **both OV and EV** private keys must be generated, stored, and used inside a qualifying **hardware cryptographic module** so keys are non-exportable.
   - Permitted compliance benchmarks include **FIPS 140-2 Level 2 or higher**, **Common Criteria EAL 4+ (or equivalent)**, CA-supplied compliant hardware tokens, cloud-based HSM signing services, or (for certain non-EV scenarios) a TPM with cryptographic key attestation.
   - *Important precision:* Not every permitted physical USB token route is exclusively defined by a FIPS badge alone—some rely on Common Criteria EAL 4+ or equivalent CA-approved hardware assurance. Always confirm the exact CA-approved token/module model before purchase.
   - Traditional exportable `.pfx`/`.p12` software certificates are **no longer issued** by publicly trusted CAs.
3. **Indian CCA DSCs Are NOT Valid for Windows Authenticode:**
   - Digital Signature Certificates (DSCs) issued under India's Controller of Certifying Authorities (used for GST/MCA/income-tax portals) do **not** chain to the Microsoft Trusted Root Program and cannot satisfy Windows SmartScreen/Authenticode trust.

### India-Based OV CA Vendor Comparison (Proposed Evaluation)

All three CAs below issue publicly trusted OV certificates chaining to the Microsoft Trusted Root Program and support India-based organization validation (exact pricing, reseller GST invoicing, and token shipping times must be confirmed at purchase time):

| CA Vendor | India Eligibility & Validation | Key Storage & Signing Options | Best Fit / Trade-Offs |
|---|---|---|---|
| **DigiCert** | Supports Indian entities (incorporation, GST/PAN, callback vetting); strict validation | Physical USB token shipped to India, **DigiCert KeyLocker** (cloud HSM), or BYOHSM | Strongest enterprise tooling & CI/CD cloud signing (`KeyLocker`), highest annual cost |
| **Sectigo** | Supports Indian entities directly and via authorized Indian resellers (helpful for GST invoicing) | Physical USB token shipped to India, partner cloud-signing options, or BYOHSM | Most cost-effective entry point for independent vendors & small teams; straightforward OV process |
| **GlobalSign** | Supports Indian entities with structured corporate compliance checks | Physical USB token shipped to India, GlobalSign cloud signing, or external HSM | Mature enterprise root trust; mid-to-high pricing depending on bundle |

### Proposed Phased Key-Storage Strategy
- **Initial Release (Proposed — Pending CA Approval):** Select a CA-approved **physical hardware USB token** *only after* verifying India delivery/customs timelines and organization validation approval with the chosen CA. Store the token physically disconnected from build hosts outside active signing sessions.
- **Future Migration to Cloud HSM:** As release cadence grows, migrate the OV signing key to a **Cloud HSM** (e.g., CA-managed cloud signing such as DigiCert KeyLocker, or an independent FIPS/CC-qualified Cloud HSM) using OIDC-federated CI/CD pipelines for unattended, audited, tag-gated signing without customs/shipping delays or manual PIN entry.

> **Alternative Path:** Distributing an MSIX package through the **Microsoft Store** handles signing automatically at no certificate cost, though it is separate from direct Etsy installer downloads.

---

## 2. What Must Be Signed (Authenticode Coverage)

Every executable PE binary distributed to customers must be Authenticode-signed:

1. **Rust Native Library:** `axion_core.dll` (and any future native `.dll` dependencies we compile)
2. **Desktop Executables & Assemblies:**
   - `Axion.Desktop.exe`
   - `Axion.Desktop.dll`
   - `Axion.Interop.dll`
   - `Axion.Services.dll`
3. **Third-Party Unsigned Binaries:** Audit bundled dependencies; leave already-valid Microsoft/vendor signed binaries untouched.
4. **Installer & Uninstaller:**
   - Uninstaller executable (must be signed **before** bundling into the installer)
   - Final setup executable (e.g., `AXION-Inventory-Setup-x.y.z.exe` or `.msix`)

### Signing Order (Mandatory)
```text
1. Compile Rust release binary (axion_core.dll)
2. Build & publish .NET 10 LTS desktop binaries (Axion.Desktop.exe + Axion.*.dll)
3. Sign all inner binaries (.dll and .exe) in deterministic order
4. Verify signatures on all inner binaries
5. Package installer (Inno Setup / WiX / MSIX), signing uninstaller if generated
6. Sign final installer package
7. Verify final installer signature + generate SHA-256 manifest & SBOM
```

---

## 3. Authenticode & RFC 3161 Timestamping Standard

Microsoft deprecates SHA-1 for code signing. All signatures must use **SHA-256 file digests** and **RFC 3161 SHA-256 timestamps** so signed binaries remain trusted **even after the OV certificate expires**:

```text
signtool sign /fd SHA256 /tr <RFC3161_TIMESTAMP_URL> /td SHA256 /d "AXION Inventory" /du "https://<official-domain>" <target_file>
```

Verification command (run automatically in CI/release scripts after every sign step):
```text
signtool verify /pa /v <target_file>
```

*Note: If a timestamp server is temporarily unreachable, retry with a fallback CA RFC 3161 URL—never ship an untimestamped release binary.*

---

## 4. Release Artifact Integrity & Signing Automation

### Reproducible, Auditable Release Pipeline
1. **Isolated Trigger:** Signing executes **only** on protected Git release tags (`v*.*.*`) approved by maintainer review—never on pull requests or developer laptops' unverified builds.
2. **Least-Privilege Access:** Cloud HSM credentials / signing tokens use short-lived OIDC federation (no long-lived static secrets in CI).
3. **Build Checksums & Manifest (`SHA256SUMS.txt`):** Generate SHA-256 digests for every shipped `.dll`, `.exe`, and installer. Sign the release manifest with a dedicated **Ed25519 Release Signing Key** (separate from the OV cert and license signing key).
4. **SBOM (Software Bill of Materials):** Emit CycloneDX/SPDX manifests for both Cargo (`core/`) and NuGet (`desktop/`) dependencies archived with every release tag for vulnerability tracking and supply-chain transparency.
5. **Immutable Release Storage:** Store signed artifacts and checksums in versioned object storage / GitHub Releases—never overwrite a previously published version tag.

---

## 5. Windows Defender, SmartScreen & False-Positive Handling

### Understanding SmartScreen Behavior on OV Certificates
- SmartScreen evaluates **both** Publisher Reputation and File Hash Reputation.
- A **newly issued OV certificate** starts with minimal reputation, and **every newly compiled binary version** starts with zero file-hash reputation.
- Early Etsy/direct customers may temporarily see *"Windows protected your PC"* until sufficient clean downloads accumulate under the **same consistent OV publisher identity**.
- **Do not** rotate CAs or publisher names unnecessarily—consistency preserves accumulated reputation.

### Reducing Antivirus False Positives
1. **Always sign inner DLLs (`axion_core.dll`) AND the installer**—unsigned native DLLs dropped by installers heavily trigger heuristic alerts.
2. **Avoid packers/obfuscators** (e.g., UPX) and invasive DRM/anti-debug hooks.
3. **Populate full PE version metadata** (`CompanyName`, `ProductName`, `FileDescription`, `FileVersion`, `Copyright`) on both Rust (`winres` / RC) and .NET assemblies.
4. **Do not self-modify executables** at runtime or execute hidden PowerShell/cmd scripts from the installer.

### False-Positive Remediation Playbook
If Microsoft Defender flags any release build (e.g., heuristic `Wacatac` / `Sabsik` / PUA):
1. Reproduce the detection on a clean Windows VM with current Defender definitions and capture the exact SHA-256 hash and detection name.
2. Submit the signed file directly to the **Microsoft Security Intelligence File Submission Portal**:
   - https://www.microsoft.com/en-us/wdsi/filesubmission
   - Select **"Software developer"** profile and note it is a false positive for a newly signed commercial release.
3. Track the submission ID and verify clearance after Defender signature update.
4. Archive the submission record with the release notes; proactively submit major new releases *before* wide customer rollout if detections occur.

---

## 6. Secure Update Verification & Rollback Strategy

### Staged Update Architecture
Updates are downloaded **separately** from the running app (via HTTPS) and never executed blindly:

1. **Signed Update Manifest:** App fetches `latest.json` containing `{ version, min_os, download_url, sha256, size_bytes, ed25519_signature, release_notes_url, schema_version }`.
2. **Dual Verification Before Execution:**
   - Verify the manifest's **Ed25519 signature** using an embedded release-verification public key.
   - Verify the downloaded installer's **SHA-256 digest** matches the manifest.
   - Verify Windows **Authenticode signature & publisher thumbprint/subject** via WinTrust API matches AXION's expected publisher identity.
3. **Pre-Update Database Safety Snapshot:**
   - Before invoking the installer, `axion-storage` creates a verified `VACUUM INTO` snapshot of the local SQLite database tagged `pre-update-vX.Y.Z.db` so data can always be restored if anything fails.
4. **Atomic Install & Rollback:**
   - Gracefully flush/checkpoint WAL and close `Axion.Desktop` before applying the update.
   - If the updater fails mid-install, abort cleanly and leave the previous installed version intact.
   - On first launch after update, run a health check (DB open + migration + `quick_check`). If migration fails, roll back to the `pre-update` backup snapshot and present a clear recovery dialog with support bundle export.
5. **No Forced Surprise Upgrades:** Retail POS terminals should download updates in the background and prompt merchants to install **outside active billing hours** (never forcibly restart mid-sale).

---

## 7. Unresolved Commercial & Operational Decisions

| ID | Decision | Options to Confirm |
|---|---|---|
| **T-01** | **OV CA Vendor Selection (India)** | **Open (Evaluating):** DigiCert vs Sectigo vs GlobalSign — compare India verification turnaround, GST-compliant invoicing, token shipping, and renewal cost |
| **T-02** | **Hardware Key Storage Model** | **Proposed:** Select initial CA-approved physical USB token *only after CA approval*; plan future migration to **Cloud HSM** for automated CI/CD signing |
| **T-03** | **Update Framework** | **Open:** Velopack (modern signed updates + delta packages) vs Inno Setup + custom verified downloader vs MSIX Store/App Installer |
| **T-04** | **Microsoft Store Dual-Channel** | **Open:** Direct Etsy installer only vs also publishing a Microsoft Store MSIX listing (free Microsoft signing & SmartScreen reputation boost) |
| **T-05** | **Legal Entity Registration for OV Verification** | **Open (Legal/CA):** Private Limited / LLP / Registered Sole Proprietorship documentation required by CA organization validation in India |

---

## 8. Official References

- Microsoft Learn — [Artifact Signing (Trusted Signing) Prerequisites & Supported Regions](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)
- Microsoft Learn — [SignTool Reference (`/fd`, `/tr`, `/td`)](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)
- Microsoft Learn — [Microsoft Defender SmartScreen Overview](https://learn.microsoft.com/en-us/windows/security/operating-system-security/virus-and-threat-protection/microsoft-defender-smartscreen/)
- Microsoft Security Intelligence — [File Submission Portal (Software Developers)](https://www.microsoft.com/en-us/wdsi/filesubmission)
- CA/Browser Forum — [Baseline Requirements for Code Signing Certificates](https://cabforum.org/working-groups/code-signing/requirements/)
