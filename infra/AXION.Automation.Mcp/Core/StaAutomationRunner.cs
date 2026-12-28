using System.Collections.Concurrent;

namespace Axion.Automation.Mcp.Core;

/// <summary>
/// Serializes all Windows UI Automation (FlaUI / COM UIA3) work onto a single
/// dedicated STA thread with explicit per-action timeouts and emergency-stop support.
/// </summary>
public sealed class StaAutomationRunner : IDisposable
{
    private readonly BlockingCollection<Action> _queue = new();
    private readonly Thread _staThread;
    private volatile bool _disposed;

    public string StopSentinelPath { get; }

    public StaAutomationRunner(string? stopSentinelPath = null)
    {
        StopSentinelPath = string.IsNullOrWhiteSpace(stopSentinelPath)
            ? Path.Combine(Path.GetTempPath(), "axion-mcp", "EMERGENCY_STOP")
            : stopSentinelPath;
        Directory.CreateDirectory(Path.GetDirectoryName(StopSentinelPath)!);

        _staThread = new Thread(RunLoop)
        {
            IsBackground = true,
            Name = "AxionMcp-STA-Worker"
        };
        _staThread.SetApartmentState(ApartmentState.STA);
        _staThread.Start();
    }

    public bool IsEmergencyStopped => File.Exists(StopSentinelPath);

    private void RunLoop()
    {
        foreach (var work in _queue.GetConsumingEnumerable())
        {
            try { work(); }
            catch { /* Individual TaskCompletionSource handles exception propagation. */ }
        }
    }

    public Task<T> RunAsync<T>(Func<T> func, int timeoutMs = 10_000)
    {
        if (_disposed)
        {
            throw new ObjectDisposedException(nameof(StaAutomationRunner));
        }
        if (IsEmergencyStopped)
        {
            throw new InvalidOperationException(
                $"Emergency stop is active (sentinel present at '{StopSentinelPath}'). Delete the sentinel file to resume automation.");
        }

        var tcs = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        _queue.Add(() =>
        {
            try
            {
                tcs.TrySetResult(func());
            }
            catch (Exception ex)
            {
                tcs.TrySetException(ex);
            }
        });

        return WaitWithTimeoutAsync(tcs.Task, timeoutMs);
    }

    private static async Task<T> WaitWithTimeoutAsync<T>(Task<T> task, int timeoutMs)
    {
        using var cts = new CancellationTokenSource();
        var completed = await Task.WhenAny(task, Task.Delay(timeoutMs, cts.Token)).ConfigureAwait(false);
        if (completed == task)
        {
            await cts.CancelAsync().ConfigureAwait(false);
            return await task.ConfigureAwait(false);
        }
        throw new TimeoutException($"UI Automation operation timed out after {timeoutMs} ms.");
    }

    public void Dispose()
    {
        if (_disposed) { return; }
        _disposed = true;
        _queue.CompleteAdding();
        _staThread.Join(TimeSpan.FromSeconds(2));
        _queue.Dispose();
    }
}
