using System.Collections.ObjectModel;
using System.Globalization;
using System.IO;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// ViewModel for the Phase 8 Enterprise Data Protection Center.
/// </summary>
public sealed partial class DataProtectionViewModel : ObservableObject
{
    private readonly DataProtectionService _service;

    public ObservableCollection<BackupManifestDto> Backups { get; } = [];
    public ObservableCollection<RecoveryHistoryDto> RecoveryHistory { get; } = [];
    public ObservableCollection<MaintenanceHistoryDto> MaintenanceHistory { get; } = [];

    public string[] BackupTypes { get; } = ["FULL", "MANUAL"];
    public string[] Frequencies { get; } = ["DAILY", "WEEKLY", "MONTHLY"];

    [ObservableProperty] private string _statusMessage = "Ready";
    [ObservableProperty] private bool _isBusy;

    // Overview KPIs
    [ObservableProperty] private string _healthStatus = "Unknown";
    [ObservableProperty] private string _dbSizeDisplay = "0 B";
    [ObservableProperty] private string _backupCountDisplay = "0";
    [ObservableProperty] private string _totalBackupSizeDisplay = "0 B";
    [ObservableProperty] private string _latestVerificationDisplay = "NONE";
    [ObservableProperty] private string _sqliteVersionDisplay = "—";
    [ObservableProperty] private string _schemaVersionDisplay = "—";
    [ObservableProperty] private string _integrityCheckDisplay = "—";
    [ObservableProperty] private string _fkViolationsDisplay = "0";
    [ObservableProperty] private string _walSizeDisplay = "0 B";

    // Backup form
    [ObservableProperty] private string _selectedBackupType = "FULL";
    [ObservableProperty] private string _destinationDir = DataProtectionService.DefaultBackupDirectory;
    [ObservableProperty] private BackupManifestDto? _selectedBackup;
    [ObservableProperty] private string _restoreTargetPath = Path.Combine(DataProtectionService.DefaultBackupDirectory, "recovered_copy.db");

    // Scheduler form
    [ObservableProperty] private bool _scheduleEnabled;
    [ObservableProperty] private string _scheduleFrequency = "DAILY";
    [ObservableProperty] private string _scheduleRunHour = "2";
    [ObservableProperty] private string _scheduleMaxBackups = "30";
    [ObservableProperty] private bool _scheduleEncrypt;

    public DataProtectionViewModel(DataProtectionService service)
    {
        _service = service;
        _ = RefreshAllAsync();
    }

    [RelayCommand]
    private async Task RefreshAllAsync()
    {
        IsBusy = true;
        try
        {
            var backupsRes = await _service.ListBackupsAsync();
            if (backupsRes.IsSuccess && backupsRes.Data is { } list)
            {
                Backups.Clear();
                foreach (var b in list) { Backups.Add(b); }
            }

            var storageRes = await _service.GetStorageStatusAsync();
            if (storageRes.IsSuccess && storageRes.Data is { } st)
            {
                DbSizeDisplay = BackupManifestDto.FormatBytes(st.DbSizeBytes);
                BackupCountDisplay = st.BackupCount.ToString(CultureInfo.InvariantCulture);
                TotalBackupSizeDisplay = BackupManifestDto.FormatBytes(st.TotalBackupBytes);
                LatestVerificationDisplay = st.LatestVerificationStatus;
            }

            var schedRes = await _service.GetScheduleAsync(DataProtectionService.DefaultBackupDirectory);
            if (schedRes.IsSuccess && schedRes.Data is { } sc)
            {
                ScheduleEnabled = sc.Enabled;
                ScheduleFrequency = sc.Frequency;
                DestinationDir = string.IsNullOrWhiteSpace(sc.DestinationDir) ? DataProtectionService.DefaultBackupDirectory : sc.DestinationDir;
                ScheduleRunHour = sc.RunHourUtc.ToString(CultureInfo.InvariantCulture);
                ScheduleMaxBackups = sc.MaxBackups.ToString(CultureInfo.InvariantCulture);
                ScheduleEncrypt = sc.EncryptBackups;
            }

            var recRes = await _service.ListRecoveryHistoryAsync();
            if (recRes.IsSuccess && recRes.Data is { } rh)
            {
                RecoveryHistory.Clear();
                foreach (var r in rh) { RecoveryHistory.Add(r); }
            }

            var maintRes = await _service.ListMaintenanceHistoryAsync();
            if (maintRes.IsSuccess && maintRes.Data is { } mh)
            {
                MaintenanceHistory.Clear();
                foreach (var m in mh) { MaintenanceHistory.Add(m); }
            }

            StatusMessage = $"Data Protection Center refreshed at {DateTime.Now:HH:mm:ss}.";
        }
        finally
        {
            IsBusy = false;
        }
    }

    public async Task CreateBackupWithPassphraseAsync(string passphrase)
    {
        IsBusy = true;
        try
        {
            var res = await _service.CreateBackupAsync(
                SelectedBackupType,
                DestinationDir.Trim(),
                string.IsNullOrEmpty(passphrase) ? null : passphrase);
            StatusMessage = res.IsSuccess
                ? $"Backup created ({res.Data?.SizeDisplay}, {res.Data?.EncryptionDisplay})."
                : (res.Error?.Message ?? "Backup failed.");
            await RefreshAllAsync();
        }
        finally
        {
            IsBusy = false;
        }
    }

    public async Task VerifySelectedAsync(bool level2, string passphrase)
    {
        if (SelectedBackup is null)
        {
            StatusMessage = "Select a backup to verify.";
            return;
        }
        IsBusy = true;
        try
        {
            var res = await _service.VerifyBackupAsync(
                SelectedBackup.Id,
                level2,
                string.IsNullOrEmpty(passphrase) ? null : passphrase);
            StatusMessage = res.IsSuccess
                ? $"{res.Data?.Status}: {res.Data?.Details}"
                : (res.Error?.Message ?? "Verification failed.");
            await RefreshAllAsync();
        }
        finally
        {
            IsBusy = false;
        }
    }

    public async Task RestoreSelectedAsync(string passphrase)
    {
        if (SelectedBackup is null)
        {
            StatusMessage = "Select a backup to restore.";
            return;
        }
        if (string.IsNullOrWhiteSpace(RestoreTargetPath))
        {
            StatusMessage = "Enter a valid restore destination path.";
            return;
        }
        IsBusy = true;
        try
        {
            var safetyDir = Path.Combine(DestinationDir.Trim(), "pre_restore_safety");
            var res = await _service.RestoreBackupAsync(
                SelectedBackup.Id,
                RestoreTargetPath.Trim(),
                safetyDir,
                string.IsNullOrEmpty(passphrase) ? null : passphrase);
            StatusMessage = res.IsSuccess
                ? $"Restored to {res.Data?.TargetPath} (safety backup created)."
                : (res.Error?.Message ?? "Restore failed.");
            await RefreshAllAsync();
        }
        finally
        {
            IsBusy = false;
        }
    }

    [RelayCommand]
    private async Task DeleteSelectedBackupAsync()
    {
        if (SelectedBackup is null)
        {
            StatusMessage = "Select a backup to delete.";
            return;
        }
        var res = await _service.DeleteBackupAsync(SelectedBackup.Id);
        StatusMessage = res.IsSuccess ? "Backup deleted." : (res.Error?.Message ?? "Delete blocked.");
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task SaveScheduleAsync()
    {
        if (!long.TryParse(ScheduleRunHour, NumberStyles.Integer, CultureInfo.InvariantCulture, out var hour))
        {
            hour = 2;
        }
        if (!long.TryParse(ScheduleMaxBackups, NumberStyles.Integer, CultureInfo.InvariantCulture, out var maxB))
        {
            maxB = 30;
        }
        var res = await _service.SaveScheduleAsync(
            ScheduleEnabled,
            ScheduleFrequency,
            DestinationDir.Trim(),
            hour,
            maxB,
            ScheduleEncrypt);
        StatusMessage = res.IsSuccess
            ? $"Schedule saved ({res.Data?.Frequency}, enabled={res.Data?.Enabled})."
            : (res.Error?.Message ?? "Failed to save schedule.");
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task RunDiagnosticsAsync()
    {
        var res = await _service.RunDiagnosticsAsync();
        if (res.IsSuccess && res.Data is { } d)
        {
            HealthStatus = d.OverallStatus;
            SqliteVersionDisplay = d.SqliteVersion;
            SchemaVersionDisplay = $"v{d.SchemaVersion} ({d.MigrationCount} migrations)";
            IntegrityCheckDisplay = d.IntegrityCheck;
            FkViolationsDisplay = d.ForeignKeyViolations.ToString(CultureInfo.InvariantCulture);
            DbSizeDisplay = BackupManifestDto.FormatBytes(d.DbSizeBytes);
            WalSizeDisplay = BackupManifestDto.FormatBytes(d.WalSizeBytes);
            StatusMessage = $"Diagnostics complete: {d.OverallStatus} ({d.DurationMs} ms).";
        }
        else
        {
            StatusMessage = res.Error?.Message ?? "Diagnostics failed.";
        }
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task RunWalCheckpointAsync()
    {
        var res = await _service.RunWalCheckpointAsync();
        StatusMessage = res.IsSuccess
            ? $"WAL checkpoint {res.Data?.Status}: {res.Data?.Details}"
            : (res.Error?.Message ?? "WAL checkpoint failed.");
        await RefreshAllAsync();
    }

    [RelayCommand]
    private async Task RunOptimizeAsync()
    {
        var res = await _service.RunOptimizeAsync();
        StatusMessage = res.IsSuccess
            ? $"Optimize {res.Data?.Status}: {res.Data?.Details}"
            : (res.Error?.Message ?? "Optimize failed.");
        await RefreshAllAsync();
    }
}
