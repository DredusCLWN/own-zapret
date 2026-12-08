namespace OwnZapret.Core.Security;

public static class DownloadGuards
{
    private static readonly string[] AllowedHosts =
    [
        "github.com",
        "raw.githubusercontent.com",
        "objects.githubusercontent.com",
        "release-assets.githubusercontent.com",
        "api.github.com"
    ];

    public static void EnsureTrustedGitHubUrl(string url)
    {
        if (!Uri.TryCreate(url, UriKind.Absolute, out var uri))
            throw new InvalidOperationException("Некорректный URL загрузки.");

        if (!string.Equals(uri.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException("Загрузка разрешена только по HTTPS.");

        var host = uri.Host;
        if (!AllowedHosts.Any(allowed =>
                host.Equals(allowed, StringComparison.OrdinalIgnoreCase) ||
                host.EndsWith("." + allowed, StringComparison.OrdinalIgnoreCase)))
        {
            throw new InvalidOperationException($"Недоверенный хост загрузки: {host}");
        }
    }

    public static void EnsureMinimumSize(string filePath, long minimumBytes, string label)
    {
        var info = new FileInfo(filePath);
        if (!info.Exists || info.Length < minimumBytes)
        {
            throw new InvalidOperationException(
                $"Файл {label} повреждён или слишком мал ({info.Length} байт).");
        }
    }
}
