using Axion.Interop;

namespace Axion.Services;

/// <summary>
/// Provides runtime metadata and diagnostics for the embedded Rust core engine.
/// </summary>
public static class CoreRuntimeInfo
{
    /// <summary>
    /// Queries the active C ABI version exposed by <c>axion_core.dll</c>.
    /// </summary>
    public static uint GetNativeAbiVersion() => CoreNativeBridge.GetAbiVersion();

    /// <summary>
    /// Performs a safe availability and ABI compatibility check against <c>axion_core.dll</c>.
    /// </summary>
    public static CoreRuntimeStatus CheckRuntime() => CoreNativeBridge.CheckRuntime();
}
