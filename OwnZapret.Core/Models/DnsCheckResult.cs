using System.Net;

namespace OwnZapret.Core.Models;

public sealed class DnsCheckResult
{
    public required string Host { get; init; }

    public IReadOnlyList<string> SystemAddresses { get; init; } = [];

    public IReadOnlyList<string> DohAddresses { get; init; } = [];

    public string? Error { get; init; }

    public bool SystemResolved => SystemAddresses.Count > 0;

    public bool DohResolved => DohAddresses.Count > 0;

    public bool Resolved => SystemResolved || DohResolved;

    public bool Match { get; init; }

    public bool SuspectedPoisoning =>
        SystemResolved && DohResolved && !Match;

    public bool IsHealthy => Resolved && !SuspectedPoisoning;
}
