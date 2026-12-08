using System.Net;
using System.Net.Http.Headers;
using System.Text.Json;
using OwnZapret.Core.Models;

namespace OwnZapret.Core.Ping;

public sealed class DnsDiagnosticsService : IDnsDiagnosticsService
{
    private static readonly ProductInfoHeaderValue UserAgent = new("OwnZapret", "1.0");

    public async Task<DnsCheckResult> CheckAsync(
        string host,
        int timeoutMs = 3500,
        CancellationToken ct = default)
    {
        var normalized = host.Trim().TrimEnd('.');

        var systemTask = ResolveSystemAsync(normalized, timeoutMs, ct);
        var dohTask = ResolveDohAsync(normalized, timeoutMs, ct);

        await Task.WhenAll(systemTask, dohTask).ConfigureAwait(false);

        var system = await systemTask.ConfigureAwait(false);
        var doh = await dohTask.ConfigureAwait(false);

        var systemIps = system.Addresses;
        var dohIps = doh.Addresses;
        var match = systemIps.Count > 0 && dohIps.Count > 0 && systemIps.SetEquals(dohIps);

        return new DnsCheckResult
        {
            Host = normalized,
            SystemAddresses = systemIps.OrderBy(a => a).ToList(),
            DohAddresses = dohIps.OrderBy(a => a).ToList(),
            Match = match,
            Error = system.Error ?? doh.Error
        };
    }

    private static async Task<(HashSet<string> Addresses, string? Error)> ResolveSystemAsync(
        string host,
        int timeoutMs,
        CancellationToken ct)
    {
        try
        {
            using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
            cts.CancelAfter(timeoutMs);

            var addresses = await Dns.GetHostAddressesAsync(host, cts.Token).ConfigureAwait(false);
            var ips = addresses
                .Where(a => a.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork)
                .Select(a => a.ToString())
                .ToHashSet(StringComparer.OrdinalIgnoreCase);

            if (ips.Count == 0 && addresses.Length > 0)
            {
                foreach (var address in addresses)
                    ips.Add(address.ToString());
            }

            return (ips, null);
        }
        catch (Exception ex)
        {
            return ([], ex.Message);
        }
    }

    private static async Task<(HashSet<string> Addresses, string? Error)> ResolveDohAsync(
        string host,
        int timeoutMs,
        CancellationToken ct)
    {
        try
        {
            using var handler = new SocketsHttpHandler
            {
                ConnectTimeout = TimeSpan.FromMilliseconds(timeoutMs)
            };
            using var client = new HttpClient(handler)
            {
                Timeout = TimeSpan.FromMilliseconds(timeoutMs)
            };
            client.DefaultRequestHeaders.UserAgent.Add(UserAgent);
            client.DefaultRequestHeaders.Accept.Add(new MediaTypeWithQualityHeaderValue("application/dns-json"));

            var url =
                $"https://dns.google/resolve?name={Uri.EscapeDataString(host)}&type=A";
            using var response = await client.GetAsync(url, ct).ConfigureAwait(false);
            response.EnsureSuccessStatusCode();

            await using var stream = await response.Content.ReadAsStreamAsync(ct).ConfigureAwait(false);
            using var doc = await JsonDocument.ParseAsync(stream, cancellationToken: ct).ConfigureAwait(false);

            var ips = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            if (doc.RootElement.TryGetProperty("Answer", out var answers))
            {
                foreach (var answer in answers.EnumerateArray())
                {
                    if (answer.TryGetProperty("data", out var data))
                    {
                        var value = data.GetString();
                        if (!string.IsNullOrWhiteSpace(value))
                            ips.Add(value);
                    }
                }
            }

            return (ips, null);
        }
        catch (Exception ex)
        {
            return ([], ex.Message);
        }
    }
}
