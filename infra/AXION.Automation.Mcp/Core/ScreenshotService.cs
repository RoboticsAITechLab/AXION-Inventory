using System.Drawing;
using System.Drawing.Imaging;
using FlaUI.Core.AutomationElements;

namespace Axion.Automation.Mcp.Core;

/// <summary>
/// Captures PNG screenshots strictly scoped to the AXION application window bounds
/// to avoid capturing unrelated private desktop content.
/// </summary>
public sealed class ScreenshotService
{
    public string OutputDirectory { get; }

    public ScreenshotService(string? outputDirectory = null)
    {
        OutputDirectory = string.IsNullOrWhiteSpace(outputDirectory)
            ? Path.Combine(Path.GetTempPath(), "axion-mcp", "screenshots")
            : outputDirectory;
        Directory.CreateDirectory(OutputDirectory);
    }

    public string CaptureWindow(Window window, string label = "axion")
    {
        var safeLabel = string.Concat(label.Where(c => char.IsLetterOrDigit(c) || c == '-' || c == '_'));
        if (string.IsNullOrWhiteSpace(safeLabel)) { safeLabel = "axion"; }
        var filePath = Path.Combine(OutputDirectory, $"{safeLabel}-{DateTime.UtcNow:yyyyMMdd-HHmmss-fff}.png");

        var rect = window.BoundingRectangle;
        var w = Math.Max(1, (int)rect.Width);
        var h = Math.Max(1, (int)rect.Height);
        var x = Math.Max(0, (int)rect.X);
        var y = Math.Max(0, (int)rect.Y);

        using var bmp = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.CopyFromScreen(x, y, 0, 0, new Size(w, h), CopyPixelOperation.SourceCopy);
        }
        bmp.Save(filePath, ImageFormat.Png);
        return filePath;
    }
}
