# Coding Standards

## Rust (`core/`)
- **Edition:** Rust `2024` (pinned in `core/Cargo.toml`).
- **Formatting:** Enforced via `cargo fmt --all -- --check` using `core/rustfmt.toml`.
- **Linting:** `cargo clippy --workspace --all-targets -- -D warnings`.
- **Denied by default:** `unsafe_code`, `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, `clippy::todo`, `clippy::unimplemented`.
- **FFI Exceptions:** Any `unsafe` attribute/block (e.g., `#[unsafe(no_mangle)]` in `axion-ffi`) requires an explicit `#[allow(unsafe_code)]` with a `# Safety` doc comment explaining why it is sound.
- **Panic Safety:** Every exported `extern "C"` function must wrap execution in `std::panic::catch_unwind`. Panics must never unwind across the C ABI boundary.

## .NET / C# (`desktop/`)
- **Target:** `net10.0-windows` (.NET 10 LTS pinned via `global.json`).
- **Project defaults (`desktop/Directory.Build.props`):**
  - `Nullable = enable`
  - `LangVersion = latest`
  - `TreatWarningsAsErrors = true`
  - `Deterministic = true`
  - `AnalysisLevel = latest-recommended`
  - `EnforceCodeStyleInBuild = true`
- **Interop (`Axion.Interop`):** Raw `[LibraryImport]` P/Invoke methods must be `internal` (satisfies `CA1401`), exposed through a clean `public` managed facade (`CoreNativeBridge`).
- **WPF (`Axion.Desktop`):** No business logic or database access inside XAML code-behind or views. Future features use MVVM (`CommunityToolkit.Mvvm`).

## Git & Collaboration
- **Line endings:** LF by default, CRLF for Windows PowerShell/batch scripts (enforced via `.gitattributes`).
- **Commit style:** Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `ci:`, `test:`, `refactor:`).
- **Branching:** Keep `main` always buildable; submit changes via feature branches and pull requests passing CI checks.
- **Dependency Auditing:** Run `cargo audit` (once installed) for Rust dependencies and `dotnet list package --vulnerable` when external NuGet packages are introduced.
- **Secure Logging:** Never log passwords, license keys, API tokens, or customer PII.
