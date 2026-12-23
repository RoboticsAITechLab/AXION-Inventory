using CommunityToolkit.Mvvm.ComponentModel;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Reusable ViewModel for navigation modules not yet implemented in Phase 2.
/// </summary>
public sealed class PlaceholderPageViewModel : ObservableObject
{
    public PlaceholderPageViewModel(string title, string subtitle, string plannedPhase, string description)
    {
        Title = title;
        Subtitle = subtitle;
        PlannedPhase = plannedPhase;
        Description = description;
    }

    public string Title { get; }
    public string Subtitle { get; }
    public string PlannedPhase { get; }
    public string Description { get; }
}
