using OwnZapret.Core.Models;

namespace OwnZapret.Core.Ping;

public interface IReachabilityService
{
    Task<IReadOnlyList<ReachabilityResult>> CheckAllAsync(
        IEnumerable<PingTarget> targets,
        int tcpTimeoutMs = 850,
        int httpTimeoutMs = 3500,
        CancellationToken ct = default);

    Task<ReachabilityResult> CheckOneAsync(
        PingTarget target,
        int tcpTimeoutMs = 850,
        int httpTimeoutMs = 3500,
        CancellationToken ct = default);
}
