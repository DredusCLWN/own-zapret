using System.Runtime.InteropServices;

namespace OwnZapret.Core.Telegram;

public static class TgWsProxyReleaseClient
{
    public static readonly string[] WindowsEngineAssetNames =
    [
        "TgWsProxy_engine_windows.exe",
        "TgWsProxy_engine_windows_arm64.exe",
        "TgWsProxy_engine_windows_7_64bit.exe",
        "TgWsProxy_engine_windows_7_32bit.exe"
    ];

    public static string ResolveWindowsEngineAssetName() =>
        ResolveWindowsAssetName(WindowsEngineAssetNames);

    private static string ResolveWindowsAssetName(string[] names)
    {
        if (RuntimeInformation.ProcessArchitecture == Architecture.Arm64)
            return names[1];

        if (!Environment.Is64BitOperatingSystem)
            return names[3];

        var os = Environment.OSVersion.Version;
        return os.Major < 10 ? names[2] : names[0];
    }
}
