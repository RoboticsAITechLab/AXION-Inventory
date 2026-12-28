using Axion.Automation.Mcp.Models;
using FlaUI.Core.AutomationElements;
using FlaUI.Core.Definitions;
using FlaUI.Core.Patterns;
using FlaUI.UIA3;

namespace Axion.Automation.Mcp.Core;

/// <summary>
/// Semantic-first WPF UI Automation element resolver and inspector.
/// Resolution priority: AutomationId -> Name + ControlType -> Name -> ControlType.
/// </summary>
public static class ElementFinder
{
    public static AutomationElement? Find(
        Window root,
        UIA3Automation automation,
        string? automationId = null,
        string? name = null,
        string? controlType = null)
    {
        var cf = automation.ConditionFactory;
        var parsedType = ParseControlType(controlType);

        if (!string.IsNullOrWhiteSpace(automationId))
        {
            var el = parsedType.HasValue
                ? root.FindFirstDescendant(cf.ByAutomationId(automationId).And(cf.ByControlType(parsedType.Value)))
                : root.FindFirstDescendant(cf.ByAutomationId(automationId));
            if (el is not null) { return el; }
        }

        if (!string.IsNullOrWhiteSpace(name))
        {
            var el = parsedType.HasValue
                ? root.FindFirstDescendant(cf.ByName(name).And(cf.ByControlType(parsedType.Value)))
                : root.FindFirstDescendant(cf.ByName(name));
            if (el is not null) { return el; }

            // Fallback: case-insensitive substring match against descendants
            var all = parsedType.HasValue
                ? root.FindAllDescendants(cf.ByControlType(parsedType.Value))
                : root.FindAllDescendants();
            return all.FirstOrDefault(e =>
                SafeGet(() => e.Properties.Name.ValueOrDefault)?.Contains(name, StringComparison.OrdinalIgnoreCase) == true);
        }

        if (parsedType.HasValue)
        {
            return root.FindFirstDescendant(cf.ByControlType(parsedType.Value));
        }

        return null;
    }

    public static ControlType? ParseControlType(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) { return null; }
        return Enum.TryParse<ControlType>(raw.Trim(), ignoreCase: true, out var ct) ? ct : null;
    }

    public static ElementInfo Describe(AutomationElement el)
    {
        BoundingBoxInfo? box = null;
        try
        {
            var rect = el.BoundingRectangle;
            box = new BoundingBoxInfo
            {
                X = (int)rect.X,
                Y = (int)rect.Y,
                Width = (int)rect.Width,
                Height = (int)rect.Height
            };
        }
        catch { }

        return new ElementInfo
        {
            AutomationId = SafeGet(() => el.Properties.AutomationId.ValueOrDefault),
            Name = SafeGet(() => el.Properties.Name.ValueOrDefault),
            ControlType = SafeGet(() => el.Properties.ControlType.ValueOrDefault.ToString()),
            ClassName = SafeGet(() => el.Properties.ClassName.ValueOrDefault),
            IsEnabled = SafeGet(() => el.Properties.IsEnabled.ValueOrDefault),
            IsOffscreen = SafeGet(() => el.Properties.IsOffscreen.ValueOrDefault),
            HasFocus = SafeGet(() => el.Properties.HasKeyboardFocus.ValueOrDefault),
            BoundingBox = box,
            Text = ReadText(el)
        };
    }

    public static string? ReadText(AutomationElement el)
    {
        try
        {
            if (el.Patterns.Value.IsSupported)
            {
                return el.Patterns.Value.Pattern.Value.ValueOrDefault;
            }
            if (el.Patterns.Text.IsSupported)
            {
                return el.Patterns.Text.Pattern.DocumentRange.GetText(-1);
            }
            if (el.Patterns.Selection.IsSupported)
            {
                var selected = el.Patterns.Selection.Pattern.Selection.ValueOrDefault;
                if (selected is { Length: > 0 })
                {
                    return string.Join(", ", selected.Select(s => s.Properties.Name.ValueOrDefault));
                }
            }
            return SafeGet(() => el.Properties.Name.ValueOrDefault);
        }
        catch
        {
            return null;
        }
    }

    public static object BuildTreeNode(AutomationElement el, int maxDepth, int currentDepth = 0)
    {
        var info = Describe(el);
        if (currentDepth >= maxDepth)
        {
            return new { info.AutomationId, info.Name, info.ControlType, info.IsEnabled, info.IsOffscreen };
        }

        var children = new List<object>();
        try
        {
            foreach (var child in el.FindAllChildren().Take(80))
            {
                children.Add(BuildTreeNode(child, maxDepth, currentDepth + 1));
            }
        }
        catch { }

        return new
        {
            info.AutomationId,
            info.Name,
            info.ControlType,
            info.IsEnabled,
            info.IsOffscreen,
            info.BoundingBox,
            children
        };
    }

    private static T? SafeGet<T>(Func<T> getter)
    {
        try { return getter(); }
        catch { return default; }
    }
}
