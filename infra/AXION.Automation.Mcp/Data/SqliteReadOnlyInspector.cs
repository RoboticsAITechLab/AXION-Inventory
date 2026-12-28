using System.Text;

namespace Axion.Automation.Mcp.Data;

public sealed class DatabaseInspectionInfo
{
    public string DataRoot { get; init; } = "";
    public string DatabasePath { get; init; } = "";
    public bool DatabaseExists { get; init; }
    public long DatabaseSizeBytes { get; init; }
    public bool ValidSqliteHeader { get; init; }
    public bool WalExists { get; init; }
    public long WalSizeBytes { get; init; }
    public bool ShmExists { get; init; }
    public long ShmSizeBytes { get; init; }
    public string? LastWriteUtc { get; init; }
}

public sealed class IsolationVerificationResult
{
    public bool IsIsolated { get; init; }
    public string ExpectedRoot { get; init; } = "";
    public string DefaultProductionRoot { get; init; } = "";
    public bool DefaultDbExists { get; init; }
    public string? DefaultDbLastWriteUtc { get; init; }
    public int FilesInsideExpectedRoot { get; init; }
    public string Summary { get; init; } = "";
}

/// <summary>
/// Strictly read-only SQLite/filesystem inspector (Batch 5).
/// Never writes to, locks, or deletes any database files.
/// </summary>
public sealed class SqliteReadOnlyInspector
{
    private static readonly byte[] SqliteMagic = Encoding.ASCII.GetBytes("SQLite format 3\0");

    public DatabaseInspectionInfo InspectDatabase(string dataRoot)
    {
        var root = Path.GetFullPath(dataRoot);
        var dbPath = Path.Combine(root, "data", "axion.db");
        var walPath = dbPath + "-wal";
        var shmPath = dbPath + "-shm";

        var exists = File.Exists(dbPath);
        long dbSize = 0;
        bool validHeader = false;
        string? lastWrite = null;

        if (exists)
        {
            var fi = new FileInfo(dbPath);
            dbSize = fi.Length;
            lastWrite = fi.LastWriteTimeUtc.ToString("O");
            validHeader = HasValidSqliteHeader(dbPath);
        }

        return new DatabaseInspectionInfo
        {
            DataRoot = root,
            DatabasePath = dbPath,
            DatabaseExists = exists,
            DatabaseSizeBytes = dbSize,
            ValidSqliteHeader = validHeader,
            WalExists = File.Exists(walPath),
            WalSizeBytes = File.Exists(walPath) ? new FileInfo(walPath).Length : 0,
            ShmExists = File.Exists(shmPath),
            ShmSizeBytes = File.Exists(shmPath) ? new FileInfo(shmPath).Length : 0,
            LastWriteUtc = lastWrite
        };
    }

    public IsolationVerificationResult VerifyIsolation(string expectedTestDataRoot, DateTime? defaultDbBaselineUtc = null)
    {
        var expected = Path.GetFullPath(expectedTestDataRoot);
        var defaultRoot = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "AXION");
        var defaultDb = Path.Combine(defaultRoot, "data", "axion.db");

        var isSeparatePath = !string.Equals(
            expected.TrimEnd(Path.DirectorySeparatorChar),
            defaultRoot.TrimEnd(Path.DirectorySeparatorChar),
            StringComparison.OrdinalIgnoreCase);

        var defaultExists = File.Exists(defaultDb);
        DateTime? defaultWriteUtc = defaultExists ? File.GetLastWriteTimeUtc(defaultDb) : null;
        var untouched = !defaultDbBaselineUtc.HasValue || !defaultWriteUtc.HasValue || defaultWriteUtc.Value == defaultDbBaselineUtc.Value;

        var fileCount = Directory.Exists(expected)
            ? Directory.GetFiles(expected, "*", SearchOption.AllDirectories).Length
            : 0;

        var ok = isSeparatePath && untouched;
        return new IsolationVerificationResult
        {
            IsIsolated = ok,
            ExpectedRoot = expected,
            DefaultProductionRoot = defaultRoot,
            DefaultDbExists = defaultExists,
            DefaultDbLastWriteUtc = defaultWriteUtc?.ToString("O"),
            FilesInsideExpectedRoot = fileCount,
            Summary = ok
                ? $"Isolated inside '{expected}' ({fileCount} file(s)); default root untouched."
                : $"ISOLATION MISMATCH: separatePath={isSeparatePath}, defaultUntouched={untouched}."
        };
    }

    private static bool HasValidSqliteHeader(string path)
    {
        try
        {
            using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
            if (fs.Length < 16) { return false; }
            var buf = new byte[16];
            var read = fs.Read(buf, 0, 16);
            return read == 16 && buf.SequenceEqual(SqliteMagic);
        }
        catch
        {
            return false;
        }
    }
}
