using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

public partial class AccountingView : UserControl
{
    public AccountingView()
    {
        InitializeComponent();
    }

    private async void OnExportExpensesCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm)
        {
            return;
        }
        var dlg = new SaveFileDialog
        {
            Title = "Export Expenses CSV",
            Filter = "CSV File (*.csv)|*.csv",
            FileName = $"expenses-{DateTime.Now:yyyyMMdd}.csv"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportExpensesCsvAsync(dlg.FileName);
        }
    }

    private async void OnExportGstPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm)
        {
            return;
        }
        var dlg = new SaveFileDialog
        {
            Title = "Export GST Summary PDF",
            Filter = "PDF Document (*.pdf)|*.pdf",
            FileName = $"gst-summary-{DateTime.Now:yyyyMMdd}.pdf"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportGstPdfAsync(dlg.FileName);
        }
    }

    private async void OnExportTrialBalancePdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm)
        {
            return;
        }
        var dlg = new SaveFileDialog
        {
            Title = "Export Trial Balance PDF",
            Filter = "PDF Document (*.pdf)|*.pdf",
            FileName = $"trial-balance-{DateTime.Now:yyyyMMdd}.pdf"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportTrialBalancePdfAsync(dlg.FileName);
        }
    }
}
