using System.Text.Json;
using Axion.Automation.Mcp.Models;

namespace Axion.Automation.Mcp.Orchestration;

/// <summary>
/// Persists and executes versioned, parameterized reusable JSON automation workflows.
/// Stops dependent steps immediately when a required step fails.
/// </summary>
public sealed class WorkflowEngine
{
    private static readonly JsonSerializerOptions JsonOpts = new() { WriteIndented = true };
    public string WorkflowsDirectory { get; }

    public WorkflowEngine(string? directory = null)
    {
        WorkflowsDirectory = string.IsNullOrWhiteSpace(directory)
            ? Path.Combine(Path.GetTempPath(), "axion-mcp", "workflows")
            : directory;
        Directory.CreateDirectory(WorkflowsDirectory);
    }

    public string SaveWorkflow(WorkflowDefinition workflow)
    {
        if (string.IsNullOrWhiteSpace(workflow.Id))
        {
            throw new ArgumentException("Workflow id is required.");
        }
        var safeId = SanitizeId(workflow.Id);
        var path = Path.Combine(WorkflowsDirectory, $"{safeId}.json");
        File.WriteAllText(path, JsonSerializer.Serialize(workflow, JsonOpts));
        return path;
    }

    public WorkflowDefinition? LoadWorkflow(string id)
    {
        var path = Path.Combine(WorkflowsDirectory, $"{SanitizeId(id)}.json");
        if (!File.Exists(path)) { return null; }
        return JsonSerializer.Deserialize<WorkflowDefinition>(File.ReadAllText(path));
    }

    public IReadOnlyList<string> ListWorkflowIds() =>
        Directory.GetFiles(WorkflowsDirectory, "*.json")
            .Select(f => Path.GetFileNameWithoutExtension(f))
            .OrderBy(n => n, StringComparer.OrdinalIgnoreCase)
            .ToList();

    public static string SubstituteParameters(string? template, IReadOnlyDictionary<string, string>? parameters)
    {
        if (string.IsNullOrEmpty(template) || parameters is null || parameters.Count == 0)
        {
            return template ?? "";
        }
        var result = template;
        foreach (var (key, value) in parameters)
        {
            result = result.Replace($"{{{{{key}}}}}", value, StringComparison.OrdinalIgnoreCase);
        }
        return result;
    }

    public static IReadOnlyList<WorkflowStepOutcome> ExecuteWithHandler(
        WorkflowDefinition workflow,
        IReadOnlyDictionary<string, string>? parameters,
        Func<WorkflowStep, string, (bool Ok, string? Detail)> handler)
    {
        var outcomes = new List<WorkflowStepOutcome>();
        var aborted = false;

        for (var i = 0; i < workflow.Steps.Count; i++)
        {
            var step = workflow.Steps[i];
            if (aborted)
            {
                outcomes.Add(new WorkflowStepOutcome
                {
                    Index = i + 1,
                    Name = step.Name,
                    Action = step.Action,
                    Status = "SKIPPED",
                    Detail = "Skipped because a prior required step failed."
                });
                continue;
            }

            var sw = System.Diagnostics.Stopwatch.StartNew();
            var resolvedValue = SubstituteParameters(step.Value, parameters);
            var (ok, detail) = handler(step, resolvedValue);
            sw.Stop();

            outcomes.Add(new WorkflowStepOutcome
            {
                Index = i + 1,
                Name = step.Name,
                Action = step.Action,
                Status = ok ? "PASS" : "FAIL",
                Detail = detail,
                DurationMs = sw.ElapsedMilliseconds
            });

            if (!ok && step.Required) { aborted = true; }
        }

        return outcomes;
    }

    private static string SanitizeId(string id)
    {
        var clean = string.Concat(id.Where(c => char.IsLetterOrDigit(c) || c == '-' || c == '_'));
        return string.IsNullOrWhiteSpace(clean) ? "workflow" : clean;
    }
}
