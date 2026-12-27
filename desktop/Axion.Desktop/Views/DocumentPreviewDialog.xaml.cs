using System.IO;
using System.Windows;
using System.Windows.Documents;
using Axion.Services.Documents;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

/// <summary>
/// Real interactive document preview dialog with page navigation, zoom, Save PDF (QuestPDF), and Windows printing.
/// </summary>
public partial class DocumentPreviewDialog : Window
{
    private readonly FlowDocument _flowDocument;
    private readonly Func<byte[]> _pdfFactory;
    private readonly string _suggestedFileName;
    private readonly string _jobTitle;

    public DocumentPreviewDialog(
        string title,
        FlowDocument flowDocument,
        Func<byte[]> pdfFactory,
        string suggestedFileName,
        string jobTitle)
    {
        InitializeComponent();
        _flowDocument = flowDocument;
        _pdfFactory = pdfFactory;
        _suggestedFileName = suggestedFileName;
        _jobTitle = jobTitle;

        Title = title;
        TitleText.Text = title;
        PreviewViewer.Document = _flowDocument;
    }

    private void OnSavePdfClick(object sender, RoutedEventArgs e)
    {
        var dlg = new SaveFileDialog
        {
            Title = "Save PDF Document",
            Filter = "PDF Document (*.pdf)|*.pdf",
            FileName = _suggestedFileName,
            DefaultExt = ".pdf"
        };
        if (dlg.ShowDialog(this) != true)
        {
            return;
        }

        try
        {
            var pdfBytes = _pdfFactory();
            PdfDocumentGenerator.SavePdf(pdfBytes, dlg.FileName);
            StatusText.Text = $"Saved PDF: {dlg.FileName} ({pdfBytes.Length:N0} bytes).";
            MessageBox.Show(this, $"PDF saved successfully:\n{dlg.FileName}", "PDF Saved", MessageBoxButton.OK, MessageBoxImage.Information);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or InvalidOperationException)
        {
            StatusText.Text = $"Failed to save PDF: {ex.Message}";
            MessageBox.Show(this, $"Could not save PDF:\n{ex.Message}", "Save PDF Error", MessageBoxButton.OK, MessageBoxImage.Error);
        }
    }

    private void OnPrintClick(object sender, RoutedEventArgs e)
    {
        if (DocumentPrintService.PrintFlowDocument(_flowDocument, _jobTitle, out var err))
        {
            StatusText.Text = "Document sent to printer.";
        }
        else if (!string.IsNullOrEmpty(err))
        {
            StatusText.Text = err;
            MessageBox.Show(this, err, "Print Error", MessageBoxButton.OK, MessageBoxImage.Warning);
        }
        else
        {
            StatusText.Text = "Printing cancelled.";
        }
    }
}
