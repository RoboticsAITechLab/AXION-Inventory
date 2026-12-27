using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

/// <summary>
/// Product Management screen integrating Catalogue, Categories, Brands, and Units.
/// </summary>
public partial class ProductsView : UserControl
{
    public ProductsView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is ProductsViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private async void OnNewProductClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not ProductsViewModel vm)
        {
            return;
        }
        var dialog = new ProductFormDialog(vm.CreateFormViewModel())
        {
            Owner = Window.GetWindow(this)
        };
        if (dialog.ShowDialog() == true)
        {
            await vm.SearchCommand.ExecuteAsync(null);
        }
    }

    private async void OnEditProductClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not ProductsViewModel vm || vm.SelectedProduct is null)
        {
            return;
        }
        var dialog = new ProductFormDialog(vm.CreateFormViewModel(vm.SelectedProduct))
        {
            Owner = Window.GetWindow(this)
        };
        if (dialog.ShowDialog() == true)
        {
            await vm.SearchCommand.ExecuteAsync(null);
        }
    }

    private async void OnViewDetailsClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not ProductsViewModel vm || vm.SelectedProduct is null)
        {
            return;
        }
        var dialog = new ProductDetailsDialog(vm.CreateDetailsViewModel(vm.SelectedProduct))
        {
            Owner = Window.GetWindow(this)
        };
        if (dialog.ShowDialog() == true && dialog.WasDeleted)
        {
            vm.StatusMessage = $"Deleted product {vm.SelectedProduct.Sku}.";
            await vm.SearchCommand.ExecuteAsync(null);
        }
    }
}
