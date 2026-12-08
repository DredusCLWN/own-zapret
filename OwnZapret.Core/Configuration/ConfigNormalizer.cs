using OwnZapret.Core.Models;
using OwnZapret.Core.Ping;

namespace OwnZapret.Core.Configuration;

public static class ConfigNormalizer
{
    public static bool Apply(AppConfig config)
    {
        var before = config.PingTargets.Count;
        config.PingTargets = PingTargetFilter.WithoutTelegram(config.PingTargets);
        return config.PingTargets.Count != before;
    }
}
