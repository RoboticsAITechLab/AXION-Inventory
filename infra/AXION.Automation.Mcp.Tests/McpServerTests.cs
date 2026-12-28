using System.Reflection;
using System.Text.Json;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Models;
using ModelContextProtocol.Server;
using Xunit;

namespace AXION.Automation.Mcp.Tests;

public sealed class McpServerTests
{
    [Fact]
    public void All_27_McpTools_Are_Registered_With_Descriptions()
    {
        var asm = typeof(ToolResult).Assembly;
        var tools = asm.GetTypes()
            .Where(t => t.GetCustomAttribute<McpServerToolTypeAttribute>() is not null)
            .SelectMany(t => t.GetMethods(BindingFlags.Public | BindingFlags.Instance | BindingFlags.Static))
            .Where(m => m.GetCustomAttribute<McpServerToolAttribute>() is not null)
            .ToList();

        Assert.Equal(32, tools.Count);
        Assert.All(tools, m =>
        {
            var attr = m.GetCustomAttribute<McpServerToolAttribute>()!;
            Assert.False(string.IsNullOrWhiteSpace(attr.Name));
        });
    }

    [Fact]
    public void ToolResult_Serializes_Success_And_Failure_Envelopes()
    {
        var okJson = ToolResult.Ok("launch_axion", "Launched.", new { pid = 123 }).ToJson();
        using (var doc = JsonDocument.Parse(okJson))
        {
            Assert.True(doc.RootElement.GetProperty("success").GetBoolean());
            Assert.Equal("launch_axion", doc.RootElement.GetProperty("tool").GetString());
        }

        var failJson = ToolResult.Fail("click_element", "ELEMENT_NOT_FOUND", "Missing button").ToJson();
        using (var doc = JsonDocument.Parse(failJson))
        {
            Assert.False(doc.RootElement.GetProperty("success").GetBoolean());
            Assert.Equal("ELEMENT_NOT_FOUND", doc.RootElement.GetProperty("error_code").GetString());
        }
    }

    [Fact]
    public void AppSessionManager_Rejects_Arbitrary_Executables_And_Unapproved_ProdData()
    {
        Assert.Throws<UnauthorizedAccessException>(() =>
            AppSessionManager.ResolveDefaultAxionExecutable(@"C:\Windows\System32\cmd.exe"));

        using var mgr = new AppSessionManager();
        Assert.Throws<UnauthorizedAccessException>(() =>
            mgr.Launch(useIsolatedDataDir: false, allowProductionData: false));
    }

    [Fact]
    public async Task StaAutomationRunner_Executes_On_Sta_And_Honors_EmergencyStop()
    {
        var sentinel = Path.Combine(Path.GetTempPath(), $"axion-mcp-stop-{Guid.NewGuid():N}");
        try
        {
            using var sta = new StaAutomationRunner(sentinel);
            var apt = await sta.RunAsync(() => Thread.CurrentThread.GetApartmentState());
            Assert.Equal(ApartmentState.STA, apt);

            await File.WriteAllTextAsync(sentinel, "STOP");
            Assert.True(sta.IsEmergencyStopped);
            await Assert.ThrowsAsync<InvalidOperationException>(() => sta.RunAsync(() => true));
        }
        finally
        {
            if (File.Exists(sentinel)) { File.Delete(sentinel); }
        }
    }

    [Fact]
    public void ActionLogger_And_TestReportManager_Persist_Artifacts()
    {
        var dir = Path.Combine(Path.GetTempPath(), $"axion-mcp-unit-{Guid.NewGuid():N}");
        try
        {
            var logger = new ActionLogger(Path.Combine(dir, "logs"));
            logger.Log("test_tool", true, "ok");
            Assert.True(File.Exists(logger.LogFilePath));
            var logLine = File.ReadAllText(logger.LogFilePath);
            Assert.Contains("test_tool", logLine);

            var reports = new TestReportManager(Path.Combine(dir, "reports"));
            reports.StartSession("Unit Acceptance", dir);
            reports.RecordStep("Launch AXION", "PASS", "Started cleanly");
            reports.RecordStep("Verify Invoice", "FAIL", "Missing label");

            var (jsonPath, mdPath, session) = reports.ExportReport();
            Assert.True(File.Exists(jsonPath));
            Assert.True(File.Exists(mdPath));
            Assert.Equal(1, session.PassedCount);
            Assert.Equal(1, session.FailedCount);
            Assert.Contains("Unit Acceptance", File.ReadAllText(mdPath));
        }
        finally
        {
            if (Directory.Exists(dir)) { Directory.Delete(dir, true); }
        }
    }
}
