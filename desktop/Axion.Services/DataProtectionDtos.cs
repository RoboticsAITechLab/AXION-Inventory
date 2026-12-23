using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services;

public sealed class BackupManifestDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("backup_type")] public string BackupType { get; set; } = "";
    [JsonPropertyName("file_path")] public string FilePath { get; set; } = "";
    [JsonPropertyName("file_size_bytes")] public ulong FileSizeBytes { get; set; }
    [JsonPropertyName("sha256_checksum")] public string? Sha256Checksum { get; set; }
    [JsonPropertyName("schema_version")] public long SchemaVersion { get; set; }
    [JsonPropertyName("is_encrypted")] public bool IsEncrypted { get; set; }
    [JsonPropertyName("encryption_algo")] public string? EncryptionAlgo { get; set; }
    [JsonPropertyName("verification_status")] public string VerificationStatus { get; set; } = "";
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("duration_ms")] public long DurationMs { get; set; }
    [JsonPropertyName("is_protected")] public bool IsProtected { get; set; }
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string CreatedDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
    public string SizeDisplay => FormatBytes(FileSizeBytes);
    public string EncryptionDisplay => IsEncrypted ? "AES-256-GCM" : "Plain";

    public static string FormatBytes(ulong bytes) => bytes switch
    {
        >= 1_048_576 => $"{bytes / 1_048_576d:F2} MB",
        >= 1_024 => $"{bytes / 1_024d:F1} KB",
        _ => $"{bytes} B"
    };
}

public sealed class BackupScheduleDto
{
    [JsonPropertyName("enabled")] public bool Enabled { get; set; }
    [JsonPropertyName("frequency")] public string Frequency { get; set; } = "DAILY";
    [JsonPropertyName("destination_dir")] public string DestinationDir { get; set; } = "";
    [JsonPropertyName("run_hour_utc")] public long RunHourUtc { get; set; }
    [JsonPropertyName("max_backups")] public long MaxBackups { get; set; }
    [JsonPropertyName("encrypt_backups")] public bool EncryptBackups { get; set; }
    [JsonPropertyName("next_run_at")] public long? NextRunAt { get; set; }
}

public sealed class VerificationResultDto
{
    [JsonPropertyName("backup_id")] public string BackupId { get; set; } = "";
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("checksum_ok")] public bool ChecksumOk { get; set; }
    [JsonPropertyName("details")] public string Details { get; set; } = "";
}

public sealed class RecoveryHistoryDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("backup_path")] public string BackupPath { get; set; } = "";
    [JsonPropertyName("target_path")] public string TargetPath { get; set; } = "";
    [JsonPropertyName("safety_backup_path")] public string? SafetyBackupPath { get; set; }
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string CreatedDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public sealed class DatabaseDiagnosticsDto
{
    [JsonPropertyName("overall_status")] public string OverallStatus { get; set; } = "Unknown";
    [JsonPropertyName("sqlite_version")] public string SqliteVersion { get; set; } = "";
    [JsonPropertyName("schema_version")] public long SchemaVersion { get; set; }
    [JsonPropertyName("migration_count")] public long MigrationCount { get; set; }
    [JsonPropertyName("integrity_check")] public string IntegrityCheck { get; set; } = "";
    [JsonPropertyName("foreign_key_violations")] public long ForeignKeyViolations { get; set; }
    [JsonPropertyName("db_size_bytes")] public ulong DbSizeBytes { get; set; }
    [JsonPropertyName("wal_size_bytes")] public ulong WalSizeBytes { get; set; }
    [JsonPropertyName("duration_ms")] public long DurationMs { get; set; }
}

public sealed class StorageStatusDto
{
    [JsonPropertyName("db_size_bytes")] public ulong DbSizeBytes { get; set; }
    [JsonPropertyName("backup_count")] public long BackupCount { get; set; }
    [JsonPropertyName("total_backup_bytes")] public ulong TotalBackupBytes { get; set; }
    [JsonPropertyName("latest_backup_at")] public long? LatestBackupAt { get; set; }
    [JsonPropertyName("latest_verification_status")] public string LatestVerificationStatus { get; set; } = "NONE";
}

public sealed class MaintenanceHistoryDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("operation")] public string Operation { get; set; } = "";
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("duration_ms")] public long DurationMs { get; set; }
    [JsonPropertyName("details")] public string? Details { get; set; }
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string CreatedDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}
