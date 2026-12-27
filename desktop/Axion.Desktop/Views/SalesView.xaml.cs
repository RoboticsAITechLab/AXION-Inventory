using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Axion.Services;
using Axion.Services.Documents;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

public partial class SalesView : UserControl
{
    public SalesView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is SalesViewModel vm)
            {
                await vm.EnsureLoadedAsync();
                await vm.LoadInsightsForPeriodCommand.ExecuteAsync("All Time");
            }
        };
    }

    private async void OnPrintInvoiceClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not SalesViewModel vm || vm.SelectedInvoice is null)
        {
            return;
        }
        var res = await vm.LoadInvoiceDocumentAsync(vm.SelectedInvoice.Id);
        if (!res.IsSuccess)
        {
            MessageBox.Show(res.Error?.Message ?? "Failed to load invoice document.", "Document Error", MessageBoxButton.OK, MessageBoxImage.Error);
            return;
        }
        var (doc, biz, taxes) = res.Data;
        if (!biz.HasSignature)
        {
            var sigDlg = new SignatureSetupDialog { Owner = Window.GetWindow(this) };
            if (sigDlg.ShowDialog() != true)
            {
                return;
            }
            if (sigDlg.Saved)
            {
                var updated = UiSettingsService.Load();
                biz = biz with
                {
                    SignaturePath = updated.DocumentSignaturePath,
                    SignatoryName = updated.DocumentSignatoryName,
                    SignatoryTitle = updated.DocumentSignatoryTitle
                };
            }
        }
        var exp = ActiveCurrencyContext.MinorUnitExponent;
        var flow = DocumentPrintService.BuildSalesInvoiceFlowDocument(doc, biz, taxes, exp);
        var dlg = new DocumentPreviewDialog(
            title: $"Invoice Preview — {doc.DocNumber}",
            flowDocument: flow,
            pdfFactory: () => PdfDocumentGenerator.GenerateSalesInvoicePdf(doc, biz, taxes, exp),
            suggestedFileName: $"{doc.DocNumber}.pdf",
            jobTitle: $"AXION Invoice {doc.DocNumber}")
        {
            Owner = Window.GetWindow(this)
        };
        dlg.ShowDialog();
    }

    private async void OnExportProductSalesCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not SalesViewModel vm) { return; }
        var dlg = new SaveFileDialog
        {
            Title = "Export Sales by Product CSV",
            Filter = "CSV File (*.csv)|*.csv",
            FileName = $"sales-by-product-{DateTime.Now:yyyyMMdd}.csv"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportProductSalesCsvAsync(dlg.FileName);
        }
    }

    private async void OnExportCustomerSalesCsvClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not SalesViewModel vm) { return; }
        var dlg = new SaveFileDialog
        {
            Title = "Export Sales by Customer CSV",
            Filter = "CSV File (*.csv)|*.csv",
            FileName = $"sales-by-customer-{DateTime.Now:yyyyMMdd}.csv"
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.ExportCustomerSalesCsvAsync(dlg.FileName);
        }
    }
}
