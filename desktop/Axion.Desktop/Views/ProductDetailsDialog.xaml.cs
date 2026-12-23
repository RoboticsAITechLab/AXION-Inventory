using System.Windows;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

/// <summary>
/// Read-only product details dialog.
/// </summary>
public partial class ProductDetailsDialog : Window
{
    public ProductDetailsDialog(ProductDetailsViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }
}
