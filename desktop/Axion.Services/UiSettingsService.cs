using System.Text.Json;

namespace Axion.Services;

/// <summary>
/// Non-business UI preferences persisted outside the SQLite business database.
/// </summary>
public sealed class UiSettings
{
    /// <summary>
    /// Selected visual theme: <c>"Light"</c> or <c>"Dark"</c>.
    /// </summary>
    public string Theme { get; set; } = "Light";

    /// <summary>
    /// Preferred document page format: <c>"A4"</c> or <c>"Letter"</c>.
    /// </summary>
    public string DocumentPageFormat { get; set; } = "A4";

    /// <summary>
    /// Optional local file path to the business logo rendered on PDFs and print previews.
    /// </summary>
    public string? DocumentLogoPath { get; set; }

    /// <summary>
    /// Optional footer text rendered on generated sales invoices and purchase orders.
    /// </summary>
    public string? DocumentFooter { get; set; }

    /// <summary>
    /// Optional default notes rendered on generated documents.
    /// </summary>
    public string? DocumentDefaultNotes { get; set; }

    /// <summary>
    /// Optional bank / payment instructions rendered on generated invoices.
    /// </summary>
    public string? DocumentBankDetails { get; set; }

    /// <summary>
    /// Optional terms and conditions rendered at the bottom of generated documents.
    /// </summary>
    public string? DocumentTermsAndConditions { get; set; }

    /// <summary>
    /// Optional local file path to the authorized digital signature image (PNG/JPG).
    /// </summary>
    public string? DocumentSignaturePath { get; set; }

    /// <summary>
    /// Optional authorized signatory name printed under the signature line.
    /// </summary>
    public string? DocumentSignatoryName { get; set; }

    /// <summary>
    /// Optional authorized signatory title/designation (e.g., Proprietor, Director).
    /// </summary>
    public string? DocumentSignatoryTitle { get; set; }
}

/// <summary>
/// Reads and writes non-business desktop UI preferences under <c>%LOCALAPPDATA%\AXION\ui-settings.json</c>.
/// </summary>
public static class UiSettingsService
{
    private static readonly JsonSerializerOptions JsonOptions = new() { WriteIndented = true };

    private static string SettingsPath =>
        Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "AXION",
            "ui-settings.json");

    /// <summary>
    /// Loads saved UI settings, falling back to safe defaults if missing or unreadable.
    /// </summary>
    public static UiSettings Load()
    {
        try
        {
            if (!File.Exists(SettingsPath))
            {
                return new UiSettings();
            }

            var json = File.ReadAllText(SettingsPath);
            var settings = JsonSerializer.Deserialize<UiSettings>(json);
            if (settings is null || (settings.Theme != "Light" && settings.Theme != "Dark"))
            {
                return new UiSettings();
            }

            return settings;
        }
        catch (IOException)
        {
            return new UiSettings();
        }
        catch (JsonException)
        {
            return new UiSettings();
        }
    }

    /// <summary>
    /// Persists UI settings safely to local application data.
    /// </summary>
    public static void Save(UiSettings settings)
    {
        try
        {
            var dir = Path.GetDirectoryName(SettingsPath);
            if (!string.IsNullOrEmpty(dir))
            {
                Directory.CreateDirectory(dir);
            }

            var json = JsonSerializer.Serialize(settings, JsonOptions);
            File.WriteAllText(SettingsPath, json);
        }
        catch (IOException)
        {
            // Non-fatal: theme preference remains active for current session.
        }
    }
}
