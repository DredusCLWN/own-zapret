namespace OwnZapret.Core.Models;

public sealed class ReachabilityResult
{
    public required string Name { get; init; }

    public required string Host { get; init; }

    public bool TcpSuccess { get; init; }

    public int? TcpLatencyMs { get; init; }

    public bool HttpSuccess { get; init; }

    public int? HttpLatencyMs { get; init; }

    public int? HttpStatusCode { get; init; }

    public string? Error { get; init; }

    public bool TcpTimedOut { get; init; }

    public bool HttpTimedOut { get; init; }

    public int? HttpBodyBytes { get; init; }

    public bool HttpBodyOk { get; init; }

    public string? AssetUrl { get; init; }

    public bool HasAssetProbe => !string.IsNullOrWhiteSpace(AssetUrl);

    public bool AssetSuccess { get; init; }

    public int? AssetLatencyMs { get; init; }

    public int? AssetBodyBytes { get; init; }

    public bool AssetTimedOut { get; init; }

    public bool HasTimeout => TcpTimedOut || HttpTimedOut || AssetTimedOut;

    /// <summary>Для ранжирования пресетов: HTTP-ответ без таймаута.</summary>
    public bool IsBenchmarkOk => HttpSuccess && !HttpTimedOut;

    /// <summary>Полная проверка загрузки: HTTP + достаточный объём тела (+ CDN при наличии).</summary>
    public bool IsLoadOk =>
        IsBenchmarkOk
        && HttpBodyOk
        && (!HasAssetProbe || AssetSuccess);
}
