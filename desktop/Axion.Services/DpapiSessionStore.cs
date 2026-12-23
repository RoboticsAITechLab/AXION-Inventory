using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace Axion.Services;

/// <summary>
/// Persists the active session token &amp; session ID locally encrypted with Windows DPAPI
/// (<c>crypt32.dll</c>, scoped to <c>CurrentUser</c>). Never writes plaintext tokens to disk.
/// </summary>
public static class DpapiSessionStore
{
    private sealed record StoredSession(string SessionId, string Token);

    private static string SessionFilePath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "AXION",
        "security",
        "session.dpapi");

    public static void Save(string sessionId, string token)
    {
        if (string.IsNullOrWhiteSpace(sessionId) || string.IsNullOrWhiteSpace(token))
        {
            Clear();
            return;
        }
        var json = JsonSerializer.Serialize(new StoredSession(sessionId, token));
        var plaintext = Encoding.UTF8.GetBytes(json);
        var encrypted = ProtectBytes(plaintext);
        var dir = Path.GetDirectoryName(SessionFilePath);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }
        File.WriteAllBytes(SessionFilePath, encrypted);
    }

    public static (string SessionId, string Token)? Load()
    {
        try
        {
            if (!File.Exists(SessionFilePath))
            {
                return null;
            }
            var encrypted = File.ReadAllBytes(SessionFilePath);
            var plaintext = UnprotectBytes(encrypted);
            var json = Encoding.UTF8.GetString(plaintext);
            var parsed = JsonSerializer.Deserialize<StoredSession>(json);
            if (parsed is null || string.IsNullOrWhiteSpace(parsed.Token))
            {
                return null;
            }
            return (parsed.SessionId, parsed.Token);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException or InvalidOperationException)
        {
            return null;
        }
    }

    public static void Clear()
    {
        try
        {
            if (File.Exists(SessionFilePath))
            {
                File.Delete(SessionFilePath);
            }
        }
        catch (IOException)
        {
            // Ignore transient cleanup errors on logout.
        }
    }

    private const int CryptProtectUiForbidden = 0x1;

    [StructLayout(LayoutKind.Sequential)]
    private struct DataBlob
    {
        public int CbData;
        public nint PbData;
    }

    [DllImport("crypt32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CryptProtectData(
        ref DataBlob pDataIn,
        string? szDataDescr,
        nint pOptionalEntropy,
        nint pvReserved,
        nint pPromptStruct,
        int dwFlags,
        out DataBlob pDataOut);

    [DllImport("crypt32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CryptUnprotectData(
        ref DataBlob pDataIn,
        nint ppszDataDescr,
        nint pOptionalEntropy,
        nint pvReserved,
        nint pPromptStruct,
        int dwFlags,
        out DataBlob pDataOut);

    [DllImport("kernel32.dll")]
    private static extern nint LocalFree(nint hMem);

    private static byte[] ProtectBytes(byte[] data)
    {
        var handle = GCHandle.Alloc(data, GCHandleType.Pinned);
        try
        {
            var input = new DataBlob { CbData = data.Length, PbData = handle.AddrOfPinnedObject() };
            if (!CryptProtectData(ref input, "AXION Session", nint.Zero, nint.Zero, nint.Zero, CryptProtectUiForbidden, out var output))
            {
                throw new InvalidOperationException($"DPAPI CryptProtectData failed (Win32 error {Marshal.GetLastWin32Error()}).");
            }
            try
            {
                var result = new byte[output.CbData];
                Marshal.Copy(output.PbData, result, 0, output.CbData);
                return result;
            }
            finally
            {
                _ = LocalFree(output.PbData);
            }
        }
        finally
        {
            handle.Free();
        }
    }

    private static byte[] UnprotectBytes(byte[] data)
    {
        var handle = GCHandle.Alloc(data, GCHandleType.Pinned);
        try
        {
            var input = new DataBlob { CbData = data.Length, PbData = handle.AddrOfPinnedObject() };
            if (!CryptUnprotectData(ref input, nint.Zero, nint.Zero, nint.Zero, nint.Zero, CryptProtectUiForbidden, out var output))
            {
                throw new InvalidOperationException($"DPAPI CryptUnprotectData failed (Win32 error {Marshal.GetLastWin32Error()}).");
            }
            try
            {
                var result = new byte[output.CbData];
                Marshal.Copy(output.PbData, result, 0, output.CbData);
                return result;
            }
            finally
            {
                _ = LocalFree(output.PbData);
            }
        }
        finally
        {
            handle.Free();
        }
    }
}
