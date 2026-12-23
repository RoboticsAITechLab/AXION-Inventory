namespace Axion.Services;

/// <summary>
/// Safe local product image storage outside SQLite under <c>%LOCALAPPDATA%\AXION\media\products</c>.
/// Validates extension, file size, magic bytes, and prevents path traversal.
/// </summary>
public sealed class ProductImageService
{
    /// <summary>Maximum allowed product image size (2 MiB).</summary>
    public const long MaxImageBytes = 2 * 1024 * 1024;

    private static readonly HashSet<string> AllowedExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".png", ".jpg", ".jpeg", ".webp"
    };

    private readonly string _mediaDirectory;

    public ProductImageService(string? customDirectory = null)
    {
        _mediaDirectory = customDirectory ?? Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "AXION",
            "media",
            "products");
    }

    public string MediaDirectory => _mediaDirectory;

    /// <summary>
    /// Validates and copies an image into the managed media folder under a random safe filename.
    /// Returns only the relative filename (never an absolute path).
    /// </summary>
    public string ImportImage(string sourcePath)
    {
        if (string.IsNullOrWhiteSpace(sourcePath) || !File.Exists(sourcePath))
        {
            throw new InvalidOperationException("Selected image file does not exist.");
        }

        var ext = Path.GetExtension(sourcePath);
        if (!AllowedExtensions.Contains(ext))
        {
            throw new InvalidOperationException("Unsupported image format. Allowed: PNG, JPG, JPEG, WebP.");
        }

        var info = new FileInfo(sourcePath);
        if (info.Length == 0 || info.Length > MaxImageBytes)
        {
            throw new InvalidOperationException("Image file must be non-empty and at most 2 MB.");
        }

        var header = new byte[12];
        using (var fs = File.OpenRead(sourcePath))
        {
            var read = fs.Read(header, 0, header.Length);
            if (!HasValidMagicBytes(header.AsSpan(0, read), ext))
            {
                throw new InvalidOperationException("File contents do not match a valid image header.");
            }
        }

        Directory.CreateDirectory(_mediaDirectory);
        var safeFileName = $"{Guid.NewGuid():N}{ext.ToLowerInvariant()}";
        var destPath = Path.Combine(_mediaDirectory, safeFileName);
        File.Copy(sourcePath, destPath, overwrite: false);
        return safeFileName;
    }

    /// <summary>
    /// Resolves a stored safe filename to its full path, rejecting any traversal attempt.
    /// Returns <c>null</c> if missing or invalid.
    /// </summary>
    public string? ResolvePath(string? imageRef)
    {
        if (string.IsNullOrWhiteSpace(imageRef))
        {
            return null;
        }
        if (imageRef.Contains('/') || imageRef.Contains('\\') || imageRef.Contains("..") || imageRef.Contains(':'))
        {
            return null;
        }

        var full = Path.GetFullPath(Path.Combine(_mediaDirectory, imageRef));
        var root = Path.GetFullPath(_mediaDirectory);
        if (!full.StartsWith(root, StringComparison.OrdinalIgnoreCase))
        {
            return null;
        }
        return File.Exists(full) ? full : null;
    }

    /// <summary>
    /// Safely deletes an unused internal image file if it exists.
    /// </summary>
    public void DeleteImage(string? imageRef)
    {
        var path = ResolvePath(imageRef);
        if (path is not null && File.Exists(path))
        {
            try
            {
                File.Delete(path);
            }
            catch (IOException)
            {
                // Non-fatal cleanup failure.
            }
        }
    }

    private static bool HasValidMagicBytes(ReadOnlySpan<byte> header, string ext)
    {
        if (ext.Equals(".png", StringComparison.OrdinalIgnoreCase))
        {
            return header.Length >= 8 && header[0] == 0x89 && header[1] == 0x50 && header[2] == 0x4E && header[3] == 0x47;
        }
        if (ext.Equals(".jpg", StringComparison.OrdinalIgnoreCase) || ext.Equals(".jpeg", StringComparison.OrdinalIgnoreCase))
        {
            return header.Length >= 3 && header[0] == 0xFF && header[1] == 0xD8 && header[2] == 0xFF;
        }
        if (ext.Equals(".webp", StringComparison.OrdinalIgnoreCase))
        {
            return header.Length >= 12 &&
                   header[0] == 'R' && header[1] == 'I' && header[2] == 'F' && header[3] == 'F' &&
                   header[8] == 'W' && header[9] == 'E' && header[10] == 'B' && header[11] == 'P';
        }
        return false;
    }
}
