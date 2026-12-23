# Financial & Quantity Precision (`core/crates/axion-domain`)

## Money (`money.rs`)
- **Storage:** Signed 64-bit integer (`i64`) in minor currency units. **Zero floating point.**
- **ISO 4217 Metadata:** `Currency` supports 0-decimal (`JPY`, `KRW`, `VND`, `CLP`), 2-decimal (`INR`, `USD`, `EUR`, `GBP`, default), and 3-decimal (`KWD`, `BHD`, `OMR`, `JOD`, `TND`, `IQD`, `LYD`) currencies.
- **Arithmetic:**
  - `checked_add`, `checked_sub`, `checked_mul_i64` reject overflow and currency mismatches explicitly.
  - `checked_mul_ratio`, `checked_div_i64`, and `apply_bps` compute intermediates in **`i128`** before applying an explicit `RoundingMode` (`HalfEven` or `HalfAwayFromZero`).
  - Tax and discount rates use integer basis points (`100 bps = 1.00%`).

## Quantity (`quantity.rs`)
- **Storage:** Fixed-point signed 64-bit integer (`i64`) scaled by `QUANTITY_SCALE = 10_000` (4 decimal places).
- **Parsing:** `Quantity::parse_decimal` parses strings strictly without floating-point intermediaries and rejects more than 4 fractional digits (`DomainError::ExcessiveQuantityPrecision`).
- **Arithmetic:** Checked add, sub, and negate with `DomainError::QuantityOverflow`.

## Identifiers & Timestamps (`ids.rs`)
- **Entity IDs:** `EntityId::new_v7()` generates offline UUIDv7 values stored as compact 16-byte `BLOB`s.
- **Timestamps:** `UtcTimestamp` stores UTC Unix epoch milliseconds (`i64`). Business timezone conversion is strictly a presentation/reporting concern.
