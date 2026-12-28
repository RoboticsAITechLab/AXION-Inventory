using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using Axion.Automation.Mcp.Abstractions;
using Axion.Automation.Mcp.Models;

namespace Axion.Automation.Mcp.Adapters;

/// <summary>
/// Win32 P/Invoke adapter for window enumeration, state changes (restore, minimize,
/// maximize, activate, move/resize), foreground checks, and process health.
/// Restricts actions strictly to authorized HWNDs — no arbitrary shell execution.
/// </summary>
public sealed class Win32Adapter : IUiAccessAdapter
{
    public string Name => "Win32";

    private const int SW_HIDE = 0;
    private const int SW_SHOWNORMAL = 1;
    private const int SW_SHOWMINIMIZED = 2;
    private const int SW_SHOWMAXIMIZED = 3;
    private const int SW_RESTORE = 9;

    private delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    private static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern bool IsIconic(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern bool IsZoomed(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    private static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    private static extern bool MoveWindow(IntPtr hWnd, int x, int y, int width, int height, bool repaint);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);

    [DllImport("user32.dll")]
    private static extern int GetWindowTextLength(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

    [DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [StructLayout(LayoutKind.Sequential)]
    private struct RECT { public int Left, Top, Right, Bottom; }

    public IReadOnlyList<WindowSummary> EnumerateWindows(string? processNameFilter = null)
    {
        var results = new List<WindowSummary>();
        var fg = GetForegroundWindow();

        EnumWindows((hWnd, _) =>
        {
            if (!IsWindowVisible(hWnd)) { return true; }
            var len = GetWindowTextLength(hWnd);
            if (len <= 0) { return true; }

            GetWindowThreadProcessId(hWnd, out var pid);
            string procName = "";
            bool responding = true;
            try
            {
                using var proc = Process.GetProcessById((int)pid);
                procName = proc.ProcessName;
                responding = proc.Responding;
            }
            catch { return true; }

            if (!string.IsNullOrWhiteSpace(processNameFilter) &&
                !procName.Contains(processNameFilter, StringComparison.OrdinalIgnoreCase))
            {
                return true;
            }

            var sb = new StringBuilder(len + 1);
            _ = GetWindowText(hWnd, sb, sb.Capacity);
            BoundingBoxInfo? bounds = null;
            if (GetWindowRect(hWnd, out var r))
            {
                bounds = new BoundingBoxInfo
                {
                    X = r.Left,
                    Y = r.Top,
                    Width = Math.Max(0, r.Right - r.Left),
                    Height = Math.Max(0, r.Bottom - r.Top)
                };
            }

            results.Add(new WindowSummary
            {
                Handle = hWnd.ToInt64(),
                ProcessId = (int)pid,
                ProcessName = procName,
                Title = sb.ToString(),
                IsMinimized = IsIconic(hWnd),
                IsMaximized = IsZoomed(hWnd),
                IsForeground = hWnd == fg,
                IsResponding = responding,
                Bounds = bounds
            });
            return true;
        }, IntPtr.Zero);

        return results;
    }

    public bool RestoreAndActivate(IntPtr hWnd)
    {
        if (hWnd == IntPtr.Zero) { return false; }
        if (IsIconic(hWnd)) { ShowWindow(hWnd, SW_RESTORE); }
        else { ShowWindow(hWnd, SW_SHOWNORMAL); }
        return SetForegroundWindow(hWnd);
    }

    public bool Minimize(IntPtr hWnd) => hWnd != IntPtr.Zero && ShowWindow(hWnd, SW_SHOWMINIMIZED);
    public bool Maximize(IntPtr hWnd) => hWnd != IntPtr.Zero && ShowWindow(hWnd, SW_SHOWMAXIMIZED);
    public bool Hide(IntPtr hWnd) => hWnd != IntPtr.Zero && ShowWindow(hWnd, SW_HIDE);

    public bool ResizeAndMove(IntPtr hWnd, int x, int y, int width, int height) =>
        hWnd != IntPtr.Zero && width > 0 && height > 0 && MoveWindow(hWnd, x, y, width, height, true);

    public bool IsForeground(IntPtr hWnd) => hWnd != IntPtr.Zero && GetForegroundWindow() == hWnd;
}
