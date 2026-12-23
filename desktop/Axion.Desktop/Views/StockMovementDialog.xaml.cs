using System.Windows;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

/// <summary>
/// Modal dialog for recording immutable stock movements.
/// </summary>
public partial class StockMovementDialog : Window
{
    private readonly StockMovementDialogViewModel _viewModel;

    public StockMovementDialog(StockMovementDialogViewModel viewModel)
    {
        InitializeComponent();
        _viewModel = viewModel;
        DataContext = viewModel;
        Loaded += (_, _) => QtyBox.Focus();
    }

    private async void OnSubmitClick(object sender, RoutedEventArgs e)
    {
        if (await _viewModel.SubmitAsync())
        {
            DialogResult = true;
            Close();
        }
    }
}
