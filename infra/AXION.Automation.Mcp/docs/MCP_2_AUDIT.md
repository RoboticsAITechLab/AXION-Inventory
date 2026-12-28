# AXION MCP 2.0 — Batch 1: Complete Existing MCP Audit

- **Repository:** `D:\AXION-Inventory`
- **Branch / Baseline Commit:** `feat/global-tax-engine-internationalization` @ `977d428`
- **Existing Projects:** `infra/AXION.Automation.Mcp/` (15 files, 1,401 lines) & `infra/AXION.Automation.Mcp.Tests/` (2 files, 112 lines)
- **Target Framework:** `net10.0-windows` (`ModelContextProtocol 0.3.0-preview.3`, `FlaUI.UIA3 4.0.0`, `Microsoft.Extensions.Hosting 10.0.0`)

---

## 1. Existing 27 Tools Inventory & Redundancy Analysis

| Group | Tool | Status | Redundancy / Gap Notes |
|---|---|---|---|
| **App Management (4)** | `launch_axion`, `get_application_status`, `focus_axion_window`, `close_axion` | Working (v1) | Missing: `app_discover`, `app_attach`, minimize/maximize/restore, unresponsive hang detection, exit code capture. |
| **Inspection (3)** | `capture_screenshot`, `get_screen_dimensions`, `get_window_information` | Working (v1) | Missing: control-scoped screenshot, before/after visual diff, DPI scaling info, compact window summary. |
| **UI Automation (10)** | `get_ui_tree`, `find_element`, `get_element_properties`, `click_element`, `double_click_element`, `type_text`, `press_key`, `scroll_element`, `select_dropdown_option`, `read_element_text` | Working (v1) | **`get_element_properties` is a 1:1 alias of `find_element`.** Missing: `ui_toggle`, `ui_drag_drop`, `ui_focus`, `ui_batch_execute`, Win32 adapter, keyboard/mouse fallback chain, UIA pattern inspection before acting, DataGrid/TreeView helpers. |
| **Verification (6)** | `assert_element_exists`, `assert_element_text`, `assert_element_enabled`, `assert_element_visible`, `assert_validation_message`, `wait_for_element` | Working (v1) | **`assert_validation_message` wraps `assert_element_text`.** Missing: post-action state verification, state snapshots/diffs, assertion against DB persistence. |
| **Reporting (4)** | `start_test_session`, `record_test_step`, `capture_failure`, `export_test_report` | Working (v1) | Missing: reusable JSON workflows, test suites/cases, duration metrics, performance benchmarks, baseline comparison. |

---

## 2. Security, Isolation & Reliability Audit

| Area | Current State | Gap / Finding |
|---|---|---|
| **Transport** | Local STDIO only; all logs routed to `stderr`. | **PASS** — zero network listeners. |
| **Executable Allowlist** | `AppSessionManager.ResolveDefaultAxionExecutable` strictly permits `Axion.Desktop.exe`. | **PASS** — add PID/path check for `app_attach`. |
| **`AXION_DATA_DIR` Propagation** | Added in source (`AppSessionManager.cs:86`), **NOT yet active** because running PID `10576` locks `AXION.Automation.Mcp.exe`. | **BLOCKER** — requires closing PID `10576` and rebuilding Release binary. |
| **Production Data Guard** | Rejects `useIsolatedDataDir: false` unless `allowProductionData: true`. | **PASS** — preserve strictly. |
| **Emergency Stop** | Sentinel file `%TEMP%\axion-mcp\EMERGENCY_STOP` checked on every STA call. | **PASS** — add MCP cancellation token support alongside sentinel. |
| **Sensitive Data Redaction** | Not implemented in `ActionLogger`. | **GAP** — add regex redaction for tokens, passwords, keys before logging. |
| **Transitive Vulnerability** | `NU1904` warning on `System.Drawing.Common 5.0.2` (via `FlaUI.UIA3 4.0.0`). | **GAP** — pin/evaluate `System.Drawing.Common` `10.*` or migrate capture path. |
| **Exception Handling** | Some `catch { }` blocks in `ElementFinder`, `ScreenshotService`, `AppSessionManager`. | **GAP** — replace silent catches with structured stderr/JSONL diagnostics. |
| **Database Inspection** | None. | **MISSING** — add read-only SQLite inspection + `data_verify_isolation`. |
| **Token Efficiency** | `get_ui_tree` dumps up to 80 children per level with full bounding boxes every call. | **GAP** — add progressive compact inspection, snapshots, diffs, and batch execution. |
| **WPF `AutomationId`s** | **0 / 665** interactive controls across 23 AXION views have `AutomationId`. | **GAP** — prioritize in Batch 8 (separate non-redesign pass). |
| **Tests** | 5 unit tests in `McpServerTests.cs` (passing). | **GAP** — add integration, workflow, diff, redaction, and DB-readonly tests. |

---

## 3. Existing Strengths to Preserve
1. Clean `net10.0-windows` separation inside `infra/AXION.Automation.Mcp/` (zero business logic coupling).
2. Dedicated STA worker queue (`StaAutomationRunner`) with explicit per-call timeouts.
3. Uniform `ToolResult` JSON envelope across all 27 tools.
4. Window-scoped screenshot capture (avoids capturing unrelated private desktop content).
5. Dual JSON + Markdown acceptance report export (`TestReportManager`).
