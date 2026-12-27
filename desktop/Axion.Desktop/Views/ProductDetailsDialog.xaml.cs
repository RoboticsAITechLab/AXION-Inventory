using System.Windows;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

/// <summary>
/// Product details dialog with image preview and guarded safe deletion.
/// </summary>
public partial class ProductDetailsDialog : Window
{
    private readonly ProductDetailsViewModel _viewModel;

    public ProductDetailsDialog(ProductDetailsViewModel viewModel)
    {
        InitializeComponent();
        _viewModel = viewModel;
        DataContext = viewModel;
    }

    public bool WasDeleted { get; private set; }

    private async void OnDeleteProductClick(object sender, RoutedEventArgs e)
    {
        var p = _viewModel.Product;
        var confirm = MessageBox.Show(
            this,
            $"Permanently delete product '{p.Name}' ({p.Sku})?\n\n" +
            "• Deletion succeeds ONLY if this product has zero stock, sales, purchase, warehouse, valuation, or supplier references.\n" +
            "• If historical records exist, deletion will be blocked automatically—use Archive instead to hide the product safely.",
            "Confirm Safe Product Deletion",
            MessageBoxButton.YesNo,
            MessageBoxImage.Warning);
        if (confirm != MessageBoxResult.Yes)
        {
            return;
        }

        if (await _viewModel.DeleteProductAsync())
        {
            WasDeleted = true;
            DialogResult = true;
            Close();
        }
    }
}
