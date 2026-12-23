using System.Windows;

namespace Axion.Desktop;

/// <summary>
/// Shell window code-behind. Contains no business logic.
/// </summary>
public partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
        Closed += (_, _) => (DataContext as IDisposable)?.Dispose();
    }
}
