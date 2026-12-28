namespace Axion.Services;

/// <summary>
/// Centralized local data directory resolver for AXION Inventory.
/// Checks the <c>AXION_DATA_DIR</c> environment variable first (for isolated
/// automated testing / portable deployments), falling back to
/// <c>%LOCALAPPDATA%\AXION</c>.
/// </summary>
public static class AxionPaths
{
    public const string DataDirEnvVar = "AXION_DATA_DIR";

    public static string DataRoot
    {
        get
        {
            var overrideDir = Environment.GetEnvironmentVariable(DataDirEnvVar);
            if (!string.IsNullOrWhiteSpace(overrideDir))
            {
                return Path.GetFullPath(overrideDir.Trim());
            }
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "AXION");
        }
    }

    public static string DatabasePath => Path.Combine(DataRoot, "data", "axion.db");
    public static string BackupDirectory => Path.Combine(DataRoot, "backups");
    public static string SessionFilePath => Path.Combine(DataRoot, "security", "session.dpapi");
    public static string ProductMediaDirectory => Path.Combine(DataRoot, "media", "products");
    public static string UiSettingsPath => Path.Combine(DataRoot, "ui-settings.json");
}
