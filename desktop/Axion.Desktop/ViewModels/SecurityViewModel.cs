using System.Collections.ObjectModel;
using Axion.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Checkbox-bound permission row for the RBAC permission editor.
/// </summary>
public sealed partial class SelectablePermissionItem : ObservableObject
{
    public string Id { get; init; } = "";
    public string Module { get; init; } = "";
    public string Description { get; init; } = "";

    [ObservableProperty] private bool _isGranted;
}

/// <summary>
/// ViewModel for Phase 7 Multi-User Identity, RBAC Roles/Permissions, Sessions,
/// Approval Workflows, and Append-Only Security Audit Events.
/// </summary>
public sealed partial class SecurityViewModel : ObservableObject
{
    private readonly SecurityService _service;

    public ObservableCollection<SecurityUserDto> Users { get; } = [];
    public ObservableCollection<SecurityRoleDto> Roles { get; } = [];
    public ObservableCollection<PermissionCatalogDto> Permissions { get; } = [];
    public ObservableCollection<SelectablePermissionItem> EditablePermissions { get; } = [];
    public ObservableCollection<ApprovalRequestDto> Approvals { get; } = [];
    public ObservableCollection<SessionSummaryDto> Sessions { get; } = [];
    public ObservableCollection<SecurityEventDto> AuditEvents { get; } = [];

    public string[] RoleCodes { get; } =
    [
        "OWNER", "ADMINISTRATOR", "MANAGER", "ACCOUNTANT",
        "INVENTORY_MANAGER", "PROCUREMENT_OFFICER", "SALES_EXECUTIVE", "CASHIER"
    ];

    [ObservableProperty] private bool _needsOwnerSetup;
    [ObservableProperty] private bool _isAuthenticated;
    [ObservableProperty] private string _activeSessionToken = "";
    [ObservableProperty] private string _activeSessionId = "";
    [ObservableProperty] private string _activeUserDisplay = "Not signed in";
    [ObservableProperty] private string _statusMessage = "Sign in or complete initial owner setup.";

    // Auth / setup fields (passwords are NEVER logged or persisted)
    [ObservableProperty] private string _authUsername = "";
    [ObservableProperty] private string _ownerDisplayName = "";
    [ObservableProperty] private string _ownerEmail = "";

    // Create user form
    [ObservableProperty] private string _newUsername = "";
    [ObservableProperty] private string _newDisplayName = "";
    [ObservableProperty] private string _newEmail = "";
    [ObservableProperty] private string _newUserRoleCode = "CASHIER";

    // Role & permission editor
    [ObservableProperty] private SecurityRoleDto? _selectedRole;
    [ObservableProperty] private string _newRoleCode = "";
    [ObservableProperty] private string _newRoleDisplayName = "";
    [ObservableProperty] private string _newRoleDescription = "";

    public SecurityViewModel(SecurityService service)
    {
        _service = service;
        _ = InitializeAsync();
    }

    [RelayCommand]
    private async Task InitializeAsync()
    {
        var hasUserRes = await _service.HasAnyUserAsync();
        if (hasUserRes.IsSuccess)
        {
            NeedsOwnerSetup = !hasUserRes.Data;
            StatusMessage = NeedsOwnerSetup
                ? "First-run setup: create the initial Owner account (no default password exists)."
                : "Ready. Sign in with your username and password.";
        }

        var permsRes = await _service.ListPermissionsAsync();
        if (permsRes.IsSuccess && permsRes.Data is { } permList)
        {
            Permissions.Clear();
            EditablePermissions.Clear();
            foreach (var p in permList)
            {
                Permissions.Add(p);
                EditablePermissions.Add(new SelectablePermissionItem
                {
                    Id = p.Id,
                    Module = p.Module,
                    Description = p.Description,
                    IsGranted = false
                });
            }
        }

        // Restore encrypted Windows DPAPI session if still valid in Rust.
        if (!NeedsOwnerSetup && DpapiSessionStore.Load() is { } stored)
        {
            var check = await _service.ValidateSessionAsync(stored.Token);
            if (check.IsSuccess)
            {
                ActiveSessionToken = stored.Token;
                ActiveSessionId = stored.SessionId;
                _service.SetActiveSessionToken(stored.Token);
                IsAuthenticated = true;
                ActiveUserDisplay = "Restored Session (DPAPI)";
                StatusMessage = "Previous encrypted session restored.";
                await RefreshProtectedDataAsync();
            }
            else
            {
                DpapiSessionStore.Clear();
            }
        }
    }

    public async Task SetupOwnerAsync(string password)
    {
        if (string.IsNullOrWhiteSpace(AuthUsername) || string.IsNullOrWhiteSpace(OwnerDisplayName))
        {
            StatusMessage = "Username and display name are required.";
            return;
        }
        var res = await _service.SetupInitialOwnerAsync(
            AuthUsername.Trim(),
            OwnerDisplayName.Trim(),
            string.IsNullOrWhiteSpace(OwnerEmail) ? null : OwnerEmail.Trim(),
            password);
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Owner setup failed.";
            return;
        }
        NeedsOwnerSetup = false;
        StatusMessage = $"Owner '{res.Data?.Username}' created securely with Argon2id. Please sign in.";
    }

    public async Task SignInAsync(string password)
    {
        if (string.IsNullOrWhiteSpace(AuthUsername))
        {
            StatusMessage = "Enter your username.";
            return;
        }
        var res = await _service.AuthenticateAsync(AuthUsername.Trim(), password, Environment.MachineName);
        if (!res.IsSuccess || res.Data is not { } sess)
        {
            StatusMessage = res.Error?.Message ?? "Authentication failed.";
            return;
        }
        ActiveSessionToken = sess.Token;
        ActiveSessionId = sess.SessionId;
        _service.SetActiveSessionToken(sess.Token);
        DpapiSessionStore.Save(sess.SessionId, sess.Token);
        ActiveUserDisplay = $"{sess.User.DisplayName} ({sess.User.RolesDisplay})";
        IsAuthenticated = true;
        StatusMessage = $"Signed in as {sess.User.Username} (session encrypted with DPAPI).";
        await RefreshProtectedDataAsync();
    }

    [RelayCommand]
    private async Task SignOutAsync()
    {
        if (!IsAuthenticated)
        {
            return;
        }
        _ = await _service.LogoutAsync(ActiveSessionToken, ActiveSessionId);
        ActiveSessionToken = "";
        ActiveSessionId = "";
        _service.SetActiveSessionToken(null);
        DpapiSessionStore.Clear();
        ActiveUserDisplay = "Not signed in";
        IsAuthenticated = false;
        Users.Clear();
        Roles.Clear();
        Approvals.Clear();
        Sessions.Clear();
        AuditEvents.Clear();
        StatusMessage = "Signed out securely.";
    }

    [RelayCommand]
    private async Task RefreshProtectedDataAsync()
    {
        if (!IsAuthenticated)
        {
            StatusMessage = "Sign in to load protected security data.";
            return;
        }

        var usersRes = await _service.ListUsersAsync(ActiveSessionToken);
        Users.Clear();
        if (usersRes.IsSuccess && usersRes.Data is { } ul)
        {
            foreach (var u in ul) { Users.Add(u); }
        }

        var rolesRes = await _service.ListRolesAsync(ActiveSessionToken);
        Roles.Clear();
        if (rolesRes.IsSuccess && rolesRes.Data is { } rl)
        {
            foreach (var r in rl) { Roles.Add(r); }
        }

        var apprRes = await _service.ListApprovalsAsync(ActiveSessionToken);
        Approvals.Clear();
        if (apprRes.IsSuccess && apprRes.Data is { } al)
        {
            foreach (var a in al) { Approvals.Add(a); }
        }

        var sessRes = await _service.ListSessionsAsync(ActiveSessionToken);
        Sessions.Clear();
        if (sessRes.IsSuccess && sessRes.Data is { } sl)
        {
            foreach (var s in sl) { Sessions.Add(s); }
        }

        var evtRes = await _service.ListSecurityEventsAsync(ActiveSessionToken);
        AuditEvents.Clear();
        if (evtRes.IsSuccess && evtRes.Data is { } el)
        {
            foreach (var e in el) { AuditEvents.Add(e); }
        }

        StatusMessage = $"Security views refreshed at {DateTime.Now:HH:mm:ss}.";
    }

    public async Task CreateUserWithPasswordAsync(string password)
    {
        if (!IsAuthenticated)
        {
            StatusMessage = "Sign in as Owner or Administrator to create users.";
            return;
        }
        var res = await _service.CreateUserAsync(
            ActiveSessionToken,
            NewUsername.Trim(),
            NewDisplayName.Trim(),
            string.IsNullOrWhiteSpace(NewEmail) ? null : NewEmail.Trim(),
            null,
            password,
            NewUserRoleCode);
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to create user.";
            return;
        }
        NewUsername = "";
        NewDisplayName = "";
        NewEmail = "";
        StatusMessage = $"Created user '{res.Data?.Username}'.";
        await RefreshProtectedDataAsync();
    }

    [RelayCommand]
    private async Task ToggleUserActiveAsync(SecurityUserDto? user)
    {
        if (user is null || !IsAuthenticated)
        {
            return;
        }
        var res = await _service.SetUserActiveAsync(ActiveSessionToken, user.Id, !user.IsActive);
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to update user status.";
            return;
        }
        await RefreshProtectedDataAsync();
    }

    [RelayCommand]
    private async Task ApproveRequestAsync(ApprovalRequestDto? request)
    {
        if (request is null || !IsAuthenticated)
        {
            return;
        }
        var res = await _service.DecideApprovalAsync(ActiveSessionToken, request.Id, true, "Approved via desktop");
        StatusMessage = res.IsSuccess ? $"Approved {request.EntityId}." : (res.Error?.Message ?? "Approval denied.");
        await RefreshProtectedDataAsync();
    }

    [RelayCommand]
    private async Task RejectRequestAsync(ApprovalRequestDto? request)
    {
        if (request is null || !IsAuthenticated)
        {
            return;
        }
        var res = await _service.DecideApprovalAsync(ActiveSessionToken, request.Id, false, "Rejected via desktop");
        StatusMessage = res.IsSuccess ? $"Rejected {request.EntityId}." : (res.Error?.Message ?? "Rejection denied.");
        await RefreshProtectedDataAsync();
    }

    [RelayCommand]
    private async Task RevokeSessionAsync(SessionSummaryDto? session)
    {
        if (session is null || !IsAuthenticated)
        {
            return;
        }
        var res = await _service.RevokeSessionAsync(ActiveSessionToken, session.Id, "admin_revoked");
        StatusMessage = res.IsSuccess ? "Session revoked." : (res.Error?.Message ?? "Revocation denied.");
        await RefreshProtectedDataAsync();
    }

    partial void OnSelectedRoleChanged(SecurityRoleDto? value)
    {
        var granted = value?.Permissions.ToHashSet(StringComparer.Ordinal) ?? [];
        foreach (var item in EditablePermissions)
        {
            item.IsGranted = granted.Contains(item.Id);
        }
    }

    [RelayCommand]
    private async Task SaveRolePermissionsAsync()
    {
        if (!IsAuthenticated || SelectedRole is null)
        {
            StatusMessage = "Sign in and select a role first.";
            return;
        }
        var selectedPerms = EditablePermissions.Where(p => p.IsGranted).Select(p => p.Id).ToList();
        var res = await _service.SetRolePermissionsAsync(ActiveSessionToken, SelectedRole.Id, selectedPerms);
        StatusMessage = res.IsSuccess
            ? $"Updated permissions for role '{SelectedRole.Code}' ({selectedPerms.Count} granted)."
            : (res.Error?.Message ?? "Failed to update role permissions.");
        await RefreshProtectedDataAsync();
    }

    [RelayCommand]
    private async Task CreateCustomRoleAsync()
    {
        if (!IsAuthenticated)
        {
            StatusMessage = "Sign in with roles.manage permission to create roles.";
            return;
        }
        if (string.IsNullOrWhiteSpace(NewRoleCode) || string.IsNullOrWhiteSpace(NewRoleDisplayName))
        {
            StatusMessage = "Role code and display name are required.";
            return;
        }
        var selectedPerms = EditablePermissions.Where(p => p.IsGranted).Select(p => p.Id).ToList();
        var res = await _service.CreateCustomRoleAsync(
            ActiveSessionToken,
            NewRoleCode.Trim(),
            NewRoleDisplayName.Trim(),
            string.IsNullOrWhiteSpace(NewRoleDescription) ? null : NewRoleDescription.Trim(),
            0,
            selectedPerms);
        if (!res.IsSuccess)
        {
            StatusMessage = res.Error?.Message ?? "Failed to create custom role.";
            return;
        }
        NewRoleCode = "";
        NewRoleDisplayName = "";
        NewRoleDescription = "";
        StatusMessage = $"Created custom role '{res.Data?.Code}'.";
        await RefreshProtectedDataAsync();
    }
}
