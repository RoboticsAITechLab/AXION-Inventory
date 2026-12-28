# AXION MCP 2.0 — Controlled Batch Implementation Plan

Each batch builds Debug + Release, runs tests, reports exact results & limitations, and commits only after verification.

| Batch | Scope | Key Deliverables | Status |
|---|---|---|---|
| **Batch 1** | Audit + Architecture + Tool Inventory | `MCP_2_AUDIT.md`, `MCP_2_ARCHITECTURE.md`, `MCP_2_IMPLEMENTATION_PLAN.md` | **DONE** |
| **Batch 2** | Universal Windows Access Adapters | `IUiAccessAdapter`, `Uia3Adapter` (full pattern checks + `SelectionItem`/`Toggle`/`ExpandCollapse`), `Win32Adapter` (HWND restore/min/max/foreground/clipboard), `KeyboardMouseFallback` | Pending approval |
| **Batch 3** | Intelligent Automation Orchestrator | `AutomationOrchestrator`, `SelectorResolver` (confidence scoring & ambiguity detection), retry/timeout/cancellation | Pending |
| **Batch 4** | Testing Engine & Reusable Workflows | `TestSuiteEngine`, `WorkflowEngine`, versioned JSON workflows for Settings, Products, Warehouses, Purchases, Sales, Accounting, PDFs | Pending |
| **Batch 5** | Database & Filesystem Inspection | `SqliteReadOnlyInspector` (`data_get_database_info`, `data_inspect_schema`, `data_query_readonly`, `data_verify_isolation` proving `AXION_DATA_DIR` containment) | Pending |
| **Batch 6** | Token-Efficient API & State-Diff Engine | `StateSnapshotStore`, progressive inspection tools, `ui_compare_state`, `ui_batch_execute`, compact `ToolResult` with stable error codes | Pending |
| **Batch 7** | Security, Reliability & Diagnostics | `RedactingActionLogger`, cancellation propagation, structured crash capture, eliminate silent catches, fix `NU1904` transitive warning | Pending |
| **Batch 8** | WPF Automation-Readiness Audit | Prioritized report across all 23 AXION views + justified `AutomationId` additions (no UI redesign) | Pending |
| **Batch 9** | Comprehensive Verification & Benchmark | 20 live AXION scenarios, initialization/call latency/response-size/token-efficiency baseline vs MCP 2.0 report | Pending |

## Prerequisites Before Batch 2 Live Testing
- Close running `AXION.Automation.Mcp.exe` (PID `10576`) so the updated Release binary (containing `AXION_DATA_DIR` + `SelectionItemPattern.Select()`) can build and reload cleanly.
