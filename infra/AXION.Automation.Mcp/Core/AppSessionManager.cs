using System.Diagnostics;
using System.Runtime.InteropServices;
using Axion.Automation.Mcp.Adapters;
using FlaUI.Core;
using FlaUI.Core.AutomationElements;
using FlaUI.UIA3;

namespace Axion.Automation.Mcp.Core;

/// <summary>
/// Manages the lifecycle of the explicitly allowed AXION WPF application instance.
/// Enforces isolated LOCALAPPDATA test databases by default and rejects arbitrary executables.
/// </summary>
public sealed class AppSessionManager : IDisposable
{
    private readonly object _lock = new();
    private FlaUI.Core.Application? _app;
    private UIA3Automation? _automation;

    [DllImport("user32.dll")]
    private static extern int GetSystemMetrics(int nIndex);

    private const int SM_CXSCREEN = 0;
    private const int SM_CYSCREEN = 1;

    private static void EnsureWindowOnPrimaryScreen(Window? win)
    {
        if (win is null) { return; }
        try
        {
            var hwnd = win.Properties.NativeWindowHandle.ValueOrDefault;
            if (hwnd == IntPtr.Zero) { return; }

            var win32 = new Win32Adapter();
            var screenW = GetSystemMetrics(SM_CXSCREEN);
            var screenH = GetSystemMetrics(SM_CYSCREEN);
            var rect = win.BoundingRectangle;

            bool isOffScreen = rect.Left < 0 || rect.Top < 0 ||
                               (screenW > 0 && rect.Left >= screenW - 100) ||
                               (screenH > 0 && rect.Top >= screenH - 100);

            if (isOffScreen && screenW > 400 && screenH > 300)
            {
                var targetW = Math.Clamp(rect.Width > 0 ? rect.Width : 1280, 900, screenW - 40);
                var targetH = Math.Clamp(rect.Height > 0 ? rect.Height : 760, 640, screenH - 60);
                win32.RestoreAndActivate(hwnd);
                win32.ResizeAndMove(hwnd, 20, 20, targetW, targetH);
            }
            else
            {
                win32.RestoreAndActivate(hwnd);
            }
        }
        catch
        {
            // Best-effort initial placement; never fail launch.
        }
    }

    public string? ActiveExecutablePath { get; private set; }
    public string? IsolatedDataDir { get; private set; }
    public int? ProcessId => _app is { HasExited: false } ? _app.ProcessId : null;
    public bool IsRunning => _app is { HasExited: false };

    public static string? ResolveDefaultAxionExecutable(string? requestedPath = null)
    {
        if (!string.IsNullOrWhiteSpace(requestedPath))
        {
            var full = Path.GetFullPath(requestedPath);
            var fileName = Path.GetFileName(full);
            if (!string.Equals(fileName, "Axion.Desktop.exe", StringComparison.OrdinalIgnoreCase))
            {
                throw new UnauthorizedAccessException(
                    $"Automation is restricted strictly to 'Axion.Desktop.exe'. Refused '{fileName}'.");
            }
            if (!File.Exists(full))
            {
                throw new FileNotFoundException($"Configured AXION executable not found: {full}", full);
            }
            return full;
        }

        // Default repository search paths (Debug, then Release)
        var candidates = new[]
        {
            @"D:\AXION-Inventory\desktop\Axion.Desktop\bin\Debug\net10.0-windows\Axion.Desktop.exe",
            @"D:\AXION-Inventory\desktop\Axion.Desktop\bin\Release\net10.0-windows\Axion.Desktop.exe"
        };
        return candidates.FirstOrDefault(File.Exists);
    }

    public (int Pid, string ExePath, string DataDir, string WindowTitle) Launch(
        string? executablePath = null,
        bool useIsolatedDataDir = true,
        bool allowProductionData = false,
        int waitTimeoutMs = 15_000)
    {
        lock (_lock)
        {
            if (!useIsolatedDataDir && !allowProductionData)
            {
                throw new UnauthorizedAccessException(
                    "Refusing to launch against production data directory without explicit allowProductionData=true.");
            }

            if (IsRunning)
            {
                var existingWin = GetMainWindowInternal(TimeSpan.FromSeconds(2));
                return (_app!.ProcessId, ActiveExecutablePath ?? "", IsolatedDataDir ?? "", existingWin?.Title ?? "");
            }

            var exe = ResolveDefaultAxionExecutable(executablePath)
                ?? throw new FileNotFoundException(
                    "Could not locate Axion.Desktop.exe. Build the solution or pass executablePath explicitly.");

            var psi = new ProcessStartInfo
            {
                FileName = exe,
                WorkingDirectory = Path.GetDirectoryName(exe) ?? Environment.CurrentDirectory,
                UseShellExecute = false
            };

            string dataDir;
            if (useIsolatedDataDir)
            {
                dataDir = Path.Combine(Path.GetTempPath(), "axion-mcp-data", $"session-{Guid.NewGuid():N}"[..16]);
                Directory.CreateDirectory(dataDir);
                psi.Environment["AXION_DATA_DIR"] = dataDir;
                psi.Environment["LOCALAPPDATA"] = dataDir;
            }
            else
            {
                dataDir = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            }

            _automation?.Dispose();
            _automation = new UIA3Automation();
            _app = FlaUI.Core.Application.Launch(psi);
            ActiveExecutablePath = exe;
            IsolatedDataDir = dataDir;

            var win = GetMainWindowInternal(TimeSpan.FromMilliseconds(waitTimeoutMs));
            EnsureWindowOnPrimaryScreen(win);
            return (_app.ProcessId, exe, dataDir, win?.Title ?? "");
        }
    }

    public Window? GetMainWindow(TimeSpan? timeout = null)
    {
        lock (_lock)
        {
            return GetMainWindowInternal(timeout ?? TimeSpan.FromSeconds(5));
        }
    }

    private Window? GetMainWindowInternal(TimeSpan timeout)
    {
        if (_app is null || _automation is null || _app.HasExited)
        {
            return null;
        }
        try
        {
            return _app.GetMainWindow(_automation, timeout);
        }
        catch
        {
            return null;
        }
    }

    public UIA3Automation? Automation
    {
        get { lock (_lock) { return _automation; } }
    }

    public (bool Closed, string Reason) Close(bool force = false)
    {
        lock (_lock)
        {
            if (_app is null)
            {
                return (true, "No active AXION process.");
            }
            if (_app.HasExited)
            {
                CleanupHandles();
                return (true, "Process had already exited.");
            }
            try
            {
                if (force)
                {
                    _app.Kill();
                }
                else
                {
                    _app.Close();
                    if (!_app.WaitWhileMainHandleIsMissing(TimeSpan.FromSeconds(3)))
                    {
                        _app.Kill();
                    }
                }
                CleanupHandles();
                return (true, force ? "Process forcefully terminated." : "Process closed cleanly.");
            }
            catch (Exception ex)
            {
                CleanupHandles();
                return (false, $"Failed to close process: {ex.Message}");
            }
        }
    }

    private void CleanupHandles()
    {
        try { _app?.Dispose(); } catch { }
        try { _automation?.Dispose(); } catch { }
        _app = null;
        _automation = null;
    }

    public void Dispose() => Close(force: true);
}
