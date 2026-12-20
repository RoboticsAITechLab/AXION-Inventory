# Technology Evaluation & Research Findings

This document evaluates every proposed technology for **AXION Inventory** against official documentation and commercial Windows desktop constraints, documenting both justifications and viable alternatives. No unverified benchmarks or invented performance claims are included.

---

## 1. C# / .NET 10 LTS (Desktop Host & Application Shell)

- **Verdict:** **Approved**
- **Official Evidence:**
  - .NET 10 is an official Microsoft **Long-Term Support (LTS)** release with a 3-year support lifecycle, bringing runtime/JIT improvements and modern C# tooling ([Microsoft Learn — .NET 10](https://learn.microsoft.com/dotnet/)).
  - Supports `[LibraryImport]` compile-time source-generated P/Invoke, improving safety and startup efficiency over legacy `[DllImport]` ([Microsoft Learn — Interop](https://learn.microsoft.com/dotnet/standard/native-interop/pinvoke)).
  - `CommunityToolkit.Mvvm` uses C# source generators (`[ObservableProperty]`, `[RelayCommand]`) to eliminate MVVM boilerplate without reflection overhead ([Microsoft Learn — MVVM Toolkit](https://learn.microsoft.com/dotnet/communitytoolkit/mvvm/)).
- **Alternatives Considered:**
  - **C++ / Win32 / Qt:** Maximum native control, but significantly slower UI development velocity and higher memory-safety risk for business forms/grids.
  - **TypeScript / Electron:** Fast UI iteration and cross-platform, but high memory footprint and indirect OS printing/hardware access for budget retail PCs.
- **Why Chosen:** Best balance of native Windows performance, rapid business-UI development, mature DI/hosting/logging ecosystem, and 3-year LTS stability.

---

## 2. WPF (Windows Presentation Foundation)

- **Verdict:** **Approved**
- **Official Evidence:**
  - WPF remains actively supported on modern .NET 10 LTS for Windows desktop applications, preserving XAML data binding, UI virtualization for large product catalogs, and direct access to Win32/printing APIs ([Microsoft Learn — WPF](https://learn.microsoft.com/dotnet/desktop/wpf/)).
- **Alternatives Considered:**
  - **WinUI 3:** Modern Fluent Design visuals, but heavier unpackaged distribution friction, less mature data-grid/printing ecosystem, and stricter Windows version coupling.
  - **Avalonia UI:** Strong cross-platform XAML option if macOS/Linux becomes a requirement. Slightly smaller Windows-specific printing/POS ecosystem than WPF.
  - **Tauri (Rust + Web UI):** Lightweight binary and native Rust integration, but complex business data grids, keyboard-first POS workflows, and raw Windows receipt printing are generally less ergonomic in WebView2 than native WPF controls.
- **Trade-off Accepted:** WPF ties the UI layer to Windows. Because core business logic and persistence live in Rust (`axion-domain`, `axion-storage`), a future non-Windows client could reuse the entire core engine.

---

## 3. Rust Core Engine (`axion-domain`, `axion-storage`, `axion-sync-client`, `axion-ffi`)

- **Verdict:** **Approved (with explicit boundary discipline)**
- **Official Evidence:**
  - Rust provides compile-time memory safety, affine ownership, zero garbage collection pauses, and strict algebraic error handling (`Result<T, E>`) ([The Rust Book](https://doc.rust-lang.org/book/)).
  - Cargo workspaces support clean multi-crate separation between pure domain logic, persistence, sync, and FFI (`-sys` / `ffi` separation pattern) ([Cargo Book — Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html)).
- **Critical Evaluation — When Pure C# Would Be Better:**
  - For a solo C#-only developer or a very simple single-table CRUD app, adding Rust increases build complexity (two toolchains: .NET SDK + Cargo/MSVC), complicates debugging across the FFI boundary, and adds marshaling boilerplate.
- **Why Rust Is Justified for AXION Inventory:**
  1. **Shared domain invariants** between desktop and cloud (`axion-domain` reused by `axion-cloud-api`), preventing drift in tax, discount, ledger, and sync rules.
  2. **Deterministic integer arithmetic & memory safety** for financial/inventory core.
  3. **Single-writer embedded SQLite ownership** cleanly isolated from the UI runtime.
  4. **Lower reverse-engineering surface** for proprietary business rules compared to pure managed IL assemblies (though not a substitute for licensing security).

---

## 4. C ABI (`extern "C"`) for C# ↔ Rust Interoperability

- **Verdict:** **Approved**
- **Official Evidence:**
  - The Rustonomicon documents `extern "C"`, `#[no_mangle]`, and strict ownership/safety requirements across FFI boundaries, emphasizing that unwinding a Rust panic across FFI is Undefined Behavior and must be intercepted with `std::panic::catch_unwind` ([The Rustonomicon — FFI](https://doc.rust-lang.org/nomicon/ffi.html)).
  - `.NET` `SafeHandle` guarantees deterministic native resource cleanup even during unexpected disposal paths ([Microsoft Learn — `SafeHandle`](https://learn.microsoft.com/dotnet/api/system.runtime.interopservices.safehandle)).
  - Tools like `csbindgen` can auto-generate matching C# P/Invoke declarations from annotated Rust exports, eliminating manual signature drift.
- **Alternatives Considered:**
  - **Localhost HTTP/gRPC sidecar process:** Easier debugging, but adds process lifecycle management, local firewall prompts, port collisions, and unnecessary security surface (local port exposure) for a desktop app.
  - **C++/CLI bridge:** Windows-only and adds a third language (C++), complicating maintenance.
- **Why Chosen:** In-process C ABI has zero network ports, zero extra processes, strict handle ownership, and minimal overhead.

---

## 5. SQLite (Local Primary Database)

- **Verdict:** **Approved**
- **Official Evidence:**
  - **WAL mode** enables concurrent readers alongside a single writer without blocking each other ([SQLite — Write-Ahead Logging](https://www.sqlite.org/wal.html)).
  - **`STRICT` tables** (SQLite 3.37+) enforce strict column types and reject mismatched inserts with `SQLITE_CONSTRAINT_DATATYPE`, eliminating dynamic-typing bugs ([SQLite — STRICT Tables](https://www.sqlite.org/stricttables.html)).
  - **`PRAGMA foreign_keys = ON`** enforces referential integrity, and **must be executed on every connection** outside a transaction ([SQLite — Foreign Key Support](https://www.sqlite.org/foreignkeys.html)).
  - **`BEGIN IMMEDIATE`** acquires the write lock up front, avoiding mid-transaction `SQLITE_BUSY` upgrade failures.
  - **`VACUUM INTO`** and the **Online Backup API** produce transactionally consistent backups while the database is open, preserving metadata such as `PRAGMA user_version` and `application_id` ([SQLite — VACUUM](https://www.sqlite.org/lang_vacuum.html); note that `journal_mode` must be re-applied when opening a restored backup).
- **Alternatives Considered:**
  - **Embedded RocksDB / LMDB:** Fast KV stores, but lack SQL relational queries, ad-hoc reporting, foreign keys, and mature backup tooling required for billing/inventory.
  - **Local PostgreSQL server:** Heavy installer footprint, Windows service management headaches, and fragile upgrades for non-technical retail merchants.
- **Limitation Noted:** SQLite WAL mode requires a **local disk** and must never be stored on a shared network drive (SMB/NFS) or inside live cloud-sync folders (OneDrive/Dropbox) while open.

---

## 6. PostgreSQL (Optional Cloud Database)

- **Verdict:** **Approved**
- **Official Evidence:**
  - **MVCC** ensures readers never block writers and writers never block readers ([PostgreSQL — Concurrency Control](https://www.postgresql.org/docs/current/mvcc.html)).
  - **Row-Level Security (RLS)** enforces tenant isolation directly inside the database engine via per-table `USING` / `WITH CHECK` policies ([PostgreSQL — Row Security Policies](https://www.postgresql.org/docs/current/ddl-rowsecurity.html)).
  - **Exact Numeric Types:** `bigint` for exact minor-unit currency matching SQLite, and `numeric` where arbitrary precision is needed (e.g., tax rates/reports). The locale-dependent `money` type is explicitly **avoided** due to formatting and division caveats ([PostgreSQL — Numeric Types](https://www.postgresql.org/docs/current/datatype-numeric.html); [Monetary Types](https://www.postgresql.org/docs/current/datatype-money.html)).
- **Alternatives Considered:** MySQL/MariaDB (weaker native RLS support), MongoDB (poor fit for relational financial ledgers and ACID multi-row transactions).

---

## 7. Rust Axum + Tokio (Optional Cloud API)

- **Verdict:** **Approved**
- **Official Evidence:**
  - **Axum** runs directly on **Tokio** and **Tower**, supporting modular router composition (`Router::nest`), sub-state extraction via `FromRef`, and typed error responses via `IntoResponse` ([Docs.rs — Axum](https://docs.rs/axum/latest/axum/)).
  - Middleware composition via Tower (`HandleErrorLayer`, `ServiceBuilder`, tracing, timeouts, rate limiting) provides production-grade request handling without heavy framework magic.
- **Alternatives Considered:**
  - **ASP.NET Core Web API:** Excellent alternative, especially if the team shifts primarily to C#. Slightly higher baseline memory footprint than Rust, and would require duplicating/porting `axion-domain` invariants.
  - **Node.js / Fastify:** Faster initial prototyping, but weaker type/numeric guarantees and higher runtime overhead than Rust for long-running financial sync APIs.
- **Why Chosen:** Direct reuse of `axion-domain`, compile-time safety, predictable low resource usage for cost-sensitive SaaS hosting.

---

## 8. Summary Matrix

| Area | Decision | Confidence | Key Risk / Mitigation |
|---|---|---|---|
| Desktop Runtime | C# / .NET 10 LTS | High | Keep UI thin; leverage LTS window |
| UI Framework | WPF + MVVM Toolkit | High | Windows-only; mitigated by Rust core |
| Core Engine | Rust Workspace | High | Dual toolchain; mitigated by CI & narrow FFI |
| FFI Boundary | C ABI + `catch_unwind` | High | Memory/panic hazards; mitigated by `SafeHandle` + `csbindgen` |
| Local DB | SQLite (WAL + `STRICT`) | High | Network-drive hazard; enforce local app-data path check |
| Cloud DB | PostgreSQL (RLS) | High | Cross-tenant leak risk; mitigated by DB-level RLS + tests |
| Cloud API | Axum + Tokio | High | Async/SQLx learning curve; mitigated by modular templates |
