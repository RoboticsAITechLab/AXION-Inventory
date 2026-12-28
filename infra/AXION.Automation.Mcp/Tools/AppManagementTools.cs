using System.ComponentModel;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Models;
using ModelContextProtocol.Server;

namespace Axion.Automation.Mcp.Tools;

[McpServerToolType]
public sealed class AppManagementTools(
    AppSessionManager session,
    StaAutomationRunner sta,
    ActionLogger logger)
{
    [McpServerTool(Name = "launch_axion"), Description("Launches the AXION Inventory WPF application using an isolated test database by default.")]
    public async Task<string> LaunchAxion(
        [Description("Optional explicit path to Axion.Desktop.exe. Defaults to the repo Debug/Release output.")] string? executablePath = null,
        [Description("Use an isolated temporary LOCALAPPDATA test database (recommended: true).")] bool useIsolatedDataDir = true,
        [Description("Explicit authorization required only when useIsolatedDataDir is false.")] bool allowProductionData = false,
        [Description("Startup wait timeout in milliseconds.")] int timeoutMs = 15_000)
    {
        try
        {
            var (pid, exe, dataDir, title) = await sta.RunAsync(
                () => session.Launch(executablePath, useIsolatedDataDir, allowProductionData, timeoutMs),
                timeoutMs + 5_000);
            logger.Log("launch_axion", true, $"pid={pid}, dataDir={dataDir}");
            return ToolResult.Ok("launch_axion", "AXION launched.", new { pid, executable_path = exe, data_dir = dataDir, window_title = title }).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("launch_axion", false, error: ex.Message);
            return ToolResult.Fail("launch_axion", "LAUNCH_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "get_application_status"), Description("Checks whether the managed AXION WPF process is running and returns its PID, executable, and isolated data path.")]
    public string GetApplicationStatus()
    {
        var running = session.IsRunning;
        var data = new
        {
            is_running = running,
            pid = session.ProcessId,
            executable_path = session.ActiveExecutablePath,
            isolated_data_dir = session.IsolatedDataDir,
            emergency_stopped = sta.IsEmergencyStopped
        };
        logger.Log("get_application_status", true, $"running={running}");
        return ToolResult.Ok("get_application_status", running ? "AXION is running." : "AXION is not running.", data).ToJson();
    }

    [McpServerTool(Name = "focus_axion_window"), Description("Brings the AXION main window to the foreground and sets focus.")]
    public async Task<string> FocusAxionWindow()
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION main window is not available.");
                win.Focus();
                return new { title = win.Title, handle = win.Properties.NativeWindowHandle.ValueOrDefault.ToInt64() };
            });
            logger.Log("focus_axion_window", true, info.title);
            return ToolResult.Ok("focus_axion_window", "Focused AXION window.", info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("focus_axion_window", false, error: ex.Message);
            return ToolResult.Fail("focus_axion_window", "FOCUS_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "close_axion"), Description("Closes the managed AXION WPF application cleanly (or forcefully if force=true).")]
    public async Task<string> CloseAxion([Description("Force-kill the process immediately.")] bool force = false)
    {
        try
        {
            var (closed, reason) = await sta.RunAsync(() => session.Close(force), 8_000);
            logger.Log("close_axion", closed, reason);
            return closed
                ? ToolResult.Ok("close_axion", reason).ToJson()
                : ToolResult.Fail("close_axion", "CLOSE_FAILED", reason).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("close_axion", false, error: ex.Message);
            return ToolResult.Fail("close_axion", "CLOSE_FAILED", ex.Message).ToJson();
        }
    }
}
