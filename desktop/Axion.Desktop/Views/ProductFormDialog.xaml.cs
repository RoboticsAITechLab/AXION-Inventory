using System.Windows;
using Axion.Desktop.ViewModels;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

/// <summary>
/// Modal dialog for creating or editing a product.
/// </summary>
public partial class ProductFormDialog : Window
{
    private readonly ProductFormViewModel _viewModel;

    public ProductFormDialog(ProductFormViewModel viewModel)
    {
        InitializeComponent();
        _viewModel = viewModel;
        DataContext = viewModel;
        Loaded += (_, _) => NameBox.Focus();
    }

    private void OnBrowseImageClick(object sender, RoutedEventArgs e)
    {
        var dlg = new OpenFileDialog
        {
            Title = "Select Product Image",
            Filter = "Images (*.png;*.jpg;*.jpeg;*.webp)|*.png;*.jpg;*.jpeg;*.webp"
        };
        if (dlg.ShowDialog(this) == true)
        {
            _viewModel.SetImportedImage(dlg.FileName);
        }
    }

    private async void OnSaveClick(object sender, RoutedEventArgs e)
    {
        if (await _viewModel.SaveAsync())
        {
            DialogResult = true;
            Close();
        }
    }

    private void OnCancelClick(object sender, RoutedEventArgs e)
    {
        if (_viewModel.IsDirty)
        {
            var confirm = MessageBox.Show(
                this,
                "Discard unsaved changes?",
                "Unsaved Changes",
                MessageBoxButton.YesNo,
                MessageBoxImage.Question);
            if (confirm != MessageBoxResult.Yes)
            {
                return;
            }
        }
        DialogResult = false;
        Close();
    }
}
