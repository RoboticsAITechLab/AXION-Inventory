using System.ComponentModel;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Data;
using Axion.Automation.Mcp.Diagnostics;
using Axion.Automation.Mcp.Models;
using Axion.Automation.Mcp.Orchestration;
using ModelContextProtocol.Server;

namespace Axion.Automation.Mcp.Tools;

/// <summary>
/// MCP 2.0 tools (Batches 4–7): read-only DB/isolation verification,
/// reusable workflows, token-efficient snapshots/diffs, and diagnostics health.
/// Preserves all 27 existing v1 tools unchanged.
/// </summary>
[McpServerToolType]
public sealed class V2Tools(
    AppSessionManager session,
    StaAutomationRunner sta,
    SqliteReadOnlyInspector dbInspector,
    WorkflowEngine workflows,
    StateSnapshotStore snapshots,
    ActionLogger logger)
{
    [McpServerTool(Name = "data_get_database_info"), Description("Read-only inspection of SQLite database file, header magic, size, and WAL/SHM status inside the active data directory.")]
    public string DataGetDatabaseInfo([Description("Optional explicit data root directory.")] string? dataRoot = null)
    {
        var root = string.IsNullOrWhiteSpace(dataRoot) ? session.IsolatedDataDir : dataRoot;
        if (string.IsNullOrWhiteSpace(root))
        {
            return ToolResult.Fail("data_get_database_info", "DATABASE_PATH_MISMATCH", "No active test data directory and no dataRoot supplied.").ToJson();
        }
        var info = dbInspector.InspectDatabase(root);
        logger.Log("data_get_database_info", true, $"exists={info.DatabaseExists}, valid={info.ValidSqliteHeader}");
        return ToolResult.Ok("data_get_database_info", "Database inspected (read-only).", info).ToJson();
    }

    [McpServerTool(Name = "data_verify_isolation"), Description("Verifies that test database files stay inside the expected AXION_DATA_DIR and away from default %LOCALAPPDATA%\\AXION.")]
    public string DataVerifyIsolation([Description("Optional expected isolated test directory.")] string? expectedRoot = null)
    {
        var root = string.IsNullOrWhiteSpace(expectedRoot) ? session.IsolatedDataDir : expectedRoot;
        if (string.IsNullOrWhiteSpace(root))
        {
            return ToolResult.Fail("data_verify_isolation", "DATABASE_PATH_MISMATCH", "No isolated test data root is active.").ToJson();
        }
        var result = dbInspector.VerifyIsolation(root);
        logger.Log("data_verify_isolation", result.IsIsolated, result.Summary);
        return result.IsIsolated
            ? ToolResult.Ok("data_verify_isolation", result.Summary, result).ToJson()
            : ToolResult.Fail("data_verify_isolation", "DATABASE_PATH_MISMATCH", result.Summary).ToJson();
    }

    [McpServerTool(Name = "automation_list_workflows"), Description("Lists saved reusable JSON automation workflow IDs.")]
    public string AutomationListWorkflows()
    {
        var ids = workflows.ListWorkflowIds();
        return ToolResult.Ok("automation_list_workflows", $"Found {ids.Count} workflow(s).", new { workflows = ids }).ToJson();
    }

    [McpServerTool(Name = "ui_compare_state"), Description("Compares two saved UI snapshot IDs and returns only added, removed, and changed-text controls.")]
    public string UiCompareState(string beforeSnapshotId, string afterSnapshotId)
    {
        var diff = snapshots.Compare(beforeSnapshotId, afterSnapshotId);
        if (diff is null)
        {
            return ToolResult.Fail("ui_compare_state", "ELEMENT_NOT_FOUND", "One or both snapshot IDs were not found.").ToJson();
        }
        return ToolResult.Ok("ui_compare_state", diff.HasChanges ? "UI state changed." : "No changes detected.", diff).ToJson();
    }

    [McpServerTool(Name = "diagnostics_health_check"), Description("Returns compact MCP 2.0 health, emergency-stop state, process status, log path, and saved workflow count.")]
    public string DiagnosticsHealthCheck()
    {
        bool appRunning = false;
        int? pid = null;
        string? isolatedDir = null;
        string logFile = "";
        int workflowCount = 0;
        bool emergencyStopped = false;

        try { emergencyStopped = sta.IsEmergencyStopped; } catch { }
        try { appRunning = session.IsRunning; pid = session.ProcessId; isolatedDir = session.IsolatedDataDir; } catch { }
        try { logFile = logger.LogFilePath; } catch { }
        try { workflowCount = workflows.ListWorkflowIds().Count; } catch { }

        var data = new
        {
            status = emergencyStopped ? "STOPPED" : "HEALTHY",
            app_running = appRunning,
            pid,
            isolated_data_dir = isolatedDir,
            log_file = logFile,
            workflow_count = workflowCount,
            emergency_stopped = emergencyStopped,
            redaction_enabled = true
        };
        return ToolResult.Ok("diagnostics_health_check", $"MCP health: {data.status}.", data).ToJson();
    }
}
