using Axion.Automation.Mcp.Core;

namespace Axion.Automation.Mcp.Orchestration;

/// <summary>
/// Execution envelope returned by AutomationOrchestrator containing strategy,
/// attempts count, duration, recovery hint, and structured error code.
/// </summary>
public sealed class OrchestratedOutcome<T>
{
    public bool Success { get; init; }
    public string ActionName { get; init; } = "";
    public int Attempts { get; init; }
    public long DurationMs { get; init; }
    public string? ErrorCode { get; init; }
    public string? ErrorDetail { get; init; }
    public string? RecoveryHint { get; init; }
    public T? Value { get; init; }
}

/// <summary>
/// Central automation orchestrator providing transient retry policies,
/// cancellation tokens, structured error-code mapping, and recovery hints.
/// </summary>
public sealed class AutomationOrchestrator(ActionLogger logger)
{
    public async Task<OrchestratedOutcome<T>> ExecuteAsync<T>(
        string actionName,
        Func<CancellationToken, Task<T>> operation,
        int maxAttempts = 2,
        int retryDelayMs = 200,
        CancellationToken cancellationToken = default)
    {
        var sw = System.Diagnostics.Stopwatch.StartNew();
        var attempts = 0;
        var clampedAttempts = Math.Clamp(maxAttempts, 1, 5);
        Exception? lastEx = null;

        while (attempts < clampedAttempts)
        {
            attempts++;
            try
            {
                cancellationToken.ThrowIfCancellationRequested();
                var value = await operation(cancellationToken).ConfigureAwait(false);
                sw.Stop();
                logger.Log(actionName, true, $"attempts={attempts}, ms={sw.ElapsedMilliseconds}");
                return new OrchestratedOutcome<T>
                {
                    Success = true,
                    ActionName = actionName,
                    Attempts = attempts,
                    DurationMs = sw.ElapsedMilliseconds,
                    Value = value
                };
            }
            catch (OperationCanceledException oce)
            {
                sw.Stop();
                logger.Log(actionName, false, error: "OPERATION_CANCELLED");
                return new OrchestratedOutcome<T>
                {
                    Success = false,
                    ActionName = actionName,
                    Attempts = attempts,
                    DurationMs = sw.ElapsedMilliseconds,
                    ErrorCode = "OPERATION_CANCELLED",
                    ErrorDetail = oce.Message,
                    RecoveryHint = "Retry without cancelling or increase the operation timeout."
                };
            }
            catch (Exception ex) when (IsTransient(ex) && attempts < clampedAttempts)
            {
                lastEx = ex;
                await Task.Delay(Math.Clamp(retryDelayMs, 50, 2_000), cancellationToken).ConfigureAwait(false);
            }
            catch (Exception ex)
            {
                lastEx = ex;
                break;
            }
        }

        sw.Stop();
        var (code, hint) = MapError(lastEx);
        logger.Log(actionName, false, error: $"{code}: {lastEx?.Message}");
        return new OrchestratedOutcome<T>
        {
            Success = false,
            ActionName = actionName,
            Attempts = attempts,
            DurationMs = sw.ElapsedMilliseconds,
            ErrorCode = code,
            ErrorDetail = lastEx?.Message ?? "Unknown failure.",
            RecoveryHint = hint
        };
    }

    private static bool IsTransient(Exception ex) =>
        ex is TimeoutException || ex is System.Runtime.InteropServices.COMException;

    public static (string Code, string RecoveryHint) MapError(Exception? ex) => ex switch
    {
        TimeoutException => ("TIMEOUT", "Increase timeoutMs or verify the target application is responsive."),
        UnauthorizedAccessException => ("PERMISSION_DENIED", "Check executable allowlist and explicit test-data authorization."),
        OperationCanceledException => ("OPERATION_CANCELLED", "Operation was cancelled by caller or emergency stop."),
        InvalidOperationException ioe when ioe.Message.Contains("Emergency stop", StringComparison.OrdinalIgnoreCase)
            => ("OPERATION_CANCELLED", "Remove %TEMP%\\axion-mcp\\EMERGENCY_STOP to resume automation."),
        InvalidOperationException ioe when ioe.Message.Contains("crashed", StringComparison.OrdinalIgnoreCase)
            => ("APPLICATION_CRASHED", "Check diagnostics_capture_crash and relaunch AXION via launch_axion."),
        _ => ("ACTION_FAILED", "Inspect element state, focus the AXION window, or capture a failure screenshot.")
    };
}
