using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;

namespace Axion.Desktop.Views;

public partial class SecurityView : UserControl
{
    public SecurityView()
    {
        InitializeComponent();
    }

    private async void OnSetupOwnerClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is SecurityViewModel vm)
        {
            await vm.SetupOwnerAsync(OwnerPasswordBox.Password);
            OwnerPasswordBox.Clear();
        }
    }

    private async void OnSignInClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is SecurityViewModel vm)
        {
            await vm.SignInAsync(SignInPasswordBox.Password);
            SignInPasswordBox.Clear();
        }
    }

    private async void OnCreateUserClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is SecurityViewModel vm)
        {
            await vm.CreateUserWithPasswordAsync(NewUserPasswordBox.Password);
            NewUserPasswordBox.Clear();
        }
    }
}
