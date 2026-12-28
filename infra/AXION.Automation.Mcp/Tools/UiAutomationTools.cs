using System.ComponentModel;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Models;
using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;
using ModelContextProtocol.Server;

namespace Axion.Automation.Mcp.Tools;

[McpServerToolType]
public sealed class UiAutomationTools(
    AppSessionManager session,
    StaAutomationRunner sta,
    ActionLogger logger)
{
    private (FlaUI.Core.AutomationElements.Window Win, FlaUI.UIA3.UIA3Automation Auto) RequireSession()
    {
        var auto = session.Automation ?? throw new InvalidOperationException("AXION is not launched.");
        var win = session.GetMainWindow() ?? throw new InvalidOperationException("AXION main window is not available or crashed.");
        return (win, auto);
    }

    [McpServerTool(Name = "get_ui_tree"), Description("Inspects the AXION WPF UI Automation tree up to maxDepth.")]
    public async Task<string> GetUiTree([Description("Maximum traversal depth (1-6).")] int maxDepth = 3)
    {
        try
        {
            var clamped = Math.Clamp(maxDepth, 1, 6);
            var tree = await sta.RunAsync(() =>
            {
                var (win, _) = RequireSession();
                return ElementFinder.BuildTreeNode(win, clamped);
            }, 15_000);
            logger.Log("get_ui_tree", true, $"depth={clamped}");
            return ToolResult.Ok("get_ui_tree", "UI tree captured.", tree).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("get_ui_tree", false, error: ex.Message);
            return ToolResult.Fail("get_ui_tree", "UI_TREE_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "find_element"), Description("Finds a WPF control using semantic priority: AutomationId, Name, and/or ControlType.")]
    public async Task<string> FindElement(
        string? automationId = null,
        string? name = null,
        string? controlType = null)
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var (win, auto) = RequireSession();
                var el = ElementFinder.Find(win, auto, automationId, name, controlType);
                return el is null ? null : ElementFinder.Describe(el);
            });
            if (info is null)
            {
                logger.Log("find_element", false, error: "Not found");
                return ToolResult.Fail("find_element", "ELEMENT_NOT_FOUND", $"No element matched id='{automationId}', name='{name}', type='{controlType}'.").ToJson();
            }
            logger.Log("find_element", true, info.Name ?? info.AutomationId);
            return ToolResult.Ok("find_element", "Element found.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("find_element", false, error: ex.Message);
            return ToolResult.Fail("find_element", "FIND_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "get_element_properties"), Description("Reads full UIA3 properties and bounding box for a control.")]
    public Task<string> GetElementProperties(string? automationId = null, string? name = null, string? controlType = null) =>
        FindElement(automationId, name, controlType);

    [McpServerTool(Name = "click_element"), Description("Clicks a WPF element semantically (Invoke/Click) by AutomationId, Name, or ControlType.")]
    public async Task<string> ClickElement(string? automationId = null, string? name = null, string? controlType = null)
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var (win, auto) = RequireSession();
                var el = ElementFinder.Find(win, auto, automationId, name, controlType)
                    ?? throw new InvalidOperationException($"Element not found (id='{automationId}', name='{name}', type='{controlType}').");
                var ct = el.Properties.ControlType.ValueOrDefault;
                if (ct == FlaUI.Core.Definitions.ControlType.RadioButton)
                {
                    // WPF RadioButton executes its navigation ICommand only on real Click(),
                    // not SelectionItemPattern.Select() (which only toggles IsChecked).
                    win.Focus();
                    el.Click();
                }
                else if (ct == FlaUI.Core.Definitions.ControlType.TabItem && el.Patterns.SelectionItem.IsSupported)
                {
                    el.Patterns.SelectionItem.Pattern.Select();
                }
                else if (el.Patterns.Invoke.IsSupported)
                {
                    el.Patterns.Invoke.Pattern.Invoke();
                }
                else
                {
                    el.Click();
                }
                return ElementFinder.Describe(el);
            });
            logger.Log("click_element", true, info.Name ?? info.AutomationId);
            return ToolResult.Ok("click_element", "Element clicked.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("click_element", false, error: ex.Message);
            return ToolResult.Fail("click_element", "CLICK_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "double_click_element"), Description("Double-clicks a WPF element by AutomationId, Name, or ControlType.")]
    public async Task<string> DoubleClickElement(string? automationId = null, string? name = null, string? controlType = null)
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var (win, auto) = RequireSession();
                var el = ElementFinder.Find(win, auto, automationId, name, controlType)
                    ?? throw new InvalidOperationException($"Element not found (id='{automationId}', name='{name}', type='{controlType}').");
                el.DoubleClick();
                return ElementFinder.Describe(el);
            });
            logger.Log("double_click_element", true, info.Name ?? info.AutomationId);
            return ToolResult.Ok("double_click_element", "Element double-clicked.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("double_click_element", false, error: ex.Message);
            return ToolResult.Fail("double_click_element", "DOUBLE_CLICK_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "type_text"), Description("Enters text into a WPF input control using ValuePattern or keyboard typing fallback.")]
    public async Task<string> TypeText(
        string text,
        string? automationId = null,
        string? name = null,
        string? controlType = "Edit",
        bool clearFirst = true)
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var (win, auto) = RequireSession();
                var el = ElementFinder.Find(win, auto, automationId, name, controlType)
                    ?? throw new InvalidOperationException($"Input element not found (id='{automationId}', name='{name}', type='{controlType}').");
                el.Focus();
                if (el.Patterns.Value.IsSupported && !el.Patterns.Value.Pattern.IsReadOnly.ValueOrDefault)
                {
                    el.Patterns.Value.Pattern.SetValue(clearFirst ? text : (el.Patterns.Value.Pattern.Value.ValueOrDefault ?? "") + text);
                }
                else
                {
                    if (clearFirst)
                    {
                        Keyboard.TypeSimultaneously(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_A);
                        Keyboard.Press(VirtualKeyShort.BACK);
                    }
                    Keyboard.Type(text);
                }
                return ElementFinder.Describe(el);
            });
            logger.Log("type_text", true, info.Name ?? info.AutomationId);
            return ToolResult.Ok("type_text", "Text entered.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("type_text", false, error: ex.Message);
            return ToolResult.Fail("type_text", "TYPE_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "press_key"), Description("Sends a single key press (e.g. RETURN, ESCAPE, TAB, DELETE, F5) to the focused AXION window.")]
    public async Task<string> PressKey(string key)
    {
        try
        {
            if (!Enum.TryParse<VirtualKeyShort>(key.Trim().ToUpperInvariant(), out var vk))
            {
                return ToolResult.Fail("press_key", "INVALID_KEY", $"Unknown VirtualKeyShort '{key}'. Example: RETURN, ESCAPE, TAB, DOWN, UP.").ToJson();
            }
            await sta.RunAsync(() =>
            {
                var (win, _) = RequireSession();
                win.Focus();
                Keyboard.Press(vk);
                return true;
            });
            logger.Log("press_key", true, key);
            return ToolResult.Ok("press_key", $"Pressed key '{vk}'.").ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("press_key", false, error: ex.Message);
            return ToolResult.Fail("press_key", "KEY_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "scroll_element"), Description("Scrolls a scrollable WPF control (DataGrid, ScrollViewer, List) up or down.")]
    public async Task<string> ScrollElement(
        string? automationId = null,
        string? name = null,
        string? controlType = null,
        string direction = "down",
        int steps = 3)
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var (win, auto) = RequireSession();
                var el = ElementFinder.Find(win, auto, automationId, name, controlType)
                    ?? throw new InvalidOperationException("Scrollable element not found.");
                var isUp = string.Equals(direction, "up", StringComparison.OrdinalIgnoreCase);
                if (el.Patterns.Scroll.IsSupported)
                {
                    var amount = isUp ? FlaUI.Core.Definitions.ScrollAmount.SmallDecrement : FlaUI.Core.Definitions.ScrollAmount.SmallIncrement;
                    for (var i = 0; i < Math.Clamp(steps, 1, 20); i++)
                    {
                        el.Patterns.Scroll.Pattern.Scroll(FlaUI.Core.Definitions.ScrollAmount.NoAmount, amount);
                    }
                }
                else
                {
                    el.Focus();
                    Mouse.Scroll(isUp ? steps : -steps);
                }
                return ElementFinder.Describe(el);
            });
            logger.Log("scroll_element", true, $"{direction} x{steps}");
            return ToolResult.Ok("scroll_element", $"Scrolled {direction}.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("scroll_element", false, error: ex.Message);
            return ToolResult.Fail("scroll_element", "SCROLL_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "select_dropdown_option"), Description("Expands a ComboBox and selects an option by visible text.")]
    public async Task<string> SelectDropdownOption(
        string optionText,
        string? automationId = null,
        string? name = null)
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var (win, auto) = RequireSession();
                var el = ElementFinder.Find(win, auto, automationId, name, "ComboBox")
                    ?? throw new InvalidOperationException($"ComboBox not found (id='{automationId}', name='{name}').");
                if (el.Patterns.ExpandCollapse.IsSupported)
                {
                    el.Patterns.ExpandCollapse.Pattern.Expand();
                }
                var option = ElementFinder.Find(win, auto, null, optionText, "ListItem")
                    ?? throw new InvalidOperationException($"Option '{optionText}' not found in ComboBox.");
                if (option.Patterns.SelectionItem.IsSupported)
                {
                    option.Patterns.SelectionItem.Pattern.Select();
                }
                else
                {
                    option.Click();
                }
                return ElementFinder.Describe(el);
            });
            logger.Log("select_dropdown_option", true, optionText);
            return ToolResult.Ok("select_dropdown_option", $"Selected '{optionText}'.", element: info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("select_dropdown_option", false, error: ex.Message);
            return ToolResult.Fail("select_dropdown_option", "SELECT_FAILED", ex.Message).ToJson();
        }
    }

    [McpServerTool(Name = "read_element_text"), Description("Reads the value, text, selected item, or accessible name from a WPF control.")]
    public async Task<string> ReadElementText(string? automationId = null, string? name = null, string? controlType = null)
    {
        try
        {
            var info = await sta.RunAsync(() =>
            {
                var (win, auto) = RequireSession();
                var el = ElementFinder.Find(win, auto, automationId, name, controlType)
                    ?? throw new InvalidOperationException("Element not found.");
                return ElementFinder.Describe(el);
            });
            logger.Log("read_element_text", true, info.Text);
            return ToolResult.Ok("read_element_text", "Text read.", new { text = info.Text }, info).ToJson();
        }
        catch (Exception ex)
        {
            logger.Log("read_element_text", false, error: ex.Message);
            return ToolResult.Fail("read_element_text", "READ_FAILED", ex.Message).ToJson();
        }
    }
}
