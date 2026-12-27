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

    private async void OnPartialGrnClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not PurchasesViewModel vm || vm.SelectedOrder is null)
        {
            return;
        }
        var itemsRes = await vm.LoadPoItemsAsync(vm.SelectedOrder.Id);
        if (!itemsRes.IsSuccess || itemsRes.Data is null || itemsRes.Data.Count == 0)
        {
            MessageBox.Show(itemsRes.Error?.Message ?? "No items found on this PO.", "GRN Error", MessageBoxButton.OK, MessageBoxImage.Error);
            return;
        }
        var whRes = await vm.LoadWarehousesAsync();
        if (!whRes.IsSuccess || whRes.Data is null || whRes.Data.Count == 0)
        {
            MessageBox.Show(whRes.Error?.Message ?? "No warehouses available.", "GRN Error", MessageBoxButton.OK, MessageBoxImage.Error);
            return;
        }
        var dlg = new PartialGrnDialog(vm.SelectedOrder.DocNumber, vm.SelectedOrder.SupplierName, itemsRes.Data, whRes.Data)
        {
            Owner = Window.GetWindow(this)
        };
        if (dlg.ShowDialog() == true && dlg.SelectedWarehouseId is not null)
        {
            var tuples = dlg.LinesToReceive
                .Select(l => (l.PoItemId, l.ProductId, l.AcceptedScaled, l.RejectedScaled, l.UnitCostMinor))
                .ToList();
            await vm.ReceivePartialGrnAsync(vm.SelectedOrder.Id, dlg.SelectedWarehouseId, dlg.DeliveryRef, tuples);
        }
    }

    private async void OnEditDraftPoClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is not PurchasesViewModel vm || vm.SelectedOrder is null)
        {
            return;
        }
        var itemsRes = await vm.LoadPoItemsAsync(vm.SelectedOrder.Id);
        if (!itemsRes.IsSuccess || itemsRes.Data is null)
        {
            MessageBox.Show(itemsRes.Error?.Message ?? "Failed to load PO line items.", "Edit PO Error", MessageBoxButton.OK, MessageBoxImage.Error);
            return;
        }
        var dlg = new EditDraftPoDialog(vm.SelectedOrder.DocNumber, vm.SelectedOrder.SupplierName, itemsRes.Data, vm.ProductOptions)
        {
            Owner = Window.GetWindow(this)
        };
        if (dlg.ShowDialog() == true)
        {
            await vm.SaveDraftPoLinesAsync(vm.SelectedOrder.Id, dlg.EditedLines);
        }
    }
}
