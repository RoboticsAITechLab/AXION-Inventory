using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

public partial class CustomersView : UserControl
{
    public CustomersView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is CustomersViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private async void OnExportReceivablesCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not CustomersViewModel vm)
        {
            return;
        }
        var dlg = new SaveFileDialog
        {
            Title = "Export Customer Receivables CSV",
            Filter = "CSV File (*.csv)|*.csv",
            FileName = $"customer-receivables-{DateTime.Now:yyyyMMdd}.csv"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportReceivablesCsvAsync(dlg.FileName);
        }
    }
}
