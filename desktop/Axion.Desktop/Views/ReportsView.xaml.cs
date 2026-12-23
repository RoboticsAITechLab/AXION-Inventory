using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

public partial class ReportsView : UserControl
{
    public ReportsView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is ReportsViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private async void OnExportLowStockClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not ReportsViewModel vm)
        {
            return;
        }
        var dlg = new SaveFileDialog
        {
            Title = "Export Low-Stock Report",
            Filter = "CSV Files (*.csv)|*.csv",
            FileName = $"axion-low-stock-{DateTime.Now:yyyyMMdd}.csv"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportLowStockCsvAsync(dlg.FileName);
        }
    }
}
