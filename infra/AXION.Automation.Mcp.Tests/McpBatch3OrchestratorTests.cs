using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Models;
using Axion.Automation.Mcp.Orchestration;
using Xunit;

namespace AXION.Automation.Mcp.Tests;

public sealed class McpBatch3OrchestratorTests
{
    [Fact]
    public void SelectorResolver_Prefers_AutomationId_And_Detects_Ambiguity()
    {
        var resolver = new SelectorResolver();
        var elements = new[]
        {
            new ElementInfo { AutomationId = "btnSave", Name = "Save", ControlType = "Button" },
            new ElementInfo { AutomationId = "btnSaveDraft", Name = "Save", ControlType = "Button" }
        };

        // Exact AutomationId wins unambiguously
        var byId = resolver.ResolveFromInfos(new ElementSelector { AutomationId = "btnSave" }, elements);
        Assert.True(byId.Success);
        Assert.Equal("btnSave", byId.BestMatch?.Element.AutomationId);
        Assert.True(byId.BestMatch!.Confidence >= 100);

        // Two identical Name+ControlType matches trigger ELEMENT_AMBIGUOUS
        var ambiguous = resolver.ResolveFromInfos(new ElementSelector { Name = "Save", ControlType = "Button" }, elements);
        Assert.False(ambiguous.Success);
        Assert.Equal("ELEMENT_AMBIGUOUS", ambiguous.ErrorCode);
        Assert.Equal(2, ambiguous.AmbiguousMatches.Count);
        Assert.False(string.IsNullOrWhiteSpace(ambiguous.RecoveryHint));
    }

    [Fact]
    public async Task AutomationOrchestrator_Retries_Transient_Timeout_And_Maps_Errors()
    {
        var dir = Path.Combine(Path.GetTempPath(), $"axion-mcp-orch-{Guid.NewGuid():N}");
        try
        {
            var logger = new ActionLogger(dir);
            var orchestrator = new AutomationOrchestrator(logger);

            var callCount = 0;
            var res = await orchestrator.ExecuteAsync(
                "transient_test",
                _ =>
                {
                    callCount++;
                    if (callCount == 1) { throw new TimeoutException("transient"); }
                    return Task.FromResult("ok");
                },
                maxAttempts: 2,
                retryDelayMs: 50);

            Assert.True(res.Success);
            Assert.Equal(2, res.Attempts);
            Assert.Equal("ok", res.Value);

            var denied = await orchestrator.ExecuteAsync<string>(
                "denied_test",
                _ => throw new UnauthorizedAccessException("blocked"),
                maxAttempts: 3);
            Assert.False(denied.Success);
            Assert.Equal(1, denied.Attempts); // Non-transient should NOT retry
            Assert.Equal("PERMISSION_DENIED", denied.ErrorCode);
        }
        finally
        {
            if (Directory.Exists(dir)) { Directory.Delete(dir, true); }
        }
    }

    [Fact]
    public async Task AutomationOrchestrator_Honors_CancellationToken()
    {
        var dir = Path.Combine(Path.GetTempPath(), $"axion-mcp-cancel-{Guid.NewGuid():N}");
        try
        {
            var orchestrator = new AutomationOrchestrator(new ActionLogger(dir));
            using var cts = new CancellationTokenSource();
            cts.Cancel();

            var res = await orchestrator.ExecuteAsync("cancelled_test", _ => Task.FromResult(1), cancellationToken: cts.Token);
            Assert.False(res.Success);
            Assert.Equal("OPERATION_CANCELLED", res.ErrorCode);
        }
        finally
        {
            if (Directory.Exists(dir)) { Directory.Delete(dir, true); }
        }
    }
}
