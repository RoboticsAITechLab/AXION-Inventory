using System.Text.RegularExpressions;

namespace Axion.Automation.Mcp.Diagnostics;

/// <summary>
/// Redacts sensitive credentials, tokens, passwords, and secrets before writing
/// audit logs or returning diagnostic responses (Batch 7).
/// </summary>
public static partial class SecretRedactor
{
    [GeneratedRegex(@"(?i)(password|passwd|pwd|secret|token|api[_-]?key|authorization|bearer)\s*([:=])\s*([^\s,;""']+)", RegexOptions.Compiled)]
    private static partial Regex KeyValueSecretRegex();

    public static string? Redact(string? input)
    {
        if (string.IsNullOrEmpty(input)) { return input; }
        return KeyValueSecretRegex().Replace(input, "$1$2[REDACTED]");
    }
}
