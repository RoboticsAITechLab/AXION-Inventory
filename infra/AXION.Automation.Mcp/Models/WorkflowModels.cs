using System.Text.Json.Serialization;

namespace Axion.Automation.Mcp.Models;

public sealed class WorkflowStep
{
    [JsonPropertyName("name")] public string Name { get; init; } = "";
    [JsonPropertyName("action")] public string Action { get; init; } = "";
    [JsonPropertyName("target_id")] public string? TargetId { get; init; }
    [JsonPropertyName("target_name")] public string? TargetName { get; init; }
    [JsonPropertyName("control_type")] public string? ControlType { get; init; }
    [JsonPropertyName("value")] public string? Value { get; init; }
    [JsonPropertyName("required")] public bool Required { get; init; } = true;
    [JsonPropertyName("timeout_ms")] public int TimeoutMs { get; init; } = 10_000;
}

public sealed class WorkflowDefinition
{
    [JsonPropertyName("schema_version")] public string SchemaVersion { get; init; } = "1.0";
    [JsonPropertyName("id")] public string Id { get; init; } = "";
    [JsonPropertyName("title")] public string Title { get; init; } = "";
    [JsonPropertyName("description")] public string? Description { get; init; }
    [JsonPropertyName("steps")] public List<WorkflowStep> Steps { get; init; } = [];
    [JsonPropertyName("saved_utc")] public string SavedUtc { get; init; } = DateTimeOffset.UtcNow.ToString("O");
}

public sealed class WorkflowStepOutcome
{
    [JsonPropertyName("index")] public int Index { get; init; }
    [JsonPropertyName("name")] public string Name { get; init; } = "";
    [JsonPropertyName("action")] public string Action { get; init; } = "";
    [JsonPropertyName("status")] public string Status { get; init; } = "PASS";
    [JsonPropertyName("detail")] public string? Detail { get; init; }
    [JsonPropertyName("duration_ms")] public long DurationMs { get; init; }
}
