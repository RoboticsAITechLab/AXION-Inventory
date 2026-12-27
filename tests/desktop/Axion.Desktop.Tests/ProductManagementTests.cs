using System.IO;
using Axion.Services;
using Xunit;

namespace Axion.Desktop.Tests;

public sealed class ProductManagementTests : IDisposable
{
    private readonly string _tempDir;
    private readonly ProductImageService _images;

    public ProductManagementTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), $"axion-img-test-{Guid.NewGuid():N}");
        Directory.CreateDirectory(_tempDir);
        _images = new ProductImageService(_tempDir);
    }

    public void Dispose()
    {
        if (Directory.Exists(_tempDir))
        {
            Directory.Delete(_tempDir, recursive: true);
        }
    }

    [Fact]
    public void ProductImageService_ImportsValidPng_AndResolvesPath()
    {
        // Minimal valid 1x1 PNG bytes
        byte[] pngBytes =
        [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A,
            0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
            0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
            0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41,
            0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
            0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
            0x42, 0x60, 0x82
        ];

        var src = Path.Combine(_tempDir, "sample.png");
        File.WriteAllBytes(src, pngBytes);

        var imageRef = _images.ImportImage(src);
        Assert.EndsWith(".png", imageRef, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain(Path.DirectorySeparatorChar, imageRef);

        var resolved = _images.ResolvePath(imageRef);
        Assert.NotNull(resolved);
        Assert.True(File.Exists(resolved));

        _images.DeleteImage(imageRef);
        Assert.Null(_images.ResolvePath(imageRef));
    }

    [Fact]
    public void ProductImageService_RejectsInvalidExtension_AndPathTraversal()
    {
        var txt = Path.Combine(_tempDir, "evil.exe");
        File.WriteAllText(txt, "not an image");
        Assert.Throws<InvalidOperationException>(() => _images.ImportImage(txt));

        Assert.Null(_images.ResolvePath("../secret.png"));
        Assert.Null(_images.ResolvePath("C:\\Windows\\System32\\a.png"));
        Assert.Null(_images.ResolvePath("missing-file.png"));
    }

    [Fact]
    public void ProductDto_AndCategoryDto_ReportAccurateStatusAndFormatting()
    {
        var active = new ProductDto(
            "id-1", null, null, null, null, "unit-1", "PCS",
            "SKU-001", "001234", "Widget", "Desc", "abc.png",
            "USD", 1050, 1999, 1800, 25000, true, 1, 1000, 2000, null);
        Assert.Equal("Active", active.StatusLabel);
        Assert.Equal("USD 10.50", active.FormattedCostPrice);
        Assert.Equal("USD 19.99", active.FormattedSalePrice);
        Assert.Equal("18.00%", active.FormattedTaxRate);
        Assert.Equal("2.5 PCS", active.FormattedReorder);

        var archived = active with { IsActive = false, DeletedAt = 3000 };
        Assert.Equal("Archived", archived.StatusLabel);

        var catActive = new CategoryDto("c-1", null, "Electronics", true, 1, null);
        var catArchived = catActive with { IsActive = false, DeletedAt = 5000 };
        Assert.Equal("Active", catActive.StatusLabel);
        Assert.Equal("Archived", catArchived.StatusLabel);
    }

    [Fact]
    public void ProductDto_AllowsExplicitZeroSellingPrice_ForFreeItems()
    {
        var sample = new ProductDto(
            "id-free", null, null, null, null, "unit-1", "PCS",
            "SAMPLE-01", null, "Free Sample", null, null,
            "INR", 500, 0, 0, 0, true, 1, 1000, 1000, null);
        Assert.Equal("INR 0.00", sample.FormattedSalePrice);
        Assert.Equal("Active", sample.StatusLabel);
    }
}
