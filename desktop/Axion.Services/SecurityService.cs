namespace Axion.Services;

/// <summary>
/// Async application service for Phase 7 Multi-User Identity, RBAC, Sessions,
/// Approval Workflows, and Append-Only Security Audit Events.
/// Never stores plaintext tokens to disk; authorization is enforced strictly in Rust.
/// </summary>
public sealed class SecurityService
{
    private readonly CatalogService _session;

    public SecurityService(CatalogService session)
    {
        _session = session;
    }

    public void SetActiveSessionToken(string? token) => _session.ActiveSessionToken = token;

    public Task<CoreResult<bool>> HasAnyUserAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new { op = "has_any_user" }, ct);

    public Task<CoreResult<SecurityUserDto>> SetupInitialOwnerAsync(
        string username,
        string displayName,
        string? email,
        string password,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SecurityUserDto>(new
        {
            op = "setup_initial_owner",
            username,
            display_name = displayName,
            email,
            password
        }, ct);

    public Task<CoreResult<LoginSessionDto>> AuthenticateAsync(
        string username,
        string password,
        string deviceLabel,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<LoginSessionDto>(new
        {
            op = "authenticate_user",
            username,
            password,
            device_label = deviceLabel
        }, ct);

    public Task<CoreResult<bool>> LogoutAsync(string sessionToken, string sessionId, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "logout_session",
            session_token = sessionToken,
            session_id = sessionId
        }, ct);

    public Task<CoreResult<bool>> ChangePasswordAsync(
        string sessionToken,
        string currentPassword,
        string newPassword,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "change_password",
            session_token = sessionToken,
            current_password = currentPassword,
            new_password = newPassword
        }, ct);

    public Task<CoreResult<List<SecurityUserDto>>> ListUsersAsync(string sessionToken, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SecurityUserDto>>(new { op = "list_users", session_token = sessionToken }, ct);

    public Task<CoreResult<SecurityUserDto>> CreateUserAsync(
        string sessionToken,
        string username,
        string displayName,
        string? email,
        string? phone,
        string password,
        string roleCode,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SecurityUserDto>(new
        {
            op = "create_user",
            session_token = sessionToken,
            username,
            display_name = displayName,
            email,
            phone,
            password,
            role_code = roleCode
        }, ct);

    public Task<CoreResult<bool>> SetUserActiveAsync(
        string sessionToken,
        string userId,
        bool isActive,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "set_user_active",
            session_token = sessionToken,
            user_id = userId,
            is_active = isActive
        }, ct);

    public Task<CoreResult<List<SecurityRoleDto>>> ListRolesAsync(string sessionToken, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SecurityRoleDto>>(new { op = "list_roles", session_token = sessionToken }, ct);

    public Task<CoreResult<List<PermissionCatalogDto>>> ListPermissionsAsync(CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<PermissionCatalogDto>>(new { op = "list_permissions" }, ct);

    public Task<CoreResult<SecurityRoleDto>> CreateCustomRoleAsync(
        string sessionToken,
        string code,
        string displayName,
        string? description,
        long approvalLimitMinor,
        List<string> permissions,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<SecurityRoleDto>(new
        {
            op = "create_custom_role",
            session_token = sessionToken,
            code,
            display_name = displayName,
            description,
            approval_limit_minor = approvalLimitMinor,
            permissions
        }, ct);

    public Task<CoreResult<bool>> SetRolePermissionsAsync(
        string sessionToken,
        string roleId,
        List<string> permissions,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "set_role_permissions",
            session_token = sessionToken,
            role_id = roleId,
            permissions
        }, ct);

    public Task<CoreResult<bool>> AssignRoleToUserAsync(
        string sessionToken,
        string userId,
        string roleId,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "assign_role_to_user",
            session_token = sessionToken,
            user_id = userId,
            role_id = roleId
        }, ct);

    public Task<CoreResult<System.Text.Json.JsonElement>> ValidateSessionAsync(string sessionToken, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<System.Text.Json.JsonElement>(new
        {
            op = "validate_session",
            session_token = sessionToken
        }, ct);

    public Task<CoreResult<List<ApprovalRequestDto>>> ListApprovalsAsync(string sessionToken, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<ApprovalRequestDto>>(new { op = "list_approval_requests", session_token = sessionToken }, ct);

    public Task<CoreResult<bool>> DecideApprovalAsync(
        string sessionToken,
        string requestId,
        bool approve,
        string? notes,
        CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "decide_approval_request",
            session_token = sessionToken,
            request_id = requestId,
            approve,
            notes
        }, ct);

    public Task<CoreResult<List<SessionSummaryDto>>> ListSessionsAsync(string sessionToken, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SessionSummaryDto>>(new { op = "list_sessions", session_token = sessionToken }, ct);

    public Task<CoreResult<bool>> RevokeSessionAsync(string sessionToken, string sessionId, string reason, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<bool>(new
        {
            op = "revoke_session",
            session_token = sessionToken,
            session_id = sessionId,
            reason
        }, ct);

    public Task<CoreResult<List<SecurityEventDto>>> ListSecurityEventsAsync(string sessionToken, CancellationToken ct = default) =>
        _session.ExecuteCommandAsync<List<SecurityEventDto>>(new { op = "list_security_events", session_token = sessionToken }, ct);
}
