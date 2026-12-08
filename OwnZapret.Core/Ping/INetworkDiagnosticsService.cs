using OwnZapret.Core.Models;

namespace OwnZapret.Core.Ping;

public interface INetworkDiagnosticsService
{
    Task<IReadOnlyList<TargetDiagnosticResult>> RunAsync(
        IEnumerable<PingTarget> targets,
        IProgress<string>? progress = null,
        int tcpTimeoutMs = 850,
        int httpTimeoutMs = 3500,
        CancellationToken ct = default);
}
