using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

public partial class SalesView : UserControl
{
    public SalesView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is SalesViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private void OnPrintInvoiceClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is SalesViewModel vm && vm.SelectedInvoice is not null)
        {
            DocumentPrintService.PrintSalesInvoice(vm.SelectedInvoice);
        }
    }
}
