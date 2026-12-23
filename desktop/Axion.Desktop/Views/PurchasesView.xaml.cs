using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

public partial class PurchasesView : UserControl
{
    public PurchasesView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is PurchasesViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private void OnPrintPoClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is PurchasesViewModel vm && vm.SelectedOrder is not null)
        {
            DocumentPrintService.PrintPurchaseOrder(vm.SelectedOrder);
        }
    }
}
