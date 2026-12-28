using System.ComponentModel;
using System.Windows.Forms;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Models;
using ModelContextProtocol.Server;

namespace Axion.Automation.Mcp.Tools;

[McpServerToolType]
public sealed class InspectionTools(
    AppSessionManager session,
    StaAutomationRunner sta,
    ScreenshotService screenshots,
    ActionLogger logger)
{
    [McpServerTool(Name = "capture_screenshot"), Description("Captures a PNG screenshot scoped strictly to the AXION window bounds.")]
    public async Task<string> CaptureScreenshot([Description("Short filename label (e.g. sales-tab).")] string label = "axion")
    {
        try
        {
            var path = await sta.RunAsync(() =>
            {
                var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION main window is not available.");
                win.Focus();
                return screenshots.CaptureWindow(win, label);
            }, 10_000);
            logger.Log("capture_screenshot", true, path);
            return ToolResult.Ok("capture_screenshot", "Screenshot captured.", new { path }, screenshotPath: path).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("capture_screenshot", false, error: ex.Message);
            return ToolResult.Fail("capture_screenshot", "SCREENSHOT_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "get_screen_dimensions"), Description("Returns primary screen resolution and monitor bounds.")]
    public string GetScreenDimensions()
    {
        var primary = Screen.PrimaryScreen?.Bounds ?? new System.Drawing.Rectangle(0, 0, 1920, 1080);
        var data = new
        {
            width = primary.Width,
            height = primary.Height,
            x = primary.X,
            y = primary.Y,
            monitor_count = Screen.AllScreens.Length
        };
        logger.Log("get_screen_dimensions", true, $"{primary.Width}x{primary.Height}");
        return ToolResult.Ok("get_screen_dimensions", "Screen dimensions retrieved.", data).ToJson();
    }

    [McpServerTool(Name = "get_window_information"), Description("Returns AXION main window title, bounding box, enabled/offscreen state, and native handle.")]
    public async Task<string> GetWindowInformation()
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION main window is not available.");
                return new
                {
                    title = win.Title,
                    handle = win.Properties.NativeWindowHandle.ValueOrDefault.ToInt64(),
                    element = ElementFinder.Describe(win)
                };
            });
            logger.Log("get_window_information", true, info.title);
            return ToolResult.Ok("get_window_information", "Window info retrieved.", info, info.element).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("get_window_information", false, error: ex.Message);
            return ToolResult.Fail("get_window_information", "WINDOW_INFO_FAILED", ex.Message).ToJson();
        }
    }
}
