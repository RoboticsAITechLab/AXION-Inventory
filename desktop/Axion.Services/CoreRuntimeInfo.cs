using Axion.Interop;

namespace Axion.Services;

/// <summary>
/// Provides runtime metadata about the embedded native core engine.
/// </summary>
public static class CoreRuntimeInfo
{
    /// <summary>
    /// Queries the active C ABI version exposed by <c>axion_core.dll</c>.
    /// </summary>
    public static uint GetNativeAbiVersion() => CoreNativeBridge.GetAbiVersion();
}
