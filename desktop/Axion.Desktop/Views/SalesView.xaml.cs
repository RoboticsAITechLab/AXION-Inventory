using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Axion.Services;
using Axion.Services.Documents;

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
}
