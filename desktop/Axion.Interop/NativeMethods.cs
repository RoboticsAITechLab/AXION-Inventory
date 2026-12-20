using System.Runtime.InteropServices;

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
}

/// <summary>
/// Public managed facade over the native <c>axion_core.dll</c> C ABI.
/// </summary>
public static class CoreNativeBridge
{
    /// <summary>
    /// Returns the version of the native <c>axion_core</c> C ABI contract.
    /// Returns <c>0</c> if an unexpected panic occurred inside Rust.
    /// </summary>
    public static uint GetAbiVersion() => NativeMethods.GetAbiVersion();
}
