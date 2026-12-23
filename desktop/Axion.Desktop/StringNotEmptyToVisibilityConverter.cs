using System.Globalization;
using System.Windows;
using System.Windows.Data;

namespace Axion.Desktop;

/// <summary>
/// Converts a non-empty string to <see cref="Visibility.Visible"/>, otherwise <see cref="Visibility.Collapsed"/>.
/// </summary>
public sealed class StringNotEmptyToVisibilityConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        value is string s && !string.IsNullOrWhiteSpace(s) ? Visibility.Visible : Visibility.Collapsed;

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        throw new NotSupportedException();
}
