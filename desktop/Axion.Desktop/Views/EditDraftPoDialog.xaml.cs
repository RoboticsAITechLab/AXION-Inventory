using System.Collections.ObjectModel;
using System.Globalization;
using System.Windows;
using Axion.Desktop.ViewModels;
using Axion.Services;

namespace Axion.Desktop.Views;

public sealed class EditablePoLineRow
{
    public string ProductId { get; init; } = string.Empty;
    public string ProductLabel { get; init; } = string.Empty;
    public string QtyText { get; set; } = "1";
    public string UnitCostText { get; set; } = "0.00";
    public string DiscountPctText { get; set; } = "0";
    public string TaxPctText { get; set; } = "0";
}

public partial class EditDraftPoDialog : Window
{
    private readonly ObservableCollection<EditablePoLineRow> _rows = [];
    private readonly IReadOnlyList<LookupOption> _products;

    public IReadOnlyList<PoLineEditDto> EditedLines { get; private set; } = [];

    public EditDraftPoDialog(
        string poDocNumber,
        string supplierName,
        IReadOnlyList<PoItemDto> existingItems,
        IReadOnlyList<LookupOption> products)
    {
        InitializeComponent();
        _products = products;
        HeaderText.Text = $"Edit Purchase Order — {poDocNumber} ({supplierName})";
        AddProductCombo.ItemsSource = products;
        AddProductCombo.SelectedValue = products.Count > 0 ? products[0].Id : null;

        foreach (var it in existingItems)
        {
            _rows.Add(new EditablePoLineRow
            {
                ProductId = it.ProductId,
                ProductLabel = $"{it.Sku} — {it.ProductName}",
                QtyText = (it.OrderedScaled / 10_000.0m).ToString("0.####", CultureInfo.InvariantCulture),
                UnitCostText = (it.UnitCostMinor / 100.0m).ToString("F2", CultureInfo.InvariantCulture),
                DiscountPctText = "0",
                TaxPctText = "0"
            });
        }
        LinesGrid.ItemsSource = _rows;
    }

    private void OnAddLineClick(object sender, RoutedEventArgs e)
    {
        if (AddProductCombo.SelectedValue is not string pid || string.IsNullOrWhiteSpace(pid))
        {
            return;
        }
        var label = _products.FirstOrDefault(p => p.Id == pid)?.Label ?? pid;
        _rows.Add(new EditablePoLineRow { ProductId = pid, ProductLabel = label });
    }

    private void OnRemoveLineClick(object sender, RoutedEventArgs e)
    {
        if (LinesGrid.SelectedItem is EditablePoLineRow row)
        {
            _rows.Remove(row);
        }
    }

    private void OnSaveClick(object sender, RoutedEventArgs e)
    {
        ErrorText.Visibility = Visibility.Collapsed;
        if (_rows.Count == 0)
        {
            ShowError("Purchase order must have at least one line item.");
            return;
        }
        var lines = new List<PoLineEditDto>();
        foreach (var row in _rows)
        {
            if (!decimal.TryParse(row.QtyText, NumberStyles.Number, CultureInfo.InvariantCulture, out var qty) || qty <= 0 ||
                !decimal.TryParse(row.UnitCostText, NumberStyles.Number, CultureInfo.InvariantCulture, out var cost) || cost < 0 ||
                !decimal.TryParse(row.DiscountPctText, NumberStyles.Number, CultureInfo.InvariantCulture, out var disc) || disc < 0 || disc > 100 ||
                !decimal.TryParse(row.TaxPctText, NumberStyles.Number, CultureInfo.InvariantCulture, out var tax) || tax < 0 || tax > 100)
            {
                ShowError($"Invalid numeric values for {row.ProductLabel}. Qty > 0, Cost >= 0, Discount/Tax 0–100%.");
                return;
            }
            lines.Add(new PoLineEditDto(
                row.ProductId,
                (long)Math.Round(qty * 10_000m),
                (long)Math.Round(cost * 100m),
                (long)Math.Round(disc * 100m),
                (long)Math.Round(tax * 100m)));
        }
        EditedLines = lines;
        DialogResult = true;
    }

    private void ShowError(string message)
    {
        ErrorText.Text = message;
        ErrorText.Visibility = Visibility.Visible;
    }
}
