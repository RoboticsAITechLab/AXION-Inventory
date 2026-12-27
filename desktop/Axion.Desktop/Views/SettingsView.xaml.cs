using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

/// <summary>
/// Presentation view for application settings, runtime diagnostics, and verified backups.
/// </summary>
public partial class SettingsView : UserControl
{
    public SettingsView()
    {
        InitializeComponent();
    }

    private async void OnCreateBackupClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not SettingsViewModel vm)
        {
            return;
        }
        var dlg = new SaveFileDialog
        {
            Title = "Save Verified Database Backup",
            Filter = "SQLite Backup (*.db)|*.db",
            FileName = $"axion-backup-{DateTime.Now:yyyyMMdd-HHmm}.db"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.CreateBackupAsync(dlg.FileName);
        }
    }

    private async void OnVerifyBackupClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not SettingsViewModel vm)
        {
            return;
        }
        var dlg = new OpenFileDialog
        {
            Title = "Verify Database Backup",
            Filter = "SQLite Backup (*.db)|*.db|All Files (*.*)|*.*"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.VerifyBackupAsync(dlg.FileName);
        }
    }

    private void OnBrowseLogoClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not SettingsViewModel vm)
        {
            return;
        }
        var dlg = new OpenFileDialog
        {
            Title = "Select Business Logo",
            Filter = "Images (*.png;*.jpg;*.jpeg;*.webp)|*.png;*.jpg;*.jpeg;*.webp"
        };
        if (dlg.ShowDialog() == true)
        {
            vm.DocumentLogoPath = dlg.FileName;
        }
    }
}
