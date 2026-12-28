using System.Text;
using System.Text.Json;
using Axion.Automation.Mcp.Models;

namespace Axion.Automation.Mcp.Core;

/// <summary>
/// Manages acceptance test sessions, step recording, failure logs, and JSON/Markdown exports.
/// </summary>
public sealed class TestReportManager
{
    private readonly object _lock = new();
    private TestSessionRecord? _current;

    public string OutputDirectory { get; }

    public TestReportManager(string? outputDirectory = null)
    {
        OutputDirectory = string.IsNullOrWhiteSpace(outputDirectory)
            ? Path.Combine(Path.GetTempPath(), "axion-mcp", "reports")
            : outputDirectory;
        Directory.CreateDirectory(OutputDirectory);
    }

    public TestSessionRecord StartSession(string title, string? isolatedDataDir = null)
    {
        lock (_lock)
        {
            _current = new TestSessionRecord
            {
                SessionId = Guid.NewGuid().ToString("N")[..12],
                Title = string.IsNullOrWhiteSpace(title) ? "AXION Acceptance Test" : title.Trim(),
                IsolatedDataDir = isolatedDataDir
            };
            return _current;
        }
    }

    public TestSessionRecord? CurrentSession
    {
        get { lock (_lock) { return _current; } }
    }

    public TestStepRecord RecordStep(string name, string status, string? details = null, string? screenshotPath = null)
    {
        lock (_lock)
        {
            _current ??= new TestSessionRecord
            {
                SessionId = Guid.NewGuid().ToString("N")[..12],
                Title = "Implicit AXION Test Session"
            };
            var normStatus = string.IsNullOrWhiteSpace(status) ? "PASS" : status.Trim().ToUpperInvariant();
            var step = new TestStepRecord
            {
                Index = _current.Steps.Count + 1,
                Name = name.Trim(),
                Status = normStatus,
                Details = details,
                ScreenshotPath = screenshotPath
            };
            _current.Steps.Add(step);
            return step;
        }
    }

    public (string JsonPath, string MarkdownPath, TestSessionRecord Session) ExportReport(string? outputPath = null)
    {
        TestSessionRecord snapshot;
        lock (_lock)
        {
            _current ??= new TestSessionRecord
            {
                SessionId = Guid.NewGuid().ToString("N")[..12],
                Title = "Empty AXION Test Session"
            };
            _current.EndedUtc = DateTimeOffset.UtcNow.ToString("O");
            snapshot = _current;
        }

        var baseDir = string.IsNullOrWhiteSpace(outputPath) ? OutputDirectory : Path.GetDirectoryName(outputPath) ?? OutputDirectory;
        Directory.CreateDirectory(baseDir);
        var stem = string.IsNullOrWhiteSpace(outputPath)
            ? $"axion-report-{snapshot.SessionId}-{DateTime.UtcNow:yyyyMMdd-HHmmss}"
            : Path.GetFileNameWithoutExtension(outputPath);

        var jsonPath = Path.Combine(baseDir, $"{stem}.json");
        var mdPath = Path.Combine(baseDir, $"{stem}.md");

        var json = JsonSerializer.Serialize(snapshot, new JsonSerializerOptions { WriteIndented = true });
        File.WriteAllText(jsonPath, json, Encoding.UTF8);

        var sb = new StringBuilder();
        sb.AppendLine($"# AXION Acceptance Test Report — {snapshot.Title}");
        sb.AppendLine();
        sb.AppendLine($"- **Session ID:** `{snapshot.SessionId}`");
        sb.AppendLine($"- **Started (UTC):** {snapshot.StartedUtc}");
        sb.AppendLine($"- **Ended (UTC):** {snapshot.EndedUtc}");
        if (!string.IsNullOrWhiteSpace(snapshot.IsolatedDataDir))
        {
            sb.AppendLine($"- **Isolated Data Dir:** `{snapshot.IsolatedDataDir}`");
        }
        sb.AppendLine($"- **Summary:** {snapshot.PassedCount} passed, {snapshot.FailedCount} failed ({snapshot.Steps.Count} total)");
        sb.AppendLine();
        sb.AppendLine("| # | Step | Status | Details | Screenshot |");
        sb.AppendLine("|---:|---|---|---|---|");
        foreach (var s in snapshot.Steps)
        {
            var shot = string.IsNullOrWhiteSpace(s.ScreenshotPath) ? "—" : $"`{Path.GetFileName(s.ScreenshotPath)}`";
            sb.AppendLine($"| {s.Index} | {s.Name} | **{s.Status}** | {s.Details ?? "—"} | {shot} |");
        }
        File.WriteAllText(mdPath, sb.ToString(), Encoding.UTF8);

        return (jsonPath, mdPath, snapshot);
    }
}
