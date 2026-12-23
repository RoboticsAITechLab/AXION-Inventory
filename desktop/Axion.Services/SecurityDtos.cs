using System.Globalization;
using System.Text.Json.Serialization;

namespace Axion.Services;

public sealed class SecurityUserDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("username")] public string Username { get; set; } = "";
    [JsonPropertyName("display_name")] public string DisplayName { get; set; } = "";
    [JsonPropertyName("email")] public string? Email { get; set; }
    [JsonPropertyName("phone")] public string? Phone { get; set; }
    [JsonPropertyName("is_active")] public bool IsActive { get; set; }
    [JsonPropertyName("failed_login_count")] public long FailedLoginCount { get; set; }
    [JsonPropertyName("locked_until_ms")] public long? LockedUntilMs { get; set; }
    [JsonPropertyName("last_login_at")] public long? LastLoginAt { get; set; }
    [JsonPropertyName("role_codes")] public List<string> RoleCodes { get; set; } = [];

    public string RolesDisplay => string.Join(", ", RoleCodes);
    public string StatusDisplay => IsActive ? "Active" : "Inactive";
}

public sealed class SecurityRoleDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("code")] public string Code { get; set; } = "";
    [JsonPropertyName("display_name")] public string DisplayName { get; set; } = "";
    [JsonPropertyName("description")] public string? Description { get; set; }
    [JsonPropertyName("approval_limit_minor")] public long ApprovalLimitMinor { get; set; }
    [JsonPropertyName("is_system")] public bool IsSystem { get; set; }
    [JsonPropertyName("is_active")] public bool IsActive { get; set; }
    [JsonPropertyName("permissions")] public List<string> Permissions { get; set; } = [];

    public string PermissionCountDisplay => $"{Permissions.Count} permissions";
}

public sealed class PermissionCatalogDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("module")] public string Module { get; set; } = "";
    [JsonPropertyName("description")] public string Description { get; set; } = "";
}

public sealed class LoginSessionDto
{
    [JsonPropertyName("session_id")] public string SessionId { get; set; } = "";
    [JsonPropertyName("token")] public string Token { get; set; } = "";
    [JsonPropertyName("expires_at")] public long ExpiresAt { get; set; }
    [JsonPropertyName("user")] public SecurityUserDto User { get; set; } = new();
    [JsonPropertyName("permissions")] public List<string> Permissions { get; set; } = [];
}

public sealed class SessionSummaryDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("user_id")] public string UserId { get; set; } = "";
    [JsonPropertyName("username")] public string Username { get; set; } = "";
    [JsonPropertyName("device_label")] public string DeviceLabel { get; set; } = "";
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }
    [JsonPropertyName("last_activity_at")] public long LastActivityAt { get; set; }
    [JsonPropertyName("expires_at")] public long ExpiresAt { get; set; }
    [JsonPropertyName("revoked_at")] public long? RevokedAt { get; set; }

    public string StatusDisplay => RevokedAt.HasValue ? "Revoked" : "Active";
    public string CreatedDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public sealed class ApprovalRequestDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("workflow_type")] public string WorkflowType { get; set; } = "";
    [JsonPropertyName("entity_type")] public string EntityType { get; set; } = "";
    [JsonPropertyName("entity_id")] public string EntityId { get; set; } = "";
    [JsonPropertyName("amount_minor")] public long AmountMinor { get; set; }
    [JsonPropertyName("status")] public string Status { get; set; } = "";
    [JsonPropertyName("requested_by_username")] public string RequestedByUsername { get; set; } = "";
    [JsonPropertyName("reason")] public string Reason { get; set; } = "";
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string AmountDisplay => AccountingFormat.Money(AmountMinor);
    public string CreatedDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
}

public sealed class SecurityEventDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("actor_user_id")] public string? ActorUserId { get; set; }
    [JsonPropertyName("action")] public string Action { get; set; } = "";
    [JsonPropertyName("outcome")] public string Outcome { get; set; } = "";
    [JsonPropertyName("entity_type")] public string? EntityType { get; set; }
    [JsonPropertyName("entity_id")] public string? EntityId { get; set; }
    [JsonPropertyName("metadata_json")] public string? MetadataJson { get; set; }
    [JsonPropertyName("created_at")] public long CreatedAt { get; set; }

    public string TimeDisplay => DateTimeOffset.FromUnixTimeMilliseconds(CreatedAt).LocalDateTime.ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture);
}
