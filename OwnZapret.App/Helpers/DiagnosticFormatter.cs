using OwnZapret.Core.Models;

namespace OwnZapret.App.Helpers;

public static class DiagnosticFormatter
{
    public static bool IsSidebarOk(TargetDiagnosticResult item)
    {
        var r = item.Reachability;
        return r.TcpSuccess
               || (r.HttpSuccess && !r.HttpTimedOut)
               || r.AssetSuccess;
    }

    public static int? GetSidebarLatencyMs(TargetDiagnosticResult item)
    {
        var r = item.Reachability;
        var samples = new List<int>(3);

        if (r.TcpSuccess && r.TcpLatencyMs is int tcp)
            samples.Add(tcp);
        if (r.AssetSuccess && r.AssetLatencyMs is int cdn)
            samples.Add(cdn);
        if (r.HttpSuccess && !r.HttpTimedOut && r.HttpLatencyMs is int http)
            samples.Add(http);

        return samples.Count > 0 ? samples.Min() : null;
    }

    public static string FormatSidebar(TargetDiagnosticResult item)
    {
        var ms = GetSidebarLatencyMs(item);
        return ms is int value ? $"{value} мс" : "—";
    }

    public static string FormatSummary(TargetDiagnosticResult item)
    {
        var r = item.Reachability;
        var dns = item.Dns;

        var http = r.HttpTimedOut ? "HTTP таймаут"
            : r.HttpSuccess && r.HttpBodyOk ? $"HTTP {r.HttpLatencyMs} мс"
            : r.HttpSuccess ? $"HTTP {r.HttpBodyBytes ?? 0} B"
            : "HTTP —";

        var cdn = !r.HasAssetProbe
            ? null
            : r.AssetTimedOut ? "CDN таймаут"
            : r.AssetSuccess ? $"CDN {r.AssetLatencyMs} мс"
            : "CDN —";

        var dnsText = dns.SuspectedPoisoning
            ? "DNS ⚠"
            : !dns.Resolved
                ? "DNS —"
                : dns.Match
                    ? "DNS ✓"
                    : "DNS ≠";

        return cdn is null ? $"{http} · {dnsText}" : $"{http} · {cdn} · {dnsText}";
    }
}
