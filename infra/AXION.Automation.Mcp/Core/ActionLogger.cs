using System.Text.Json;
using Axion.Automation.Mcp.Diagnostics;

namespace Axion.Automation.Mcp.Core;

/// <summary>
/// Thread-safe, timestamped local JSONL action logger.
/// Never writes to stdout (stdout is strictly reserved for MCP STDIO JSON-RPC).
/// </summary>
public sealed class ActionLogger
{
    private readonly object _lock = new();
    public string LogDirectory { get; }
    public string LogFilePath { get; }

    public ActionLogger(string? logDirectory = null)
    {
        LogDirectory = string.IsNullOrWhiteSpace(logDirectory)
            ? Path.Combine(Path.GetTempPath(), "axion-mcp", "logs")
            : logDirectory;
        Directory.CreateDirectory(LogDirectory);
        LogFilePath = Path.Combine(LogDirectory, $"actions-{DateTime.UtcNow:yyyyMMdd}.jsonl");
    }

    public void Log(string tool, bool success, string? summary = null, string? error = null)
    {
        var entry = new
        {
            timestamp_utc = DateTimeOffset.UtcNow.ToString("O"),
            tool,
            success,
            summary = SecretRedactor.Redact(summary),
            error = SecretRedactor.Redact(error)
        };
        var line = JsonSerializer.Serialize(entry) + Environment.NewLine;
        lock (_lock)
        {
            File.AppendAllText(LogFilePath, line);
        }
    }
}
