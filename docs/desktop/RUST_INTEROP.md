# Rust Interoperability (`Axion.Interop`)

- Uses source-generated `[LibraryImport("axion_core", EntryPoint = "axion_abi_version")]` with `CallConvCdecl`.
- Raw P/Invoke method `NativeMethods.GetAbiVersion()` is `internal` (satisfies `CA1401`).
- Public facade `CoreNativeBridge.CheckRuntime()` catches `DllNotFoundException`, `BadImageFormatException`, and `EntryPointNotFoundException` safely, returning a structured `CoreRuntimeStatus` record with:
  - `IsAvailable`
  - `IsCompatible` (verified against `ExpectedAbiVersion = 1`)
  - `AbiVersion` / `ExpectedAbiVersion`
  - `ProcessArchitecture`
  - `DiagnosticMessage`
- If `axion_core.dll` is missing or incompatible, the desktop shell opens gracefully and surfaces the diagnostic in **Settings → Rust Core Runtime Diagnostics** and the header badge tooltip.
- Zero SQLite access exists anywhere in C#.
