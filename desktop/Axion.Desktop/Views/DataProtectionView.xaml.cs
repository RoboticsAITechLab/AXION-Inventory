using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

public partial class DataProtectionView : UserControl
{
    public DataProtectionView()
    {
        InitializeComponent();
    }

    private async void OnCreateBackupClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is DataProtectionViewModel vm)
        {
            await vm.CreateBackupWithPassphraseAsync(BackupPassphraseBox.Password);
            BackupPassphraseBox.Clear();
        }
    }

    private async void OnVerifyL1Click(object sender, RoutedEventArgs e)
    {
        if (DataContext is DataProtectionViewModel vm)
        {
            await vm.VerifySelectedAsync(level2: false, BackupPassphraseBox.Password);
        }
    }

    private async void OnVerifyL2Click(object sender, RoutedEventArgs e)
    {
        if (DataContext is DataProtectionViewModel vm)
        {
            await vm.VerifySelectedAsync(level2: true, BackupPassphraseBox.Password);
            BackupPassphraseBox.Clear();
        }
    }

    private async void OnRestoreClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not DataProtectionViewModel vm)
        {
            return;
        }
        var confirm = MessageBox.Show(
            "A pre-restore safety backup of the current database will be created before recovery. Continue?",
            "Confirm Database Recovery",
            MessageBoxButton.YesNo,
            MessageBoxImage.Warning);
        if (confirm == MessageBoxResult.Yes)
        {
            await vm.RestoreSelectedAsync(RestorePassphraseBox.Password);
            RestorePassphraseBox.Clear();
        }
    }
}
