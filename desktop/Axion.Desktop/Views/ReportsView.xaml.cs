using System.Windows;
using System.Windows.Controls;
using Axion.Desktop.ViewModels;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

public partial class ReportsView : UserControl
{
    public ReportsView()
    {
        InitializeComponent();
        Loaded += async (_, _) =>
        {
            if (DataContext is ReportsViewModel vm)
            {
                await vm.EnsureLoadedAsync();
            }
        };
    }

    private static string? PromptCsvPath(string defaultFileName)
    {
        var dlg = new SaveFileDialog
        {
            Filter = "CSV files (*.csv)|*.csv",
            FileName = defaultFileName
        };
        return dlg.ShowDialog() == true ? dlg.FileName : null;
    }

    private async void OnExportLowStockClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-low-stock.csv") is { } path)
        {
            await vm.ExportLowStockCsvAsync(path);
        }
    }

    private async void OnExportOutOfStockClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-out-of-stock.csv") is { } path)
        {
            await vm.ExportOutOfStockCsvAsync(path);
        }
    }

    private async void OnExportStockSummaryClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-stock-summary.csv") is { } path)
        {
            await vm.ExportStockSummaryCsvAsync(path);
        }
    }

    private async void OnExportMovementsClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-stock-movements.csv") is { } path)
        {
            await vm.ExportMovementsCsvAsync(path, null, "Stock Movements");
        }
    }

    private async void OnExportAdjustmentsClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-stock-adjustments.csv") is { } path)
        {
            await vm.ExportMovementsCsvAsync(path, "STOCK_ADJUSTMENT", "Stock Adjustments");
        }
    }

    private async void OnExportWarehouseStockClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-warehouse-stock.csv") is { } path)
        {
            await vm.ExportWarehouseStockCsvAsync(path);
        }
    }

    private async void OnExportDiscrepancyClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-stock-discrepancies.csv") is { } path)
        {
            await vm.ExportDiscrepancyCsvAsync(path);
        }
    }

    private async void OnExportValuationClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-inventory-valuation.csv") is { } path)
        {
            await vm.ExportValuationCsvAsync(path);
        }
    }

    private async void OnExportFifoTransfersClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-fifo-transfers.csv") is { } path)
        {
            await vm.ExportFifoTransfersCsvAsync(path);
        }
    }

    private async void OnExportFifoConsumptionsClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-fifo-consumptions.csv") is { } path)
        {
            await vm.ExportFifoConsumptionsCsvAsync(path);
        }
    }

    private async void OnExportFifoReturnsClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-fifo-returns.csv") is { } path)
        {
            await vm.ExportFifoReturnsCsvAsync(path);
        }
    }

    private async void OnExportSupplierDirectoryClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-supplier-directory.csv") is { } path)
        {
            await vm.ExportSupplierDirectoryCsvAsync(path);
        }
    }

    private async void OnExportPoSummaryClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-purchase-orders.csv") is { } path)
        {
            await vm.ExportPoSummaryCsvAsync(path, false, "Purchase Orders");
        }
    }

    private async void OnExportOutstandingPosClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-outstanding-pos.csv") is { } path)
        {
            await vm.ExportPoSummaryCsvAsync(path, true, "Outstanding POs");
        }
    }

    private async void OnExportGrnHistoryClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-goods-receipts.csv") is { } path)
        {
            await vm.ExportGrnHistoryCsvAsync(path);
        }
    }

    private async void OnExportPurchasePriceHistoryClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is ReportsViewModel vm && PromptCsvPath("axion-purchase-price-history.csv") is { } path)
        {
            await vm.ExportPurchasePriceHistoryCsvAsync(path);
        }
    }
}
