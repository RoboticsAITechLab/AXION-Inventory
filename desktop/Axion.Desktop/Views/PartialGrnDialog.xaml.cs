using System.Collections.ObjectModel;
using System.Globalization;
using System.Windows;
using Axion.Services;

namespace Axion.Desktop.Views;

public sealed class PartialGrnLineRow
{
    public bool IsSelected { get; set; }
    public string PoItemId { get; init; } = string.Empty;
    public string ProductId { get; init; } = string.Empty;
    public string Sku { get; init; } = string.Empty;
    public string ProductName { get; init; } = string.Empty;
    public long OrderedScaled { get; init; }
    public long ReceivedScaled { get; init; }
    public long RemainingScaled { get; init; }
    public long UnitCostMinor { get; init; }
    public string OrderedDisplay => $"{OrderedScaled / 10_000.0m:0.####}";
    public string ReceivedDisplay => $"{ReceivedScaled / 10_000.0m:0.####}";
    public string RemainingDisplay => $"{RemainingScaled / 10_000.0m:0.####}";
    public string AcceptQtyText { get; set; } = "0";
    public string RejectQtyText { get; set; } = "0";
}

public sealed record PartialGrnSubmissionLine(
    string PoItemId,
    string ProductId,
    long AcceptedScaled,
    long RejectedScaled,
    long UnitCostMinor);

public partial class PartialGrnDialog : Window
{
    private readonly ObservableCollection<PartialGrnLineRow> _rows = [];

    public string? SelectedWarehouseId { get; private set; }
    public string? DeliveryRef { get; private set; }
    public IReadOnlyList<PartialGrnSubmissionLine> LinesToReceive { get; private set; } = [];

    public PartialGrnDialog(
        string poDocNumber,
        string supplierName,
        IReadOnlyList<PoItemDto> items,
        IReadOnlyList<WarehouseDto> warehouses)
    {
        InitializeComponent();
        HeaderText.Text = $"Receive Goods — {poDocNumber} ({supplierName})";
        var activeWh = warehouses.Where(w => w.IsActive).ToList();
        WarehouseCombo.ItemsSource = activeWh;
        WarehouseCombo.SelectedValue = activeWh.FirstOrDefault()?.Id;

        foreach (var it in items.Where(i => i.RemainingScaled > 0))
        {
            _rows.Add(new PartialGrnLineRow
            {
                IsSelected = true,
                PoItemId = it.Id,
                ProductId = it.ProductId,
                Sku = it.Sku,
                ProductName = it.ProductName,
                OrderedScaled = it.OrderedScaled,
                ReceivedScaled = it.ReceivedScaled,
                RemainingScaled = it.RemainingScaled,
                UnitCostMinor = it.UnitCostMinor,
                AcceptQtyText = (it.RemainingScaled / 10_000.0m).ToString("0.####", CultureInfo.InvariantCulture),
                RejectQtyText = "0"
            });
        }
        LinesGrid.ItemsSource = _rows;
    }

    private void OnConfirmClick(object sender, RoutedEventArgs e)
    {
        ErrorText.Visibility = Visibility.Collapsed;
        if (WarehouseCombo.SelectedValue is not string whId || string.IsNullOrWhiteSpace(whId))
        {
            ShowError("Please select an active receiving warehouse.");
            return;
        }

        var selected = _rows.Where(r => r.IsSelected).ToList();
        if (selected.Count == 0)
        {
            ShowError("Select at least one line item to receive.");
            return;
        }

        var result = new List<PartialGrnSubmissionLine>();
        foreach (var row in selected)
        {
            if (!decimal.TryParse(row.AcceptQtyText, NumberStyles.Number, CultureInfo.InvariantCulture, out var accept) || accept < 0 ||
                !decimal.TryParse(row.RejectQtyText, NumberStyles.Number, CultureInfo.InvariantCulture, out var reject) || reject < 0)
            {
                ShowError($"Invalid quantity entered for {row.Sku}. Use non-negative numbers.");
                return;
            }
            var acceptScaled = (long)Math.Round(accept * 10_000m);
            var rejectScaled = (long)Math.Round(reject * 10_000m);
            if (acceptScaled + rejectScaled <= 0)
            {
                ShowError($"Enter a positive Accepted or Rejected quantity for {row.Sku}.");
                return;
            }
            if (acceptScaled + rejectScaled > row.RemainingScaled)
            {
                ShowError($"Total received ({accept + reject:0.####}) exceeds remaining ({row.RemainingDisplay}) for {row.Sku}.");
                return;
            }
            result.Add(new PartialGrnSubmissionLine(row.PoItemId, row.ProductId, acceptScaled, rejectScaled, row.UnitCostMinor));
        }

        SelectedWarehouseId = whId;
        DeliveryRef = string.IsNullOrWhiteSpace(DeliveryRefBox.Text) ? null : DeliveryRefBox.Text.Trim();
        LinesToReceive = result;
        DialogResult = true;
    }

    private void ShowError(string message)
    {
        ErrorText.Text = message;
        ErrorText.Visibility = Visibility.Visible;
    }
}
