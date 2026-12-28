using System.ComponentModel;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Models;
using ModelContextProtocol.Server;

namespace Axion.Automation.Mcp.Tools;

[McpServerToolType]
public sealed class VerificationTools(
    AppSessionManager session,
    StaAutomationRunner sta,
    ScreenshotService screenshots,
    ActionLogger logger)
{
    private string? TryCaptureFailure(string label)
    {
        try
        {
            var win = session.GetMainWindow(TimeSpan.FromSeconds(2));
            return win is null ? null : screenshots.CaptureWindow(win, $"fail-{label}");
        }
        catch
        {
            return null;
        }
    }

    [McpServerTool(Name = "assert_element_exists"), Description("Asserts a WPF control exists in the UI tree. Captures a screenshot on failure.")]
    public async Task<string> AssertElementExists(string? automationId = null, string? name = null, string? controlType = null)
    {
        try
        {
            var (info, shot) = await sta.RunAsync(() =>
            {
                var auto = session.Automation ?? throw new InvalidOperationException("AXION is not launched.");
                var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION window unavailable.");
                var el = ElementFinder.Find(win, auto, automationId, name, controlType);
                if (el is null) { return ((ElementInfo?)null, TryCaptureFailure("exists")); }
                return (ElementFinder.Describe(el), (string?)null);
            });
            if (info is null)
            {
                logger.Log("assert_element_exists", false, error: "Element missing");
                return ToolResult.Fail("assert_element_exists", "ASSERTION_FAILED", $"Element not found (id='{automationId}', name='{name}', type='{controlType}').", screenshotPath: shot).ToJson();
            }
            logger.Log("assert_element_exists", true, info.Name ?? info.AutomationId);
            return ToolResult.Ok("assert_element_exists", "Element exists.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("assert_element_exists", false, error: ex.Message);
            return ToolResult.Fail("assert_element_exists", "ASSERTION_ERROR", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "assert_element_text"), Description("Asserts a control's text matches or contains expectedText. Captures screenshot on failure.")]
    public async Task<string> AssertElementText(
        string expectedText,
        string? automationId = null,
        string? name = null,
        string? controlType = null,
        bool exactMatch = false)
    {
        try
        {
            var (passed, info, shot) = await sta.RunAsync(() =>
            {
                var auto = session.Automation ?? throw new InvalidOperationException("AXION is not launched.");
                var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION window unavailable.");
                var el = ElementFinder.Find(win, auto, automationId, name, controlType);
                if (el is null) { return (false, (ElementInfo?)null, TryCaptureFailure("text")); }
                var desc = ElementFinder.Describe(el);
                var actual = desc.Text ?? "";
                var ok = exactMatch
                    ? string.Equals(actual, expectedText, StringComparison.Ordinal)
                    : actual.Contains(expectedText, StringComparison.OrdinalIgnoreCase);
                return (ok, desc, ok ? null : TryCaptureFailure("text"));
            });
            if (!passed)
            {
                logger.Log("assert_element_text", false, error: $"Expected '{expectedText}', got '{info?.Text}'");
                return ToolResult.Fail("assert_element_text", "ASSERTION_FAILED", $"Expected '{expectedText}' but actual text was '{info?.Text}'.", info, shot).ToJson();
            }
            logger.Log("assert_element_text", true, expectedText);
            return ToolResult.Ok("assert_element_text", "Element text matches.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("assert_element_text", false, error: ex.Message);
            return ToolResult.Fail("assert_element_text", "ASSERTION_ERROR", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "assert_element_enabled"), Description("Asserts a WPF control is enabled. Captures screenshot on failure.")]
    public async Task<string> AssertElementEnabled(string? automationId = null, string? name = null, string? controlType = null)
    {
        try
        {
            var (ok, info, shot) = await sta.RunAsync(() =>
            {
                var auto = session.Automation ?? throw new InvalidOperationException("AXION is not launched.");
                var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION window unavailable.");
                var el = ElementFinder.Find(win, auto, automationId, name, controlType);
                if (el is null) { return (false, (ElementInfo?)null, TryCaptureFailure("enabled")); }
                var d = ElementFinder.Describe(el);
                return (d.IsEnabled, d, d.IsEnabled ? null : TryCaptureFailure("enabled"));
            });
            if (!ok)
            {
                return ToolResult.Fail("assert_element_enabled", "ASSERTION_FAILED", "Element is missing or disabled.", info, shot).ToJson();
            }
            return ToolResult.Ok("assert_element_enabled", "Element is enabled.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            return ToolResult.Fail("assert_element_enabled", "ASSERTION_ERROR", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "assert_element_visible"), Description("Asserts a WPF control is on-screen (not offscreen). Captures screenshot on failure.")]
    public async Task<string> AssertElementVisible(string? automationId = null, string? name = null, string? controlType = null)
    {
        try
        {
            var (ok, info, shot) = await sta.RunAsync(() =>
            {
                var auto = session.Automation ?? throw new InvalidOperationException("AXION is not launched.");
                var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION window unavailable.");
                var el = ElementFinder.Find(win, auto, automationId, name, controlType);
                if (el is null) { return (false, (ElementInfo?)null, TryCaptureFailure("visible")); }
                var d = ElementFinder.Describe(el);
                var visible = !d.IsOffscreen;
                return (visible, d, visible ? null : TryCaptureFailure("visible"));
            });
            if (!ok)
            {
                return ToolResult.Fail("assert_element_visible", "ASSERTION_FAILED", "Element is missing or offscreen.", info, shot).ToJson();
            }
            return ToolResult.Ok("assert_element_visible", "Element is visible.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            return ToolResult.Fail("assert_element_visible", "ASSERTION_ERROR", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "assert_validation_message"), Description("Asserts that an expected validation or status message is displayed anywhere in the AXION window.")]
    public Task<string> AssertValidationMessage(string expectedMessage) =>
        AssertElementText(expectedMessage, name: expectedMessage, exactMatch: false);

    [McpServerTool(Name = "wait_for_element"), Description("Polls until a WPF control appears in the UI tree or timeoutMs expires.")]
    public async Task<string> WaitForElement(
        string? automationId = null,
        string? name = null,
        string? controlType = null,
        int timeoutMs = 10_000,
        int pollIntervalMs = 250)
    {
        var deadline = DateTime.UtcNow.AddMilliseconds(Math.Clamp(timeoutMs, 250, 60_000));
        while (DateTime.UtcNow < deadline)
        {
            try
            {
                var found = await sta.RunAsync(() =>
                {
                    var auto = session.Automation;
                    var win = session.GetMainWindow(TimeSpan.FromSeconds(1));
                    if (auto is null || win is null) { return null; }
                    var el = ElementFinder.Find(win, auto, automationId, name, controlType);
                    return el is null ? null : ElementFinder.Describe(el);
                }, 2_000);
                if (found is not null)
                {
                    logger.Log("wait_for_element", true, found.Name ?? found.AutomationId);
                    return ToolResult.Ok("wait_for_element", "Element appeared.", element: found).ToJson();
                }
            }
            catch { /* Retry until timeout. */ }
            await Task.Delay(Math.Clamp(pollIntervalMs, 100, 2_000));
        }

        var shot = await sta.RunAsync(() => TryCaptureFailure("wait"), 4_000).ConfigureAwait(false);
        logger.Log("wait_for_element", false, error: $"Timed out after {timeoutMs}ms");
        return ToolResult.Fail("wait_for_element", "TIMEOUT", $"Element did not appear within {timeoutMs} ms.", screenshotPath: shot).ToJson();
    }
}
