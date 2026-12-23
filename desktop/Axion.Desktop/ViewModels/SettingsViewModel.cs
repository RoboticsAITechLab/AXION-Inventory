using Axion.Interop;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Settings ViewModel providing real Light/Dark theme switching and Rust core diagnostics.
/// </summary>
public sealed partial class SettingsViewModel : ObservableObject
{
    private readonly Action<string> _onThemeChanged;
    private readonly CommerceService _commerce;

    [ObservableProperty]
    private string _selectedTheme;

    [ObservableProperty]
    private CoreRuntimeStatus _runtimeStatus;

    [ObservableProperty]
    private string? _backupStatus;

    public SettingsViewModel(Action<string> onThemeChanged, CommerceService commerce)
    {
        _onThemeChanged = onThemeChanged;
        _commerce = commerce;
        _selectedTheme = ThemeManager.CurrentTheme;
        _runtimeStatus = CoreRuntimeInfo.CheckRuntime();
    }

    partial void OnSelectedThemeChanged(string value)
    {
        ThemeManager.ApplyTheme(value, persist: true);
        _onThemeChanged(value);
    }

    [RelayCommand]
    private void SetLightTheme() => SelectedTheme = "Light";

    [RelayCommand]
    private void SetDarkTheme() => SelectedTheme = "Dark";

    [RelayCommand]
    private void RefreshDiagnostics()
    {
        RuntimeStatus = CoreRuntimeInfo.CheckRuntime();
    }

    public async Task CreateBackupAsync(string destPath)
    {
        var res = await _commerce.CreateBackupAsync(destPath);
        BackupStatus = res.IsSuccess && res.Data is not null
            ? $"Verified backup saved ({res.Data.SizeBytes} bytes)\nSHA-256: {res.Data.Sha256}"
            : $"Backup failed: {res.Error?.Message}";
    }

    public async Task VerifyBackupAsync(string path)
    {
        var res = await _commerce.VerifyBackupAsync(path);
        BackupStatus = res.IsSuccess && res.Data is not null
            ? $"Backup OK ({res.Data.SizeBytes} bytes)\nSHA-256: {res.Data.Sha256}"
            : $"Verification failed: {res.Error?.Message}";
    }
}
