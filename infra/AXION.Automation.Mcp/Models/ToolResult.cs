using System.Text.Json;
using System.Text.Json.Serialization;

namespace Axion.Automation.Mcp.Models;

/// <summary>
/// Structured metadata describing a resolved Windows UI Automation element.
/// </summary>
public sealed class ElementInfo
{
    [JsonPropertyName("automation_id")]
    public string? AutomationId { get; init; }

    [JsonPropertyName("name")]
    public string? Name { get; init; }

    [JsonPropertyName("control_type")]
    public string? ControlType { get; init; }

    [JsonPropertyName("class_name")]
    public string? ClassName { get; init; }

    [JsonPropertyName("is_enabled")]
    public bool IsEnabled { get; init; }

    [JsonPropertyName("is_offscreen")]
    public bool IsOffscreen { get; init; }

    [JsonPropertyName("has_focus")]
    public bool HasFocus { get; init; }

    [JsonPropertyName("bounding_box")]
    public BoundingBoxInfo? BoundingBox { get; init; }

    [JsonPropertyName("text")]
    public string? Text { get; init; }
}

public sealed class BoundingBoxInfo
{
    [JsonPropertyName("x")] public int X { get; init; }
    [JsonPropertyName("y")] public int Y { get; init; }
    [JsonPropertyName("width")] public int Width { get; init; }
    [JsonPropertyName("height")] public int Height { get; init; }
}

/// <summary>
/// Uniform structured result envelope returned by every MCP tool.
/// Never reports success silently when an operation fails.
/// </summary>
public sealed class ToolResult
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = false,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull
    };

    [JsonPropertyName("success")]
    public bool Success { get; init; }

    [JsonPropertyName("tool")]
    public string Tool { get; init; } = "";

    [JsonPropertyName("message")]
    public string? Message { get; init; }

    [JsonPropertyName("error_code")]
    public string? ErrorCode { get; init; }

    [JsonPropertyName("error_detail")]
    public string? ErrorDetail { get; init; }

    [JsonPropertyName("element")]
    public ElementInfo? Element { get; init; }

    [JsonPropertyName("screenshot_path")]
    public string? ScreenshotPath { get; init; }

    [JsonPropertyName("data")]
    public object? Data { get; init; }

    [JsonPropertyName("timestamp_utc")]
    public string TimestampUtc { get; init; } = DateTimeOffset.UtcNow.ToString("O");

    public static ToolResult Ok(string tool, string message, object? data = null, ElementInfo? element = null, string? screenshotPath = null) =>
        new()
        {
            Success = true,
            Tool = tool,
            Message = message,
            Data = data,
            Element = element,
            ScreenshotPath = screenshotPath
        };

    public static ToolResult Fail(string tool, string errorCode, string errorDetail, ElementInfo? element = null, string? screenshotPath = null) =>
        new()
        {
            Success = false,
            Tool = tool,
            ErrorCode = errorCode,
            ErrorDetail = errorDetail,
            Element = element,
            ScreenshotPath = screenshotPath
        };

    public string ToJson() => JsonSerializer.Serialize(this, JsonOptions);
}
