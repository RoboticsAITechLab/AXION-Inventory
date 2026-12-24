using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Axion.Services;

namespace Axion.Desktop.Views;

public partial class OperationsView : UserControl
{
    public OperationsView()
    {
        InitializeComponent();
    }

    private async void OnToggleWarehouseActiveClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not OperationsViewModel vm || sender is not Button { CommandParameter: WarehouseDto wh })
        {
            return;
        }
        if (wh.IsActive && wh.IsDefault)
        {
            MessageBox.Show("The default MAIN warehouse cannot be deactivated.", "Protected Warehouse", MessageBoxButton.OK, MessageBoxImage.Information);
            return;
        }
        if (wh.IsActive)
        {
            var confirm = MessageBox.Show(
                $"Deactivate warehouse '{wh.Code} — {wh.Name}'? Historical records remain intact, but it cannot be selected for new transfers.",
                "Confirm Deactivation",
                MessageBoxButton.YesNo,
                MessageBoxImage.Warning);
            if (confirm != MessageBoxResult.Yes)
            {
                return;
            }
        }
        await vm.ToggleWarehouseActiveAsync(wh);
    }
}
