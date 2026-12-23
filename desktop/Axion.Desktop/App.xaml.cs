using System.Windows;
using System.Windows.Threading;
using Axion.Services;

namespace Axion.Desktop;

/// <summary>
/// Application entry point for AXION Inventory desktop shell.
/// </summary>
public partial class App : Application
{
    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        DispatcherUnhandledException += OnDispatcherUnhandledException;

        var settings = UiSettingsService.Load();
        ThemeManager.ApplyTheme(settings.Theme, persist: false);

        var window = new MainWindow();
        window.Show();
    }

    private static void OnDispatcherUnhandledException(object sender, DispatcherUnhandledExceptionEventArgs e)
    {
        MessageBox.Show(
            $"An unexpected application error occurred:\n\n{e.Exception.Message}",
            "AXION Inventory — Error",
            MessageBoxButton.OK,
            MessageBoxImage.Error);
        e.Handled = true;
    }
}
