# Desktop Architecture (Phase 2 Implemented)

AXION Inventory's desktop application is a **native WPF (.NET 10 LTS)** shell following MVVM with `CommunityToolkit.Mvvm`. Zero Electron, WebView, HTML, CSS, or JavaScript runtimes are used.

## Layer Separation
- **`Axion.Desktop`**: XAML Views, `Themes/` design system, `ThemeManager`, and ViewModels (`MainViewModel`, `DashboardViewModel`, `SettingsViewModel`, `PlaceholderPageViewModel`). Zero business logic or SQLite access.
- **`Axion.Services`**: Non-business UI settings persistence (`UiSettingsService` → `%LOCALAPPDATA%\AXION\ui-settings.json`) and runtime diagnostics wrapper (`CoreRuntimeInfo`).
- **`Axion.Interop`**: Internal `[LibraryImport]` P/Invoke bindings (`NativeMethods`) and safe public facade (`CoreNativeBridge`) with graceful error handling for missing/incompatible native DLLs.

## Application Shell
- **Sidebar:** Primary navigation (`Dashboard`, `Products`, `Inventory`, `Purchases`, `Sales`, `Customers`, `Suppliers`, `Reports`) + secondary (`Settings`, `Help & Support`). Active state styled via `NavButtonStyle`.
- **Top Header:** Page title, breadcrumb, local-first shell badge (with runtime diagnostic tooltip), and live Light/Dark theme toggle.
- **Content Area:** Switched via `DataTemplate`s mapped to active ViewModel type.
- **Startup & Error Handling:** `App.OnStartup` restores saved theme preference before showing `MainWindow` and registers `DispatcherUnhandledException` for graceful user-facing error dialogs.
