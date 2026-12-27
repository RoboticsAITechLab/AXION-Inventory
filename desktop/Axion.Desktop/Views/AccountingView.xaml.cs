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

    private async void OnExportTrialBalanceCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export Trial Balance CSV", Filter = "CSV File (*.csv)|*.csv", FileName = $"trial-balance-{DateTime.Now:yyyyMMdd}.csv" };
        if (dlg.ShowDialog() == true) { await vm.ExportTrialBalanceCsvAsync(dlg.FileName); }
    }

    private async void OnExportPnlPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export Profit & Loss PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"profit-and-loss-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportProfitAndLossPdfAsync(dlg.FileName); }
    }

    private async void OnExportBalanceSheetPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export Balance Sheet PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"balance-sheet-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportBalanceSheetPdfAsync(dlg.FileName); }
    }

    private async void OnExportArAgingPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export AR Ageing PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"ar-ageing-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportArAgingPdfAsync(dlg.FileName); }
    }

    private async void OnExportApAgingPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export AP Ageing PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"ap-ageing-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportApAgingPdfAsync(dlg.FileName); }
    }

    private async void OnExportExpensesPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export Expenses PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"expenses-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportExpensesPdfAsync(dlg.FileName); }
    }

    private async void OnExportCashFlowPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export Cash Flow PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"cash-flow-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportCashFlowPdfAsync(dlg.FileName); }
    }

    private async void OnExportGeneralLedgerPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export General Ledger PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"general-ledger-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportGeneralLedgerPdfAsync(dlg.FileName); }
    }

    private async void OnExportHsnCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export HSN/SAC Summary CSV", Filter = "CSV File (*.csv)|*.csv", FileName = $"hsn-sac-summary-{DateTime.Now:yyyyMMdd}.csv" };
        if (dlg.ShowDialog() == true) { await vm.ExportHsnCsvAsync(dlg.FileName); }
    }

    private async void OnExportHsnPdfClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not AccountingViewModel vm) { return; }
        var dlg = new SaveFileDialog { Title = "Export HSN/SAC Summary PDF", Filter = "PDF Document (*.pdf)|*.pdf", FileName = $"hsn-sac-summary-{DateTime.Now:yyyyMMdd}.pdf" };
        if (dlg.ShowDialog() == true) { await vm.ExportHsnPdfAsync(dlg.FileName); }
    }
}
