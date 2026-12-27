using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Axion.Services;
using Axion.Services.Documents;

namespace Axion.Desktop.Views;

public partial class PurchasesView : UserControl
{
    public PurchasesView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is PurchasesViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private async void OnPrintPoClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not PurchasesViewModel vm || vm.SelectedOrder is null)
        {
            return;
        }
        var res = await vm.LoadPoDocumentAsync(vm.SelectedOrder.Id);
        if (!res.IsSuccess)
        {
            MessageBox.Show(res.Error?.Message ?? "Failed to load purchase order document.", "Document Error", MessageBoxButton.OK, MessageBoxImage.Error);
            return;
        }
        var (doc, biz, taxes) = res.Data;
        var exp = ActiveCurrencyContext.MinorUnitExponent;
        var flow = DocumentPrintService.BuildPurchaseOrderFlowDocument(doc, biz, taxes, exp);
        var dlg = new DocumentPreviewDialog(
            title: $"Purchase Order Preview — {doc.DocNumber}",
            flowDocument: flow,
            pdfFactory: () => PdfDocumentGenerator.GeneratePurchaseOrderPdf(doc, biz, taxes, exp),
            suggestedFileName: $"{doc.DocNumber}.pdf",
            jobTitle: $"AXION PO {doc.DocNumber}")
        {
            Owner = Window.GetWindow(this)
        };
        dlg.ShowDialog();
    }
}
