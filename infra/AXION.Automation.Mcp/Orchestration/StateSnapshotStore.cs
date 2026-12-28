using Axion.Automation.Mcp.Models;

namespace Axion.Automation.Mcp.Orchestration;

public sealed class UiSnapshot
{
    public string SnapshotId { get; init; } = "";
    public string CapturedUtc { get; init; } = DateTimeOffset.UtcNow.ToString("O");
    public string WindowTitle { get; init; } = "";
    public IReadOnlyList<ElementInfo> Elements { get; init; } = [];
}

public sealed class UiStateDiff
{
    public string BeforeId { get; init; } = "";
    public string AfterId { get; init; } = "";
    public IReadOnlyList<string> Added { get; init; } = [];
    public IReadOnlyList<string> Removed { get; init; } = [];
    public IReadOnlyList<string> ChangedText { get; init; } = [];
    public bool HasChanges => Added.Count > 0 || Removed.Count > 0 || ChangedText.Count > 0;
}

/// <summary>
/// Token-efficient UI snapshot store and incremental diff calculator (Batch 6).
/// Returns only added, removed, and text-changed controls instead of dumping full trees.
/// </summary>
public sealed class StateSnapshotStore
{
    private readonly object _lock = new();
    private readonly Dictionary<string, UiSnapshot> _snapshots = new(StringComparer.OrdinalIgnoreCase);

    public UiSnapshot SaveSnapshot(string windowTitle, IEnumerable<ElementInfo> elements)
    {
        var snap = new UiSnapshot
        {
            SnapshotId = $"snap-{Guid.NewGuid():N}"[..13],
            WindowTitle = windowTitle,
            Elements = elements.ToList()
        };
        lock (_lock)
        {
            // Keep bounded memory (last 20 snapshots)
            if (_snapshots.Count >= 20)
            {
                var oldest = _snapshots.Keys.First();
                _snapshots.Remove(oldest);
            }
            _snapshots[snap.SnapshotId] = snap;
        }
        return snap;
    }

    public UiSnapshot? Get(string snapshotId)
    {
        lock (_lock) { return _snapshots.TryGetValue(snapshotId, out var s) ? s : null; }
    }

    public UiStateDiff? Compare(string beforeId, string afterId)
    {
        var before = Get(beforeId);
        var after = Get(afterId);
        if (before is null || after is null) { return null; }

        static string Key(ElementInfo e) =>
            $"{e.ControlType ?? "?"}:{(string.IsNullOrEmpty(e.AutomationId) ? e.Name ?? "?" : e.AutomationId)}";

        var beforeMap = before.Elements.GroupBy(Key).ToDictionary(g => g.Key, g => g.First().Text ?? "");
        var afterMap = after.Elements.GroupBy(Key).ToDictionary(g => g.Key, g => g.First().Text ?? "");

        var added = afterMap.Keys.Except(beforeMap.Keys).OrderBy(x => x).ToList();
        var removed = beforeMap.Keys.Except(afterMap.Keys).OrderBy(x => x).ToList();
        var changed = afterMap.Keys
            .Intersect(beforeMap.Keys)
            .Where(k => !string.Equals(beforeMap[k], afterMap[k], StringComparison.Ordinal))
            .Select(k => $"{k}: '{beforeMap[k]}' -> '{afterMap[k]}'")
            .OrderBy(x => x)
            .ToList();

        return new UiStateDiff
        {
            BeforeId = beforeId,
            AfterId = afterId,
            Added = added,
            Removed = removed,
            ChangedText = changed
        };
    }
}
