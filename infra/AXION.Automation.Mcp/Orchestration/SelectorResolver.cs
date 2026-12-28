using Axion.Automation.Mcp.Models;

namespace Axion.Automation.Mcp.Orchestration;

/// <summary>
/// Semantic selector query used by SelectorResolver and AutomationOrchestrator.
/// </summary>
public sealed class ElementSelector
{
    public string? AutomationId { get; init; }
    public string? Name { get; init; }
    public string? ControlType { get; init; }
    public string? ClassName { get; init; }
    public bool AllowSubstringFallback { get; init; } = true;

    public override string ToString() =>
        $"id='{AutomationId}', name='{Name}', type='{ControlType}', class='{ClassName}'";
}

public sealed record ScoredCandidate(ElementInfo Element, int Confidence, string Reason);

public sealed class SelectorResolutionResult
{
    public bool Success { get; init; }
    public string? ErrorCode { get; init; }
    public string? ErrorDetail { get; init; }
    public string? RecoveryHint { get; init; }
    public ScoredCandidate? BestMatch { get; init; }
    public IReadOnlyList<ScoredCandidate> AmbiguousMatches { get; init; } = [];
}

/// <summary>
/// Scores UI Automation candidates deterministically and detects ambiguous matches
/// instead of silently clicking the wrong control.
/// </summary>
public sealed class SelectorResolver
{
    public static int ScoreCandidate(ElementSelector selector, ElementInfo candidate)
    {
        var score = 0;

        if (!string.IsNullOrWhiteSpace(selector.AutomationId) &&
            string.Equals(selector.AutomationId, candidate.AutomationId, StringComparison.Ordinal))
        {
            score += 100;
        }

        if (!string.IsNullOrWhiteSpace(selector.Name))
        {
            if (string.Equals(selector.Name, candidate.Name, StringComparison.Ordinal))
            {
                score += 80;
            }
            else if (string.Equals(selector.Name, candidate.Name, StringComparison.OrdinalIgnoreCase))
            {
                score += 75;
            }
            else if (selector.AllowSubstringFallback &&
                     candidate.Name?.Contains(selector.Name, StringComparison.OrdinalIgnoreCase) == true)
            {
                score += 45;
            }
        }

        if (!string.IsNullOrWhiteSpace(selector.ControlType) &&
            string.Equals(selector.ControlType, candidate.ControlType, StringComparison.OrdinalIgnoreCase))
        {
            score += 20;
        }

        if (!string.IsNullOrWhiteSpace(selector.ClassName) &&
            string.Equals(selector.ClassName, candidate.ClassName, StringComparison.OrdinalIgnoreCase))
        {
            score += 15;
        }

        return score;
    }

    public SelectorResolutionResult ResolveFromInfos(ElementSelector selector, IEnumerable<ElementInfo> candidates)
    {
        var hasConstraint = !string.IsNullOrWhiteSpace(selector.AutomationId)
            || !string.IsNullOrWhiteSpace(selector.Name)
            || !string.IsNullOrWhiteSpace(selector.ControlType)
            || !string.IsNullOrWhiteSpace(selector.ClassName);

        if (!hasConstraint)
        {
            return new SelectorResolutionResult
            {
                Success = false,
                ErrorCode = "ELEMENT_NOT_FOUND",
                ErrorDetail = "Selector is empty; specify AutomationId, Name, ControlType, or ClassName.",
                RecoveryHint = "Provide at least one selector property from ui_inspect_summary or ui_inspect_tree."
            };
        }

        var ranked = candidates
            .Select(c => new ScoredCandidate(c, ScoreCandidate(selector, c), BuildReason(selector, c)))
            .Where(s => s.Confidence >= 45)
            .OrderByDescending(s => s.Confidence)
            .ToList();

        if (ranked.Count == 0)
        {
            return new SelectorResolutionResult
            {
                Success = false,
                ErrorCode = "ELEMENT_NOT_FOUND",
                ErrorDetail = $"No element matched selector ({selector}).",
                RecoveryHint = "Verify the target view is open, wait for async loading, or inspect the compact UI tree."
            };
        }

        var topScore = ranked[0].Confidence;
        var tied = ranked.Where(r => r.Confidence == topScore).ToList();
        var matchedById = !string.IsNullOrWhiteSpace(selector.AutomationId)
            && tied.All(t => string.Equals(t.Element.AutomationId, selector.AutomationId, StringComparison.Ordinal));
        if (tied.Count > 1 && !matchedById)
        {
            return new SelectorResolutionResult
            {
                Success = false,
                ErrorCode = "ELEMENT_AMBIGUOUS",
                ErrorDetail = $"Matched {tied.Count} controls with identical confidence ({topScore}) for ({selector}).",
                RecoveryHint = "Add ControlType, exact Name, or AutomationId to disambiguate the target control.",
                AmbiguousMatches = tied.Take(5).ToList()
            };
        }

        return new SelectorResolutionResult
        {
            Success = true,
            BestMatch = ranked[0]
        };
    }

    private static string BuildReason(ElementSelector s, ElementInfo c)
    {
        var reasons = new List<string>();
        if (!string.IsNullOrWhiteSpace(s.AutomationId) && string.Equals(s.AutomationId, c.AutomationId, StringComparison.Ordinal))
        {
            reasons.Add("AutomationId");
        }
        if (!string.IsNullOrWhiteSpace(s.Name) && c.Name?.Contains(s.Name, StringComparison.OrdinalIgnoreCase) == true)
        {
            reasons.Add(string.Equals(s.Name, c.Name, StringComparison.OrdinalIgnoreCase) ? "ExactName" : "SubstringName");
        }
        if (!string.IsNullOrWhiteSpace(s.ControlType) && string.Equals(s.ControlType, c.ControlType, StringComparison.OrdinalIgnoreCase))
        {
            reasons.Add("ControlType");
        }
        if (!string.IsNullOrWhiteSpace(s.ClassName) && string.Equals(s.ClassName, c.ClassName, StringComparison.OrdinalIgnoreCase))
        {
            reasons.Add("ClassName");
        }
        return reasons.Count == 0 ? "None" : string.Join("+", reasons);
    }
}
