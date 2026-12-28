using System.ComponentModel;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Models;
using ModelContextProtocol.Server;

namespace Axion.Automation.Mcp.Tools;

[McpServerToolType]
public sealed class ReportingTools(
    TestReportManager reports,
    AppSessionManager session,
    StaAutomationRunner sta,
    ScreenshotService screenshots,
    ActionLogger logger)
{
    [McpServerTool(Name = "start_test_session"), Description("Starts a new acceptance test session for step logging and report export.")]
    public string StartTestSession([Description("Human-readable test session title.")] string title)
    {
        var rec = reports.StartSession(title, session.IsolatedDataDir);
        logger.Log("start_test_session", true, rec.SessionId);
        return ToolResult.Ok("start_test_session", "Test session started.", rec).ToJson();
    }

    [McpServerTool(Name = "record_test_step"), Description("Records a single step (PASS, FAIL, SKIP, NOT_VERIFIED) in the active test session.")]
    public string RecordTestStep(
        string name,
        string status = "PASS",
        string? details = null,
        string? screenshotPath = null)
    {
        var step = reports.RecordStep(name, status, details, screenshotPath);
        logger.Log("record_test_step", true, $"{step.Index}: {step.Name} [{step.Status}]");
        return ToolResult.Ok("record_test_step", "Step recorded.", step).ToJson();
    }

    [McpServerTool(Name = "capture_failure"), Description("Captures an AXION window screenshot and records a FAIL step in the active test session.")]
    public async Task<string> CaptureFailure(string stepName, string reason)
    {
        string? shot = null;
        try
        {
            shot = await sta.RunAsync(() =>
            {
                var win = session.GetMainWindow(TimeSpan.FromSeconds(2));
                return win is null ? null : screenshots.CaptureWindow(win, $"failure-{stepName}");
            }, 6_000);
        }
        catch { /* Record failure even if window is unavailable. */ }

        var step = reports.RecordStep(stepName, "FAIL", reason, shot);
        logger.Log("capture_failure", false, stepName, reason);
        return ToolResult.Ok("capture_failure", "Failure captured and recorded.", step, screenshotPath: shot).ToJson();
    }

    [McpServerTool(Name = "export_test_report"), Description("Exports the active acceptance test session to both JSON and Markdown report files.")]
    public string ExportTestReport([Description("Optional base output path.")] string? outputPath = null)
    {
        try
        {
            var (jsonPath, mdPath, sessionRec) = reports.ExportReport(outputPath);
            logger.Log("export_test_report", true, mdPath);
            return ToolResult.Ok("export_test_report", "Test report exported.", new
            {
                json_path = jsonPath,
                markdown_path = mdPath,
                passed = sessionRec.PassedCount,
                failed = sessionRec.FailedCount,
                total_steps = sessionRec.Steps.Count
            }).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("export_test_report", false, error: ex.Message);
            return ToolResult.Fail("export_test_report", "EXPORT_FAILED", ex.Message).ToJson();
        }
    }
}
