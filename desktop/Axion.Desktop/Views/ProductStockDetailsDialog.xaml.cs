using System.Windows;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

/// <summary>
/// Dialog displaying current stock balance and recent immutable ledger movements.
/// </summary>
public partial class ProductStockDetailsDialog : Window
{
    public ProductStockDetailsDialog(ProductStockDetailsViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }
}
