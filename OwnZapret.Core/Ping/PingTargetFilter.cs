using OwnZapret.Core.Models;

namespace OwnZapret.Core.Ping;

public static class PingTargetFilter
{
    public static bool IsTelegram(PingTarget target) =>
        target.Name.Equals("Telegram", StringComparison.OrdinalIgnoreCase) ||
        target.Host.Contains("telegram", StringComparison.OrdinalIgnoreCase);

    public static List<PingTarget> WithoutTelegram(IEnumerable<PingTarget> targets) =>
        targets.Where(t => !IsTelegram(t)).ToList();
}
