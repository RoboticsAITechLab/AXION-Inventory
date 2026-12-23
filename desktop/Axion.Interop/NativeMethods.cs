using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace Axion.Interop;

/// <summary>
/// Source-generated P/Invoke bindings for the native <c>axion_core.dll</c> C ABI.
/// </summary>
internal static partial class NativeMethods
{
    private const string LibraryName = "axion_core";

    [LibraryImport(LibraryName, EntryPoint = "axion_abi_version")]
    [UnmanagedCallConv(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    internal static partial uint GetAbiVersion();

    [LibraryImport(LibraryName, EntryPoint = "axion_engine_open")]
    [UnmanagedCallConv(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    internal static unsafe partial int EngineOpen(
        byte* dbPathPtr,
        nuint dbPathLen,
        out IntPtr outHandle);

    [LibraryImport(LibraryName, EntryPoint = "axion_engine_close")]
    [UnmanagedCallConv(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    internal static partial void EngineClose(IntPtr handle);

    [LibraryImport(LibraryName, EntryPoint = "axion_execute_json")]
    [UnmanagedCallConv(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    internal static unsafe partial int ExecuteJson(
        IntPtr handle,
        byte* reqPtr,
        nuint reqLen,
        out IntPtr outPtr,
        out nuint outLen);

    [LibraryImport(LibraryName, EntryPoint = "axion_buffer_free")]
    [UnmanagedCallConv(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
    internal static partial void BufferFree(IntPtr ptr, nuint len);
}

/// <summary>
/// Owns an opaque native <c>AxionEngineHandle</c> allocated by Rust.
/// </summary>
public sealed class AxionEngineHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    /// <summary>Creates an empty handle instance for P/Invoke marshaling.</summary>
    public AxionEngineHandle() : base(ownsHandle: true)
    {
    }

    internal static AxionEngineHandle Wrap(IntPtr raw)
    {
        var handle = new AxionEngineHandle();
        handle.SetHandle(raw);
        return handle;
    }

    /// <inheritdoc />
    protected override bool ReleaseHandle()
    {
        NativeMethods.EngineClose(handle);
        return true;
    }
}

/// <summary>
/// Structured diagnostic snapshot of the native Rust core runtime.
/// </summary>
public sealed record CoreRuntimeStatus(
    bool IsAvailable,
    bool IsCompatible,
    uint AbiVersion,
    uint ExpectedAbiVersion,
    string ProcessArchitecture,
    string DiagnosticMessage);

/// <summary>
/// Public managed facade over the native <c>axion_core.dll</c> C ABI.
/// </summary>
public static class CoreNativeBridge
{
    /// <summary>
    /// ABI version expected by this desktop build.
    /// </summary>
    public const uint ExpectedAbiVersion = 1;

    /// <summary>
    /// Queries the native <c>axion_core</c> C ABI version directly.
    /// </summary>
    public static uint GetAbiVersion() => NativeMethods.GetAbiVersion();

    /// <summary>
    /// Safely probes native DLL availability, architecture compatibility, and ABI version.
    /// </summary>
    public static CoreRuntimeStatus CheckRuntime()
    {
        var arch = RuntimeInformation.ProcessArchitecture.ToString();
        try
        {
            var abi = NativeMethods.GetAbiVersion();
            if (abi == 0)
            {
                return new CoreRuntimeStatus(true, false, 0, ExpectedAbiVersion, arch,
                    "Native core loaded, but reported an internal panic (ABI version 0).");
            }

            if (abi != ExpectedAbiVersion)
            {
                return new CoreRuntimeStatus(true, false, abi, ExpectedAbiVersion, arch,
                    $"ABI version mismatch: found v{abi}, expected v{ExpectedAbiVersion}.");
            }

            return new CoreRuntimeStatus(true, true, abi, ExpectedAbiVersion, arch,
                $"Connected to axion_core.dll (ABI v{abi}, {arch}).");
        }
        catch (DllNotFoundException)
        {
            return new CoreRuntimeStatus(false, false, 0, ExpectedAbiVersion, arch,
                "axion_core.dll was not found. Build core/ and place axion_core.dll beside Axion.Desktop.exe.");
        }
        catch (BadImageFormatException ex)
        {
            return new CoreRuntimeStatus(false, false, 0, ExpectedAbiVersion, arch,
                $"Architecture mismatch loading axion_core.dll ({arch}): {ex.Message}");
        }
        catch (EntryPointNotFoundException ex)
        {
            return new CoreRuntimeStatus(true, false, 0, ExpectedAbiVersion, arch,
                $"Required C ABI export missing in axion_core.dll: {ex.Message}");
        }
    }

    /// <summary>
    /// Opens the local SQLite database through Rust and returns an owning <see cref="AxionEngineHandle"/>.
    /// </summary>
    public static unsafe AxionEngineHandle OpenEngine(string dbPath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(dbPath);
        var pathBytes = Encoding.UTF8.GetBytes(dbPath);
        fixed (byte* ptr = pathBytes)
        {
            var rc = NativeMethods.EngineOpen(ptr, (nuint)pathBytes.Length, out var rawHandle);
            if (rc != 0 || rawHandle == IntPtr.Zero)
            {
                throw new InvalidOperationException($"Failed to open AXION native engine (status {rc}).");
            }
            return AxionEngineHandle.Wrap(rawHandle);
        }
    }

    /// <summary>
    /// Sends a UTF-8 JSON command to Rust and frees the returned native buffer deterministically.
    /// </summary>
    public static unsafe (int StatusCode, string ResponseJson) ExecuteJson(
        AxionEngineHandle handle,
        string requestJson)
    {
        ArgumentNullException.ThrowIfNull(handle);
        ArgumentNullException.ThrowIfNull(requestJson);

        var reqBytes = Encoding.UTF8.GetBytes(requestJson);
        IntPtr outPtr = IntPtr.Zero;
        nuint outLen = 0;

        try
        {
            int status;
            fixed (byte* reqPtr = reqBytes)
            {
                status = NativeMethods.ExecuteJson(
                    handle.DangerousGetHandle(),
                    reqPtr,
                    (nuint)reqBytes.Length,
                    out outPtr,
                    out outLen);
            }

            if (outPtr == IntPtr.Zero || outLen == 0)
            {
                return (status, string.Empty);
            }

            var managed = new byte[checked((int)outLen)];
            Marshal.Copy(outPtr, managed, 0, managed.Length);
            return (status, Encoding.UTF8.GetString(managed));
        }
        finally
        {
            if (outPtr != IntPtr.Zero)
            {
                NativeMethods.BufferFree(outPtr, outLen);
            }
        }
    }
}
