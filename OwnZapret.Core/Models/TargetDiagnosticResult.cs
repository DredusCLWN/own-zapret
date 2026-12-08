namespace OwnZapret.Core.Models;

public sealed class TargetDiagnosticResult
{
    public required PingTarget Target { get; init; }

    public required ReachabilityResult Reachability { get; init; }

    public required DnsCheckResult Dns { get; init; }

    public bool HasAssetProbe => Reachability.HasAssetProbe;

    public bool IsHealthy =>
        Reachability.IsLoadOk
        && Dns.IsHealthy;
}
