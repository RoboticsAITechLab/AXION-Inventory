using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Data;
using Axion.Automation.Mcp.Diagnostics;
using Axion.Automation.Mcp.Models;
using Axion.Automation.Mcp.Orchestration;
using Xunit;

namespace AXION.Automation.Mcp.Tests;

public sealed class McpBatches4To7Tests
{
    [Fact]
    public void WorkflowEngine_Saves_Loads_Substitutes_And_Stops_On_Required_Failure()
    {
        var dir = Path.Combine(Path.GetTempPath(), $"axion-wf-{Guid.NewGuid():N}");
        try
        {
            var engine = new WorkflowEngine(dir);
            var wf = new WorkflowDefinition
            {
                Id = "change-currency",
                Title = "Change Active Currency",
                Steps =
                [
                    new() { Name = "Open Settings", Action = "click", Required = true },
                    new() { Name = "Set Currency", Action = "type", Value = "{{currency}}", Required = true },
                    new() { Name = "Save", Action = "click", Required = false }
                ]
            };

            engine.SaveWorkflow(wf);
            Assert.Contains("change-currency", engine.ListWorkflowIds());
            var loaded = engine.LoadWorkflow("change-currency")!;
            Assert.Equal("Change Active Currency", loaded.Title);

            var seenValues = new List<string>();
            var okOutcomes = WorkflowEngine.ExecuteWithHandler(
                loaded,
                new Dictionary<string, string> { ["currency"] = "EUR" },
                (step, val) => { seenValues.Add(val); return (true, "ok"); });
            Assert.Equal("EUR", seenValues[1]);
            Assert.All(okOutcomes, o => Assert.Equal("PASS", o.Status));

            // Required failure skips dependent steps
            var failOutcomes = WorkflowEngine.ExecuteWithHandler(
                loaded,
                null,
                (step, _) => step.Name == "Open Settings" ? (false, "missing") : (true, "ok"));
            Assert.Equal("FAIL", failOutcomes[0].Status);
            Assert.Equal("SKIPPED", failOutcomes[1].Status);
            Assert.Equal("SKIPPED", failOutcomes[2].Status);
        }
        finally
        {
            if (Directory.Exists(dir)) { Directory.Delete(dir, true); }
        }
    }

    [Fact]
    public void StateSnapshotStore_Computes_Compact_Diff()
    {
        var store = new StateSnapshotStore();
        var s1 = store.SaveSnapshot("AXION",
        [
            new ElementInfo { AutomationId = "lblTitle", ControlType = "Text", Text = "Dashboard" },
            new ElementInfo { AutomationId = "btnOld", ControlType = "Button", Text = "Old" }
        ]);
        var s2 = store.SaveSnapshot("AXION",
        [
            new ElementInfo { AutomationId = "lblTitle", ControlType = "Text", Text = "Settings" },
            new ElementInfo { AutomationId = "btnNew", ControlType = "Button", Text = "New" }
        ]);

        var diff = store.Compare(s1.SnapshotId, s2.SnapshotId)!;
        Assert.True(diff.HasChanges);
        Assert.Contains("Button:btnNew", diff.Added);
        Assert.Contains("Button:btnOld", diff.Removed);
        Assert.Contains(diff.ChangedText, c => c.Contains("Dashboard") && c.Contains("Settings"));
    }

    [Fact]
    public void SqliteReadOnlyInspector_Validates_Header_And_Isolation()
    {
        var root = Path.Combine(Path.GetTempPath(), $"axion-db-insp-{Guid.NewGuid():N}");
        try
        {
            var dataDir = Path.Combine(root, "data");
            Directory.CreateDirectory(dataDir);
            var dbPath = Path.Combine(dataDir, "axion.db");
            var magic = System.Text.Encoding.ASCII.GetBytes("SQLite format 3\0").Concat(new byte[32]).ToArray();
            File.WriteAllBytes(dbPath, magic);

            var insp = new SqliteReadOnlyInspector();
            var info = insp.InspectDatabase(root);
            Assert.True(info.DatabaseExists);
            Assert.True(info.ValidSqliteHeader);
            Assert.Equal(48, info.DatabaseSizeBytes);

            var iso = insp.VerifyIsolation(root);
            Assert.True(iso.IsIsolated);
            Assert.Equal(1, iso.FilesInsideExpectedRoot);
        }
        finally
        {
            if (Directory.Exists(root)) { Directory.Delete(root, true); }
        }
    }

    [Fact]
    public void SecretRedactor_And_ActionLogger_Redact_Sensitive_Fields()
    {
        var redacted = SecretRedactor.Redact("password=SuperSecret123 token:abcDEF api_key=xyz999");
        Assert.DoesNotContain("SuperSecret123", redacted);
        Assert.DoesNotContain("abcDEF", redacted);
        Assert.DoesNotContain("xyz999", redacted);
        Assert.Contains("[REDACTED]", redacted);

        var dir = Path.Combine(Path.GetTempPath(), $"axion-redact-{Guid.NewGuid():N}");
        try
        {
            var logger = new ActionLogger(dir);
            logger.Log("login", true, "password=MyPassword!");
            var content = File.ReadAllText(logger.LogFilePath);
            Assert.DoesNotContain("MyPassword!", content);
            Assert.Contains("[REDACTED]", content);
        }
        finally
        {
            if (Directory.Exists(dir)) { Directory.Delete(dir, true); }
        }
    }
}
