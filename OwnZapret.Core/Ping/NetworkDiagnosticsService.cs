using OwnZapret.Core.Models;

namespace OwnZapret.Core.Ping;

public sealed class NetworkDiagnosticsService : INetworkDiagnosticsService
{
    private const int MaxDiagnosticTargets = 8;

    private readonly IReachabilityService _reachabilityService;
    private readonly IDnsDiagnosticsService _dnsDiagnosticsService;

    public NetworkDiagnosticsService(
        IReachabilityService reachabilityService,
        IDnsDiagnosticsService dnsDiagnosticsService)
    {
        _reachabilityService = reachabilityService;
        _dnsDiagnosticsService = dnsDiagnosticsService;
    }

    public async Task<IReadOnlyList<TargetDiagnosticResult>> RunAsync(
        IEnumerable<PingTarget> targets,
        IProgress<string>? progress = null,
        int tcpTimeoutMs = 850,
        int httpTimeoutMs = 3500,
        CancellationToken ct = default)
    {
        var targetList = targets.Take(MaxDiagnosticTargets).ToList();
        if (targetList.Count == 0)
            return [];

        var reachability = await _reachabilityService.CheckAllAsync(
                targetList,
                tcpTimeoutMs,
                httpTimeoutMs,
                ct)
            .ConfigureAwait(false);

        var dnsByHost = new Dictionary<string, DnsCheckResult>(StringComparer.OrdinalIgnoreCase);
        foreach (var host in targetList.Select(t => t.Host.Trim()).Distinct(StringComparer.OrdinalIgnoreCase))
        {
            ct.ThrowIfCancellationRequested();
            progress?.Report($"DNS: {host}");
            dnsByHost[host] = await _dnsDiagnosticsService
                .CheckAsync(host, httpTimeoutMs, ct)
                .ConfigureAwait(false);
        }

        var results = new List<TargetDiagnosticResult>(targetList.Count);
        for (var i = 0; i < targetList.Count; i++)
        {
            var target = targetList[i];
            var host = target.Host.Trim();
            results.Add(new TargetDiagnosticResult
            {
                Target = target,
                Reachability = reachability[i],
                Dns = dnsByHost[host]
            });
        }

        return results;
    }
}
