using Axion.Automation.Mcp.Abstractions;
using Axion.Automation.Mcp.Core;
using FlaUI.Core.AutomationElements;
using FlaUI.Core.Definitions;

namespace Axion.Automation.Mcp.Adapters;

/// <summary>
/// Semantic-first FlaUI UIA3 adapter that explicitly inspects supported UIA patterns
/// before attempting any interaction. Never assumes every control supports Invoke.
/// </summary>
public sealed class Uia3Adapter : IUiAccessAdapter
{
    public string Name => "UIA3";

    public ElementCapabilities InspectCapabilities(AutomationElement el)
    {
        var p = el.Patterns;
        return new ElementCapabilities
        {
            Invoke = Safe(() => p.Invoke.IsSupported),
            SelectionItem = Safe(() => p.SelectionItem.IsSupported),
            Toggle = Safe(() => p.Toggle.IsSupported),
            Value = Safe(() => p.Value.IsSupported),
            ValueReadOnly = Safe(() => p.Value.IsSupported && p.Value.Pattern.IsReadOnly.ValueOrDefault),
            ExpandCollapse = Safe(() => p.ExpandCollapse.IsSupported),
            Scroll = Safe(() => p.Scroll.IsSupported),
            Text = Safe(() => p.Text.IsSupported),
            Selection = Safe(() => p.Selection.IsSupported)
        };
    }

    public AdapterActionResult TryActivateElement(AutomationElement el)
    {
        var info = ElementFinder.Describe(el);
        if (!info.IsEnabled)
        {
            return AdapterActionResult.Fail("ELEMENT_DISABLED", "Target control is disabled.", Name, info);
        }

        var caps = InspectCapabilities(el);
        if (caps.SelectionItem)
        {
            el.Patterns.SelectionItem.Pattern.Select();
            return AdapterActionResult.Ok("UIA3.SelectionItem.Select", ElementFinder.Describe(el));
        }
        if (caps.Invoke)
        {
            el.Patterns.Invoke.Pattern.Invoke();
            return AdapterActionResult.Ok("UIA3.Invoke.Invoke", ElementFinder.Describe(el));
        }
        if (caps.Toggle)
        {
            el.Patterns.Toggle.Pattern.Toggle();
            return AdapterActionResult.Ok("UIA3.Toggle.Toggle", ElementFinder.Describe(el));
        }
        if (caps.ExpandCollapse)
        {
            el.Patterns.ExpandCollapse.Pattern.Expand();
            return AdapterActionResult.Ok("UIA3.ExpandCollapse.Expand", ElementFinder.Describe(el));
        }
        return AdapterActionResult.Fail(
            "PATTERN_UNSUPPORTED",
            $"Control ({info.ControlType}) does not support SelectionItem, Invoke, Toggle, or ExpandCollapse.",
            Name,
            info);
    }

    public AdapterActionResult TrySetValue(AutomationElement el, string value, bool clearFirst = true)
    {
        var info = ElementFinder.Describe(el);
        if (!info.IsEnabled)
        {
            return AdapterActionResult.Fail("ELEMENT_DISABLED", "Target input is disabled.", Name, info);
        }
        var caps = InspectCapabilities(el);
        if (!caps.Value || caps.ValueReadOnly)
        {
            return AdapterActionResult.Fail("PATTERN_UNSUPPORTED", "Control does not expose a writable ValuePattern.", Name, info);
        }
        var next = clearFirst ? value : (el.Patterns.Value.Pattern.Value.ValueOrDefault ?? "") + value;
        el.Patterns.Value.Pattern.SetValue(next);
        return AdapterActionResult.Ok("UIA3.Value.SetValue", ElementFinder.Describe(el));
    }

    public AdapterActionResult TryToggle(AutomationElement el, bool? targetState = null)
    {
        var info = ElementFinder.Describe(el);
        if (!info.IsEnabled)
        {
            return AdapterActionResult.Fail("ELEMENT_DISABLED", "Target toggle is disabled.", Name, info);
        }
        var caps = InspectCapabilities(el);
        if (!caps.Toggle)
        {
            return AdapterActionResult.Fail("PATTERN_UNSUPPORTED", "Control does not support TogglePattern.", Name, info);
        }
        if (targetState.HasValue)
        {
            var desired = targetState.Value ? ToggleState.On : ToggleState.Off;
            if (el.Patterns.Toggle.Pattern.ToggleState.ValueOrDefault != desired)
            {
                el.Patterns.Toggle.Pattern.Toggle();
            }
        }
        else
        {
            el.Patterns.Toggle.Pattern.Toggle();
        }
        return AdapterActionResult.Ok("UIA3.Toggle", ElementFinder.Describe(el));
    }

    private static bool Safe(Func<bool> fn)
    {
        try { return fn(); }
        catch { return false; }
    }
}
