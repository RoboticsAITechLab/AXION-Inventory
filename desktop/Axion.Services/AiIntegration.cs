namespace Axion.Services.AI;

/// <summary>
/// Configuration for an optional local or cloud AI provider.
/// Disabled by default — AXION Inventory never requires AI to operate.
/// </summary>
public sealed record AiProviderConfig(
    bool IsEnabled,
    string ProviderKind,
    string? EndpointUrl,
    string? ModelName,
    int TimeoutSeconds = 30);

/// <summary>
/// Structured AI query request carrying caller identity context for permission-gated execution.
/// </summary>
public sealed record AiRequest(
    string Prompt,
    string? ContextSummary,
    string CallerRole,
    string CorrelationId);

/// <summary>
/// Token usage metadata returned by configured AI providers.
/// </summary>
public sealed record AiUsageMetrics(int PromptTokens, int CompletionTokens, int TotalTokens);

/// <summary>
/// Structured AI provider response. Never bypasses domain services or SQLite validation.
/// </summary>
public sealed record AiResponse(
    bool IsSuccess,
    string? Content,
    string? ErrorCode,
    string? ErrorMessage,
    AiUsageMetrics? Usage);

/// <summary>
/// Abstraction for future local (e.g., Ollama/ONNX) or cloud AI providers.
/// </summary>
public interface IAiProvider
{
    string Name { get; }
    bool IsConfigured { get; }
    Task<AiResponse> CompleteAsync(AiRequest request, CancellationToken ct = default);
}

/// <summary>
/// Contract for permission-checked tool/action execution invoked by future AI workflows.
/// Implementations MUST delegate to existing validated AXION application services.
/// </summary>
public interface IAiToolExecutor
{
    string ToolName { get; }
    string RequiredPermission { get; }
    Task<CoreResult<string>> ExecuteAsync(string argumentsJson, string sessionToken, CancellationToken ct = default);
}

/// <summary>
/// Default safe no-op provider shipped when AI is disabled. Never fabricates answers.
/// </summary>
public sealed class DisabledAiProvider : IAiProvider
{
    public string Name => "Disabled";
    public bool IsConfigured => false;

    public Task<AiResponse> CompleteAsync(AiRequest request, CancellationToken ct = default) =>
        Task.FromResult(new AiResponse(
            IsSuccess: false,
            Content: null,
            ErrorCode: "AI_DISABLED",
            ErrorMessage: "AI assistance is optional and currently disabled. Configure a local or cloud provider to enable it.",
            Usage: null));
}
