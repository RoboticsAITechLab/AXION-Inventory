using System.Drawing;
using Axion.Automation.Mcp.Abstractions;
using Axion.Automation.Mcp.Core;
using FlaUI.Core.AutomationElements;
using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;

namespace Axion.Automation.Mcp.Adapters;

/// <summary>
/// Deterministic 4-stage fallback executor:
/// 1. Primary UIA3 pattern
/// 2. Alternate UIA3 pattern (handled inside Uia3Adapter)
/// 3. Keyboard activation (Focus + Space/Return)
/// 4. Verified live bounding-rectangle mouse click (NEVER stale screenshot coordinates)
/// </summary>
public sealed class KeyboardMouseFallback(Uia3Adapter uia3, Win32Adapter win32) : IUiAccessAdapter
{
    public string Name => "KeyboardMouseFallback";

    public AdapterActionResult ClickWithFallback(Window root, AutomationElement el)
    {
        var primary = uia3.TryActivateElement(el);
        if (primary.Success) { return primary; }
        if (primary.ErrorCode == "ELEMENT_DISABLED") { return primary; }

        // Ensure window is restored & active before keyboard/mouse fallbacks
        var hwnd = root.Properties.NativeWindowHandle.ValueOrDefault;
        if (hwnd != IntPtr.Zero) { win32.RestoreAndActivate(hwnd); }

        // Stage 3: Keyboard activation
        try
        {
            el.Focus();
            Keyboard.Press(VirtualKeyShort.RETURN);
            return AdapterActionResult.Ok("Fallback.Keyboard.RETURN", ElementFinder.Describe(el));
        }
        catch { /* Proceed to verified-bounds mouse click. */ }

        // Stage 4: Verified live screen-bounds mouse click
        var info = ElementFinder.Describe(el);
        if (info.IsOffscreen || info.BoundingBox is null || info.BoundingBox.Width <= 0 || info.BoundingBox.Height <= 0)
        {
            return AdapterActionResult.Fail(
                "PATTERN_UNSUPPORTED",
                "Element has no supported UIA pattern and no valid on-screen bounding box for fallback click.",
                Name,
                info);
        }

        var center = new Point(
            info.BoundingBox.X + info.BoundingBox.Width / 2,
            info.BoundingBox.Y + info.BoundingBox.Height / 2);
        Mouse.Click(center);
        return AdapterActionResult.Ok("Fallback.Mouse.VerifiedBounds", ElementFinder.Describe(el), $"Clicked verified point ({center.X},{center.Y})");
    }

    public AdapterActionResult TypeWithFallback(Window root, AutomationElement el, string text, bool clearFirst = true)
    {
        var primary = uia3.TrySetValue(el, text, clearFirst);
        if (primary.Success) { return primary; }
        if (primary.ErrorCode == "ELEMENT_DISABLED") { return primary; }

        var hwnd = root.Properties.NativeWindowHandle.ValueOrDefault;
        if (hwnd != IntPtr.Zero) { win32.RestoreAndActivate(hwnd); }

        el.Focus();
        if (clearFirst)
        {
            Keyboard.TypeSimultaneously(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_A);
            Keyboard.Press(VirtualKeyShort.BACK);
        }
        Keyboard.Type(text);
        return AdapterActionResult.Ok("Fallback.Keyboard.Type", ElementFinder.Describe(el));
    }
}
