using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Axion.Services;

namespace Axion.Desktop.Views;

/// <summary>
/// Redesigned Warehouse &amp; Operations view with persistent labels, confirmation dialogs, and empty states.
/// </summary>
public partial class OperationsView : UserControl
{
    public OperationsView()
    {
        InitializeComponent();
    }

    private void OnEditWarehouseClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button { CommandParameter: WarehouseDto wh } && DataContext is OperationsViewModel vm)
        {
            vm.LoadWarehouseForEdit(wh);
        }
    }

    private async void OnToggleWarehouseActiveClick(object sender, RoutedEventArgs e)
    {
        if (sender is not Button { CommandParameter: WarehouseDto wh } || DataContext is not OperationsViewModel vm)
        {
            return;
        }

        if (wh.IsDefault)
        {
            MessageBox.Show(
                "The default MAIN warehouse is protected and cannot be deactivated.",
                "Protected Warehouse",
                MessageBoxButton.OK,
                MessageBoxImage.Information);
            return;
        }

        if (wh.IsActive)
        {
            var confirm = MessageBox.Show(
                $"Deactivate warehouse '{wh.Code}' ({wh.Name})?\n\n" +
                "Historical transfers and stock balances remain safe. Inactive warehouses cannot be selected for new allocations, transfers, or counts.",
                "Confirm Deactivate Warehouse",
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
