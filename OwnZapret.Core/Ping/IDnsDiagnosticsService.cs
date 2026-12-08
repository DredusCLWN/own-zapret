using OwnZapret.Core.Models;



namespace OwnZapret.Core.Ping;



public interface IDnsDiagnosticsService

{

    Task<DnsCheckResult> CheckAsync(

        string host,

        int timeoutMs = 3500,

        CancellationToken ct = default);

}


