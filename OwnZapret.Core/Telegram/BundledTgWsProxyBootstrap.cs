namespace OwnZapret.Core.Telegram;

public static class BundledTgWsProxyBootstrap
{
    public static string? FindBundledEngineExe() => FindBundledExe(TgWsProxyReleaseClient.WindowsEngineAssetNames);

    public static bool TryInstallEngine(string destinationExePath) =>
        TryInstallFromBundled(FindBundledEngineExe(), destinationExePath);

    private static string? FindBundledExe(IReadOnlyList<string> names)
    {
        foreach (var root in GetCandidateRoots())
        {
            foreach (var name in names)
            {
                var path = Path.Combine(root, name);
                if (File.Exists(path))
                    return path;
            }
        }

        return null;
    }

    private static bool TryInstallFromBundled(string? bundled, string destinationExePath)
    {
        if (bundled is null)
            return false;

        var dir = Path.GetDirectoryName(destinationExePath);
        if (string.IsNullOrEmpty(dir))
            return false;

        Directory.CreateDirectory(dir);
        File.Copy(bundled, destinationExePath, overwrite: true);
        return File.Exists(destinationExePath);
    }

    private static IEnumerable<string> GetCandidateRoots()
    {
        var baseDir = AppContext.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

        yield return Path.Combine(baseDir, "bundled", "tg-ws-proxy");
        yield return Path.Combine(baseDir, "tg-ws-proxy");
        yield return Path.GetFullPath(Path.Combine(baseDir, "..", "bundled", "tg-ws-proxy"));
    }
}
