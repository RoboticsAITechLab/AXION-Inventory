using System.Windows.Controls;
using Axion.Desktop.ViewModels;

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
}
