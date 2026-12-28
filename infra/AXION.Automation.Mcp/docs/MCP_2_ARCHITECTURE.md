# AXION MCP 2.0 — Architecture Design

## 1. Layered Modular Architecture

```text
infra/AXION.Automation.Mcp/
├── Program.cs                        # STDIO MCP host, stderr logging, DI wiring
├── Abstractions/
│   ├── IUiAccessAdapter.cs           # Common UIA3 + Win32 contract
│   ├── IWorkflowStore.cs             # Versioned JSON workflow persistence
│   └── IDatabaseInspector.cs         # Read-only SQLite inspection contract
├── Adapters/
│   ├── Uia3Adapter.cs                # FlaUI UIA3 (patterns, trees, controls)
│   ├── Win32Adapter.cs               # P/Invoke HWND, restore/min/max, clipboard, input
│   └── KeyboardMouseFallback.cs      # Verified-bounds mouse + keyboard fallback
├── Orchestration/
│   ├── AutomationOrchestrator.cs     # Inspect -> Score -> Select -> Execute -> Verify -> Evidence
│   ├── SelectorResolver.cs           # Confidence scoring & ambiguity detection
│   ├── StateSnapshotStore.cs         # UI snapshots, incremental diffs, reusable refs
│   └── WorkflowEngine.cs             # Parameterized reusable JSON workflows
├── Data/
│   └── SqliteReadOnlyInspector.cs    # Read-only schema, queries, WAL/SHM, isolation check
├── Diagnostics/
│   ├── RedactingActionLogger.cs      # Structured JSONL audit log with secret redaction
│   ├── ScreenshotService.cs          # Desktop / window / control capture + visual diff
│   └── DiagnosticsService.cs         # Process health, crash capture, perf metrics
├── Testing/
│   └── TestSuiteEngine.cs            # Suites, cases, assertions, retries, reports
├── Models/
│   ├── ToolResult.cs                 # Compact default response + stable error codes
│   ├── SnapshotModels.cs             # Compact summary, diff, selector refs
│   └── WorkflowModels.cs             # Suite/case/workflow DTOs
└── Tools/
    ├── LegacyTools.cs                # Backward-compatible wrappers for existing 27 tools
    ├── AppTools.cs                   # app_discover, app_launch, app_attach, app_activate, app_close, app_status
    ├── InspectionTools.cs            # ui_inspect_summary, ui_inspect_tree, ui_inspect_element, ui_compare_state
    ├── InteractionTools.cs           # ui_click, ui_type, ui_select, ui_toggle, ui_scroll, ui_batch_execute
    ├── WorkflowTools.cs              # automation_save_workflow, automation_run_workflow, automation_cancel
    ├── DataTools.cs                  # data_get_database_info, data_inspect_schema, data_query_readonly, data_verify_isolation
    └── DiagnosticsTools.cs           # diagnostics_health_check, diagnostics_get_logs, diagnostics_get_errors
```

## 2. Orchestrator Execution Pipeline
`Inspect → Identify (scored selector) → Check UIA Patterns → Select Strategy → Execute → Verify Resulting State → Record Evidence`

### Fallback Chain
1. Primary supported UIA pattern (`SelectionItem` for RadioButton/TabItem, `Invoke` for Button, `Value` for Edit, `Toggle` for CheckBox, `ExpandCollapse` for ComboBox)
2. Alternate compatible UIA pattern (`LegacyIAccessible` / `Scroll` / `Text`)
3. Keyboard navigation (`Focus` + `Tab` / `Enter` / `Space` / arrows)
4. Coordinate click — **only** after verifying current live `BoundingRectangle` (never stale screenshot coords)

## 3. Stable Error Codes
`ELEMENT_NOT_FOUND`, `ELEMENT_AMBIGUOUS`, `ELEMENT_DISABLED`, `PATTERN_UNSUPPORTED`, `WINDOW_NOT_ACTIVE`, `TIMEOUT`, `APPLICATION_CRASHED`, `DATABASE_PATH_MISMATCH`, `ASSERTION_FAILED`, `PERMISSION_DENIED`, `OPERATION_CANCELLED` — each paired with a concise `recovery_hint`.

## 4. Token-Efficiency Design
- **Compact by default:** Short status, target ref, changed values, verification flag, evidence file path — never raw full UI trees or base64 screenshots in ordinary responses.
- **Progressive inspection:** `summary` → `compact tree` → `element` → `element details` → `full tree`.
- **Snapshot diffs:** Reuse snapshot IDs; return only added/removed/changed nodes.
- **Batch execution:** Execute `Navigate → Select Tab → Read Fields → Verify` in a single MCP call; stop dependent steps on failure.
