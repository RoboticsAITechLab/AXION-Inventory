using System.IO;
using System.Windows;
using System.Windows.Media.Imaging;
using Axion.Services;
using Microsoft.Win32;

namespace Axion.Desktop.Views;

public partial class SignatureSetupDialog : Window
{
    private string? _selectedSourcePath;

    public bool Saved { get; private set; }

    public SignatureSetupDialog()
    {
        InitializeComponent();
        var current = UiSettingsService.Load();
        SignatoryNameBox.Text = current.DocumentSignatoryName ?? string.Empty;
        SignatoryTitleBox.Text = !string.IsNullOrWhiteSpace(current.DocumentSignatoryTitle)
            ? current.DocumentSignatoryTitle
            : "Authorized Signatory";
        if (!string.IsNullOrWhiteSpace(current.DocumentSignaturePath) && File.Exists(current.DocumentSignaturePath))
        {
            _selectedSourcePath = current.DocumentSignaturePath;
            SignaturePathBox.Text = current.DocumentSignaturePath;
            LoadPreview(current.DocumentSignaturePath);
        }
    }

    private void OnBrowseClick(object sender, RoutedEventArgs e)
    {
        var dlg = new OpenFileDialog
        {
            Title = "Select Signature Image",
            Filter = "Image Files (*.png;*.jpg;*.jpeg)|*.png;*.jpg;*.jpeg"
        };
        if (dlg.ShowDialog() == true)
        {
            _selectedSourcePath = dlg.FileName;
            SignaturePathBox.Text = dlg.FileName;
            LoadPreview(dlg.FileName);
        }
    }

    private void LoadPreview(string path)
    {
        try
        {
            var bmp = new BitmapImage();
            bmp.BeginInit();
            bmp.CacheOption = BitmapCacheOption.OnLoad;
            bmp.UriSource = new Uri(path, UriKind.Absolute);
            bmp.EndInit();
            bmp.Freeze();
            SignaturePreview.Source = bmp;
            SignaturePreview.Visibility = Visibility.Visible;
            PreviewPlaceholder.Visibility = Visibility.Collapsed;
        }
        catch (Exception ex) when (ex is IOException or NotSupportedException or UriFormatException)
        {
            SignaturePreview.Visibility = Visibility.Collapsed;
            PreviewPlaceholder.Text = "Could not preview image";
            PreviewPlaceholder.Visibility = Visibility.Visible;
        }
    }

    private void OnSaveClick(object sender, RoutedEventArgs e)
    {
        ErrorText.Visibility = Visibility.Collapsed;
        var name = SignatoryNameBox.Text.Trim();
        var title = SignatoryTitleBox.Text.Trim();
        if (string.IsNullOrWhiteSpace(name) && string.IsNullOrWhiteSpace(_selectedSourcePath))
        {
            ErrorText.Text = "Enter an authorized signatory name or select a signature image.";
            ErrorText.Visibility = Visibility.Visible;
            return;
        }

        string? savedImagePath = null;
        if (!string.IsNullOrWhiteSpace(_selectedSourcePath) && File.Exists(_selectedSourcePath))
        {
            try
            {
                var dir = Path.Combine(
                    Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                    "AXION");
                Directory.CreateDirectory(dir);
                var ext = Path.GetExtension(_selectedSourcePath).ToLowerInvariant();
                if (ext is not (".png" or ".jpg" or ".jpeg"))
                {
                    ext = ".png";
                }
                var dest = Path.Combine(dir, $"signature{ext}");
                if (!string.Equals(Path.GetFullPath(_selectedSourcePath), Path.GetFullPath(dest), StringComparison.OrdinalIgnoreCase))
                {
                    File.Copy(_selectedSourcePath, dest, overwrite: true);
                }
                savedImagePath = dest;
            }
            catch (IOException ex)
            {
                ErrorText.Text = $"Could not save signature image: {ex.Message}";
                ErrorText.Visibility = Visibility.Visible;
                return;
            }
        }

        var settings = UiSettingsService.Load();
        settings.DocumentSignatoryName = string.IsNullOrWhiteSpace(name) ? null : name;
        settings.DocumentSignatoryTitle = string.IsNullOrWhiteSpace(title) ? "Authorized Signatory" : title;
        settings.DocumentSignaturePath = savedImagePath;
        UiSettingsService.Save(settings);

        Saved = true;
        DialogResult = true;
    }

    private void OnSkipClick(object sender, RoutedEventArgs e)
    {
        Saved = false;
        DialogResult = true;
    }
}
