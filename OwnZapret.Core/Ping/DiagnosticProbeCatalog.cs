namespace OwnZapret.Core.Ping;

/// <summary>Дополнительные CDN/статические URL для проверки «догрузки» страницы.</summary>
public static class DiagnosticProbeCatalog
{
    public const int MinMainBodyBytes = 512;
    public const int MinAssetBodyBytes = 128;
    public const int MaxBodyReadBytes = 16_384;

    private static readonly Dictionary<string, string> AssetByHost = new(StringComparer.OrdinalIgnoreCase)
    {
        ["discord.com"] = "https://cdn.discordapp.com/",
        ["www.discord.com"] = "https://cdn.discordapp.com/",
        ["youtube.com"] = "https://i.ytimg.com/",
        ["www.youtube.com"] = "https://i.ytimg.com/",
        ["google.com"] = "https://fonts.googleapis.com/",
        ["www.google.com"] = "https://fonts.googleapis.com/",
        ["soundcloud.com"] = "https://i1.sndcdn.com/",
        ["www.soundcloud.com"] = "https://i1.sndcdn.com/",
        ["main.aboba-net.pages.dev"] = "https://main.aboba-net.pages.dev/favicon.ico",
    };

    public static string? TryGetAssetUrl(string host)
    {
        var normalized = host.Trim().TrimEnd('.');
        if (AssetByHost.TryGetValue(normalized, out var url))
            return url;

        if (normalized.StartsWith("www.", StringComparison.OrdinalIgnoreCase))
        {
            var bare = normalized[4..];
            if (AssetByHost.TryGetValue(bare, out url))
                return url;
        }

        return null;
    }
}
