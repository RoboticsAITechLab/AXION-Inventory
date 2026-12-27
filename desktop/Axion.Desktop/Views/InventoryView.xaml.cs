using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

/// <summary>
/// Inventory Management screen backed by real Rust/SQLite ledger data.
/// </summary>
public partial class InventoryView : UserControl
{
    public InventoryView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is InventoryViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private async void OpenMovement(StockMovementAction action)
    {
        if (DataContext is not InventoryViewModel vm || vm.SelectedItem is null)
        {
            return;
        }
        var dlg = new StockMovementDialog(vm.CreateMovementDialogVm(vm.SelectedItem, action))
        {
            Owner = Window.GetWindow(this)
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ReloadAllCommand.ExecuteAsync(null);
        }
    }

    private async void OnDetailsClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not InventoryViewModel vm || vm.SelectedItem is null)
        {
            return;
        }
        var detailVm = await vm.LoadDetailsAsync(vm.SelectedItem);
        if (detailVm is null)
        {
            return;
        }
        new ProductStockDetailsDialog(detailVm) { Owner = Window.GetWindow(this) }.ShowDialog();
    }

    private void OnOpeningStockClick(object sender, RoutedEventArgs e) => OpenMovement(StockMovementAction.OpeningStock);
    private void OnStockInClick(object sender, RoutedEventArgs e) => OpenMovement(StockMovementAction.StockIn);
    private void OnStockOutClick(object sender, RoutedEventArgs e) => OpenMovement(StockMovementAction.StockOut);
    private void OnAdjustClick(object sender, RoutedEventArgs e) => OpenMovement(StockMovementAction.Adjustment);
    private void OnDamagedClick(object sender, RoutedEventArgs e) => OpenMovement(StockMovementAction.Damaged);
    private void OnExpiredClick(object sender, RoutedEventArgs e) => OpenMovement(StockMovementAction.Expired);

    private async void OnExportStockCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not InventoryViewModel vm) { return; }
        var dlg = new SaveFileDialog
        {
            Title = "Export Stock Levels CSV",
            Filter = "CSV File (*.csv)|*.csv",
            FileName = $"stock-levels-{DateTime.Now:yyyyMMdd}.csv"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportStockLevelsCsvAsync(dlg.FileName);
        }
    }

    private async void OnExportMovementsCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not InventoryViewModel vm) { return; }
        var dlg = new SaveFileDialog
        {
            Title = "Export Stock Movements CSV",
            Filter = "CSV File (*.csv)|*.csv",
            FileName = $"stock-movements-{DateTime.Now:yyyyMMdd}.csv"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportMovementsCsvAsync(dlg.FileName);
        }
    }
}
