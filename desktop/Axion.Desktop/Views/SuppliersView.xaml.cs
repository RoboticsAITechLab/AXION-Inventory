using System.Windows.Controls;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

public partial class SuppliersView : UserControl
{
    public SuppliersView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is SuppliersViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }
}
