using Axion.Automation.Mcp.Models;

namespace Axion.Automation.Mcp.Abstractions;

/// <summary>
/// Discovered top-level Windows application window metadata.
/// </summary>
public sealed class WindowSummary
{
    public long Handle { get; init; }
    public int ProcessId { get; init; }
    public string ProcessName { get; init; } = "";
    public string Title { get; init; } = "";
    public bool IsMinimized { get; init; }
    public bool IsMaximized { get; init; }
    public bool IsForeground { get; init; }
    public bool IsResponding { get; init; } = true;
    public BoundingBoxInfo? Bounds { get; init; }
}

/// <summary>
/// UIA3 pattern availability snapshot inspected BEFORE interacting with any control.
/// </summary>
public sealed class ElementCapabilities
{
    public bool Invoke { get; init; }
    public bool SelectionItem { get; init; }
    public bool Toggle { get; init; }
    public bool Value { get; init; }
    public bool ValueReadOnly { get; init; }
    public bool ExpandCollapse { get; init; }
    public bool Scroll { get; init; }
    public bool Text { get; init; }
    public bool Selection { get; init; }

    public string[] SupportedNames()
    {
        var list = new List<string>();
        if (Invoke) { list.Add("Invoke"); }
        if (SelectionItem) { list.Add("SelectionItem"); }
        if (Toggle) { list.Add("Toggle"); }
        if (Value) { list.Add(ValueReadOnly ? "Value(ReadOnly)" : "Value"); }
        if (ExpandCollapse) { list.Add("ExpandCollapse"); }
        if (Scroll) { list.Add("Scroll"); }
        if (Text) { list.Add("Text"); }
        if (Selection) { list.Add("Selection"); }
        return list.ToArray();
    }
}

/// <summary>
/// Structured result returned by an adapter interaction, explicitly recording
/// which strategy succeeded (or failed).
/// </summary>
public sealed class AdapterActionResult
{
    public bool Success { get; init; }
    public string StrategyUsed { get; init; } = "NONE";
    public string? ErrorCode { get; init; }
    public string? Detail { get; init; }
    public ElementInfo? Element { get; init; }

    public static AdapterActionResult Ok(string strategy, ElementInfo? element = null, string? detail = null) =>
        new() { Success = true, StrategyUsed = strategy, Element = element, Detail = detail };

    public static AdapterActionResult Fail(string errorCode, string detail, string strategy = "NONE", ElementInfo? element = null) =>
        new() { Success = false, ErrorCode = errorCode, Detail = detail, StrategyUsed = strategy, Element = element };
}

/// <summary>
/// Common contract for Windows UI access adapters (UIA3, Win32, Fallback).
/// </summary>
public interface IUiAccessAdapter
{
    string Name { get; }
}
