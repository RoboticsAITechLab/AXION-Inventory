using System.Windows;
using Axion.Services;

namespace Axion.Desktop;

/// <summary>
/// Manages runtime switching between Light and Dark theme resource dictionaries.
/// </summary>
public static class ThemeManager
{
    private const string LightUri = "Themes/Light.xaml";
    private const string DarkUri = "Themes/Dark.xaml";

    /// <summary>
    /// Gets the currently applied theme name (<c>"Light"</c> or <c>"Dark"</c>).
    /// </summary>
    public static string CurrentTheme { get; private set; } = "Light";

    /// <summary>
    /// Applies the specified theme immediately and optionally persists it to local UI settings.
    /// </summary>
    public static void ApplyTheme(string theme, bool persist = true)
    {
        var normalized = string.Equals(theme, "Dark", StringComparison.OrdinalIgnoreCase)
            ? "Dark"
            : "Light";
        var targetUri = new Uri(normalized == "Dark" ? DarkUri : LightUri, UriKind.Relative);

        var dicts = Application.Current.Resources.MergedDictionaries;
        for (var i = dicts.Count - 1; i >= 0; i--)
        {
            var src = dicts[i].Source?.OriginalString;
            if (src is LightUri or DarkUri)
            {
                dicts.RemoveAt(i);
            }
        }

        dicts.Insert(0, new ResourceDictionary { Source = targetUri });
        CurrentTheme = normalized;

        if (persist)
        {
            UiSettingsService.Save(new UiSettings { Theme = normalized });
        }
    }
}
