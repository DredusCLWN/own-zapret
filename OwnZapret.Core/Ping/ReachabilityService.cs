using System.Diagnostics;

using System.Net;

using System.Net.Http;

using System.Net.Http.Headers;

using System.Net.Sockets;

using OwnZapret.Core.Models;



namespace OwnZapret.Core.Ping;



public sealed class ReachabilityService : IReachabilityService

{

    private static readonly ProductInfoHeaderValue UserAgent = new("OwnZapret", "1.0");



    public async Task<IReadOnlyList<ReachabilityResult>> CheckAllAsync(

        IEnumerable<PingTarget> targets,

        int tcpTimeoutMs = 850,

        int httpTimeoutMs = 3500,

        CancellationToken ct = default)

    {

        var tasks = targets.Select(t => CheckOneCoreAsync(t, tcpTimeoutMs, httpTimeoutMs, ct));

        return await Task.WhenAll(tasks).ConfigureAwait(false);

    }

    public Task<ReachabilityResult> CheckOneAsync(
        PingTarget target,
        int tcpTimeoutMs = 850,
        int httpTimeoutMs = 3500,
        CancellationToken ct = default) =>
        CheckOneCoreAsync(target, tcpTimeoutMs, httpTimeoutMs, ct);

    private static async Task<ReachabilityResult> CheckOneCoreAsync(

        PingTarget target,

        int tcpTimeoutMs,

        int httpTimeoutMs,

        CancellationToken ct)

    {

        var assetUrl = DiagnosticProbeCatalog.TryGetAssetUrl(target.Host);



        var tcpTask = ProbeTcpAsync(target, tcpTimeoutMs, ct);

        var httpTask = FetchUrlAsync(

            BuildTargetUrl(target),

            httpTimeoutMs,

            DiagnosticProbeCatalog.MinMainBodyBytes,

            ct);

        var assetTask = string.IsNullOrWhiteSpace(assetUrl)

            ? Task.FromResult<(bool Ok, int? Ms, int? Bytes, string? Error, bool TimedOut)>((false, null, null, null, false))

            : FetchAssetAsync(assetUrl, httpTimeoutMs, ct);



        await Task.WhenAll(tcpTask, httpTask, assetTask).ConfigureAwait(false);



        var (tcpOk, tcpMs, tcpError) = await tcpTask.ConfigureAwait(false);

        var (httpHeaderOk, httpMs, status, httpError, httpBytes, httpBodyOk) = await httpTask.ConfigureAwait(false);

        var (assetOk, assetMs, assetBytes, assetError, assetTimedOut) = await assetTask.ConfigureAwait(false);



        return new ReachabilityResult

        {

            Name = target.Name,

            Host = target.Host,

            TcpSuccess = tcpOk,

            TcpLatencyMs = tcpMs,

            HttpSuccess = httpHeaderOk,

            HttpLatencyMs = httpMs,

            HttpStatusCode = status,

            HttpBodyBytes = httpBytes,

            HttpBodyOk = httpBodyOk,

            AssetUrl = assetUrl,

            AssetSuccess = assetOk,

            AssetLatencyMs = assetMs,

            AssetBodyBytes = assetBytes,

            AssetTimedOut = assetTimedOut,

            Error = httpError ?? assetError ?? tcpError,

            TcpTimedOut = !tcpOk && IsTimeoutMessage(tcpError),

            HttpTimedOut = !httpHeaderOk && IsTimeoutMessage(httpError)

        };

    }



    private static bool IsTimeoutMessage(string? error)

    {

        if (string.IsNullOrWhiteSpace(error))

            return false;



        return error.Contains("timed out", StringComparison.OrdinalIgnoreCase)

               || error.Contains("timeout", StringComparison.OrdinalIgnoreCase)

               || error.Contains("Превышено время", StringComparison.OrdinalIgnoreCase)

               || error.Contains("canceled", StringComparison.OrdinalIgnoreCase)

               || error.Contains("cancelled", StringComparison.OrdinalIgnoreCase)

               || error.Contains("отменена", StringComparison.OrdinalIgnoreCase);

    }



    private static async Task<(bool Ok, int? Ms, string? Error)> ProbeTcpAsync(

        PingTarget target,

        int timeoutMs,

        CancellationToken ct)

    {

        var sw = Stopwatch.StartNew();

        try

        {

            using var client = new TcpClient();

            using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);

            cts.CancelAfter(timeoutMs);

            await client.ConnectAsync(target.Host, target.Port, cts.Token).ConfigureAwait(false);

            sw.Stop();

            return (true, (int)sw.ElapsedMilliseconds, null);

        }

        catch (Exception ex)

        {

            sw.Stop();

            return (false, null, ex.Message);

        }

    }



    private static string BuildTargetUrl(PingTarget target)

    {

        var scheme = target.Port is 80 or 8080 ? "http" : "https";

        var authority = target.Port is 443 or 80

            ? target.Host

            : $"{target.Host}:{target.Port}";

        return $"{scheme}://{authority}/";

    }



    private static async Task<(bool HeaderOk, int? Ms, int? Status, string? Error, int? BodyBytes, bool BodyOk)>

        FetchUrlAsync(string url, int timeoutMs, int minBodyBytes, CancellationToken ct)

    {

        var sw = Stopwatch.StartNew();

        try

        {

            using var handler = new SocketsHttpHandler

            {

                ConnectTimeout = TimeSpan.FromMilliseconds(timeoutMs),

                AutomaticDecompression = DecompressionMethods.All

            };

            using var client = new HttpClient(handler)

            {

                Timeout = TimeSpan.FromMilliseconds(timeoutMs)

            };

            client.DefaultRequestHeaders.UserAgent.Add(UserAgent);



            using var request = new HttpRequestMessage(HttpMethod.Get, url);

            using var response = await client.SendAsync(

                request,

                HttpCompletionOption.ResponseHeadersRead,

                ct).ConfigureAwait(false);



            var code = (int)response.StatusCode;

            var bodyBytes = await ReadBodyBytesAsync(

                    response,

                    DiagnosticProbeCatalog.MaxBodyReadBytes,

                    ct)

                .ConfigureAwait(false);



            sw.Stop();

            var headerOk = code is >= 200 and < 400;

            var bodyOk = headerOk && (code is >= 300 and < 400 || bodyBytes >= minBodyBytes);

            return (headerOk, (int)sw.ElapsedMilliseconds, code,

                headerOk ? null : $"HTTP {code}",

                bodyBytes, bodyOk);

        }

        catch (Exception ex)

        {

            sw.Stop();

            return (false, null, null, ex.Message, null, false);

        }

    }



    private static async Task<(bool Ok, int? Ms, int? Bytes, string? Error, bool TimedOut)> FetchAssetAsync(

        string url,

        int timeoutMs,

        CancellationToken ct)

    {

        var (headerOk, ms, status, error, bytes, bodyOk) = await FetchUrlAsync(

                url,

                timeoutMs,

                DiagnosticProbeCatalog.MinAssetBodyBytes,

                ct)

            .ConfigureAwait(false);



        var success = bodyOk || (headerOk && status is >= 200 and < 500 && bytes > 0);

        return (success, ms, bytes, error, !success && IsTimeoutMessage(error));

    }



    private static async Task<int> ReadBodyBytesAsync(

        HttpResponseMessage response,

        int maxBytes,

        CancellationToken ct)

    {

        await using var stream = await response.Content.ReadAsStreamAsync(ct).ConfigureAwait(false);

        var buffer = new byte[Math.Min(4096, maxBytes)];

        var total = 0;



        while (total < maxBytes)

        {

            var read = await stream.ReadAsync(buffer.AsMemory(0, buffer.Length), ct).ConfigureAwait(false);

            if (read == 0)

                break;



            total += read;

        }



        return total;

    }

}


