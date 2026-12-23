using System.Globalization;
using System.Windows.Data;

namespace Axion.Desktop;

/// <summary>
/// Converts a non-null object reference to <c>true</c>, otherwise <c>false</c>.
/// Used to disable row-dependent toolbar actions when no item is selected.
/// </summary>
public sealed class ObjectNotNullToBoolConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        value is not null;

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        throw new NotSupportedException();
}
