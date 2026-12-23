namespace Axion.Services;

/// <summary>
/// Async application service for Phase 8 Enterprise Data Protection, Encrypted Backups,
/// Scheduler, Recovery, Diagnostics, Maintenance, and Storage Status.
/// Delegates exclusively to Rust FFI.
/// </summary>
public sealed class DataProtectionService
{
    private readonly CatalogService _session;

    public DataProtectionService(CatalogService session)
    {
        _session = session;
    }

    public static string DefaultBackupDirectory => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "AXION",
        "backups");

    public Task<CoreResult<BackupManifestDto>> CreateBackupAsync(
        string backupType,
        string destinationDir,
        string? passphrase,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BackupManifestDto>(new
        {
            op = "create_managed_backup",
            backup_type = backupType,
            destination_dir = destinationDir,
            passphrase = string.IsNullOrEmpty(passphrase) ? null : passphrase
        }, ct);

    public Task<CoreResult<List<BackupManifestDto>>> ListBackupsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<BackupManifestDto>>(new { op = "list_backup_manifests" }, ct);

    public Task<CoreResult<VerificationResultDto>> VerifyBackupAsync(
        string backupId,
        bool level2RestoreTest,
        string? passphrase,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<VerificationResultDto>(new
        {
            op = "verify_managed_backup",
            backup_id = backupId,
            level2_restore_test = level2RestoreTest,
            passphrase = string.IsNullOrEmpty(passphrase) ? null : passphrase
        }, ct);

    public Task<CoreResult<RecoveryHistoryDto>> RestoreBackupAsync(
        string backupId,
        string targetPath,
        string safetyBackupDir,
        string? passphrase,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<RecoveryHistoryDto>(new
        {
            op = "restore_managed_backup",
            backup_id = backupId,
            target_path = targetPath,
            safety_backup_dir = safetyBackupDir,
            passphrase = string.IsNullOrEmpty(passphrase) ? null : passphrase
        }, ct);

    public Task<CoreResult<bool>> DeleteBackupAsync(string backupId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "delete_managed_backup", backup_id = backupId }, ct);

    public Task<CoreResult<BackupScheduleDto>> GetScheduleAsync(string defaultDir, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BackupScheduleDto>(new { op = "get_backup_schedule", default_dir = defaultDir }, ct);

    public Task<CoreResult<BackupScheduleDto>> SaveScheduleAsync(
        bool enabled,
        string frequency,
        string destinationDir,
        long runHourUtc,
        long maxBackups,
        bool encryptBackups,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<BackupScheduleDto>(new
        {
            op = "save_backup_schedule",
            enabled,
            frequency,
            destination_dir = destinationDir,
            run_hour_utc = runHourUtc,
            max_backups = maxBackups,
            encrypt_backups = encryptBackups
        }, ct);

    public Task<CoreResult<DatabaseDiagnosticsDto>> RunDiagnosticsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<DatabaseDiagnosticsDto>(new { op = "run_database_diagnostics" }, ct);

    public Task<CoreResult<MaintenanceHistoryDto>> RunWalCheckpointAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<MaintenanceHistoryDto>(new { op = "run_wal_checkpoint" }, ct);

    public Task<CoreResult<MaintenanceHistoryDto>> RunOptimizeAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<MaintenanceHistoryDto>(new { op = "run_database_optimize" }, ct);

    public Task<CoreResult<StorageStatusDto>> GetStorageStatusAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<StorageStatusDto>(new { op = "get_storage_status" }, ct);

    public Task<CoreResult<List<RecoveryHistoryDto>>> ListRecoveryHistoryAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<RecoveryHistoryDto>>(new { op = "list_recovery_history" }, ct);

    public Task<CoreResult<List<MaintenanceHistoryDto>>> ListMaintenanceHistoryAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<MaintenanceHistoryDto>>(new { op = "list_maintenance_history" }, ct);
}
