using System.Text.Json.Serialization;

namespace Axion.Automation.Mcp.Models;

public sealed class TestStepRecord
{
    [JsonPropertyName("index")] public int Index { get; init; }
    [JsonPropertyName("name")] public string Name { get; init; } = "";
    [JsonPropertyName("status")] public string Status { get; init; } = "PASS";
    [JsonPropertyName("details")] public string? Details { get; init; }
    [JsonPropertyName("screenshot_path")] public string? ScreenshotPath { get; init; }
    [JsonPropertyName("timestamp_utc")] public string TimestampUtc { get; init; } = DateTimeOffset.UtcNow.ToString("O");
}

public sealed class TestSessionRecord
{
    [JsonPropertyName("session_id")] public string SessionId { get; init; } = "";
    [JsonPropertyName("title")] public string Title { get; init; } = "";
    [JsonPropertyName("started_utc")] public string StartedUtc { get; init; } = DateTimeOffset.UtcNow.ToString("O");
    [JsonPropertyName("ended_utc")] public string? EndedUtc { get; set; }
    [JsonPropertyName("isolated_data_dir")] public string? IsolatedDataDir { get; set; }
    [JsonPropertyName("steps")] public List<TestStepRecord> Steps { get; init; } = [];
    [JsonPropertyName("passed_count")] public int PassedCount => Steps.Count(s => string.Equals(s.Status, "PASS", StringComparison.OrdinalIgnoreCase));
    [JsonPropertyName("failed_count")] public int FailedCount => Steps.Count(s => string.Equals(s.Status, "FAIL", StringComparison.OrdinalIgnoreCase));
}
