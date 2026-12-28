# Pre-Merge Unverified Items (`f28c109`)

1. **`GlobalTaxOracleTests.cs` does not call production FFI:** Update to invoke `BusinessConfigService.CalculateTaxPreviewAsync` against a real in-memory/temp `axion_core.dll` instance.
2. **UK (GBP) dedicated non-zero VAT test:** Add a dedicated standard/reduced/zero-rated GBP VAT calculation test in `axion-domain` / `axion-storage`.
3. **Live WPF end-to-end click-through for all 5 countries:** Sales Invoice → PDF export → Accounting GL posting → Return was verified automatically per-layer, **not** interactively via MCP 2.0 UI click-through.
4. **Optional hardening:** Pin `System.Drawing.Common` to remove `NU1904` advisory warning in `AXION.Automation.Mcp.Tests`.
