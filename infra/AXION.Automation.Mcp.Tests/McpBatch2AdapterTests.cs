using Axion.Automation.Mcp.Abstractions;
using Axion.Automation.Mcp.Adapters;
using Xunit;

namespace AXION.Automation.Mcp.Tests;

public sealed class McpBatch2AdapterTests
{
    [Fact]
    public void ElementCapabilities_Lists_Only_Supported_Patterns()
    {
        var caps = new ElementCapabilities
        {
            SelectionItem = true,
            Value = true,
            ValueReadOnly = true,
            Scroll = true
        };
        var names = caps.SupportedNames();
        Assert.Contains("SelectionItem", names);
        Assert.Contains("Value(ReadOnly)", names);
        Assert.Contains("Scroll", names);
        Assert.DoesNotContain("Invoke", names);
    }

    [Fact]
    public void AdapterActionResult_Preserves_Strategy_And_ErrorCode()
    {
        var ok = AdapterActionResult.Ok("UIA3.SelectionItem.Select");
        Assert.True(ok.Success);
        Assert.Equal("UIA3.SelectionItem.Select", ok.StrategyUsed);

        var fail = AdapterActionResult.Fail("ELEMENT_DISABLED", "Button is disabled.");
        Assert.False(fail.Success);
        Assert.Equal("ELEMENT_DISABLED", fail.ErrorCode);
    }

    [Fact]
    public void Win32Adapter_EnumerateWindows_Handles_NonMatching_Filter_Safely()
    {
        var win32 = new Win32Adapter();
        var list = win32.EnumerateWindows("__nonexistent_process_xyz_999__");
        Assert.Empty(list);
        Assert.False(win32.RestoreAndActivate(IntPtr.Zero));
        Assert.False(win32.ResizeAndMove(IntPtr.Zero, 0, 0, 100, 100));
    }
}
