# UI Design System (`desktop/Axion.Desktop/Themes/`)

## Resource Dictionaries
- `Themes/Light.xaml` — Clean neutral enterprise light palette.
- `Themes/Dark.xaml` — High-contrast slate dark palette.
- `Themes/Styles.xaml` — Shared typography (`Segoe UI`), corner radii (`CardRadius=8`, `ControlRadius=6`), `CardStyle`, `PrimaryButtonStyle`, `SecondaryButtonStyle`, `NavButtonStyle`, and reusable `AxionDataGridStyle` + column header / row / cell styles.

## Theme Switching
- `ThemeManager.ApplyTheme("Light" | "Dark")` dynamically swaps merged theme dictionaries at runtime without restarting the application.
- Persists choice to `%LOCALAPPDATA%\AXION\ui-settings.json` (never stored in SQLite business tables).

## Reusable Data Table System (`AxionDataGridStyle`)
- Row virtualization enabled (`EnableRowVirtualization="True"`).
- Horizontal grid lines only, 40px row height, hover and selected states, clean column headers, read-only default, horizontal scroll overflow handling.
