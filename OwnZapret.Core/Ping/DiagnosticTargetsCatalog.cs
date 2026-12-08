using OwnZapret.Core.Models;

namespace OwnZapret.Core.Ping;

/// <summary>Расширенные цели как в flowseal/utils/targets.txt + пользовательские.</summary>
public static class DiagnosticTargetsCatalog
{
    public const int MaxTargets = 14;

    public const int MaxScreeningTargets = 8;

    private static readonly PingTarget[] Extended =
    [
        new() { Name = "Discord GW", Host = "gateway.discord.gg", Port = 443 },
        new() { Name = "Discord CDN", Host = "cdn.discordapp.com", Port = 443 },
        new() { Name = "Discord Upd", Host = "updates.discord.com", Port = 443 },
        new() { Name = "YouTube", Host = "www.youtube.com", Port = 443 },
        new() { Name = "YT CDN", Host = "i.ytimg.com", Port = 443 },
        new() { Name = "YT Video", Host = "redirector.googlevideo.com", Port = 443 },
        new() { Name = "Google", Host = "www.google.com", Port = 443 },
        new() { Name = "Gstatic", Host = "www.gstatic.com", Port = 443 },
        new() { Name = "Cloudflare", Host = "www.cloudflare.com", Port = 443 },
        new() { Name = "CF CDN", Host = "cdnjs.cloudflare.com", Port = 443 },
    ];

    /// <summary>Быстрый скрининг пресетов — только пользовательские цели.</summary>
    public static IReadOnlyList<PingTarget> ResolveScreening(IReadOnlyList<PingTarget> userTargets) =>
        userTargets.Take(MaxScreeningTargets).ToList();

    public static IReadOnlyList<PingTarget> Resolve(
        IReadOnlyList<PingTarget> userTargets,
        bool includeExtended)
    {
        if (!includeExtended)
            return userTargets.Take(MaxTargets).ToList();

        var merged = new List<PingTarget>(MaxTargets);
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        void Add(PingTarget target)
        {
            var host = target.Host.Trim();
            if (string.IsNullOrWhiteSpace(host) || !seen.Add(host))
                return;

            merged.Add(new PingTarget
            {
                Name = target.Name,
                Host = host,
                Port = target.Port is > 0 and <= 65535 ? target.Port : 443
            });
        }

        foreach (var target in userTargets)
            Add(target);

        foreach (var target in Extended)
        {
            if (merged.Count >= MaxTargets)
                break;
            Add(target);
        }

        return merged;
    }
}
