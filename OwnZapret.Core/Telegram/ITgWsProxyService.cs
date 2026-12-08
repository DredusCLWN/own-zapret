namespace OwnZapret.Core.Telegram;

public interface ITgWsProxyService
{
    event Action<TgWsProxyState>? StateChanged;

    TgWsProxyState State { get; }

    string? LastError { get; }

    bool IsInstalled { get; }

    Task EnsureInstalledAsync(CancellationToken ct = default);

    Task StartAsync(CancellationToken ct = default);

    Task StopAsync(CancellationToken ct = default);

    string? BuildTelegramProxyUrl();

    Task OpenInTelegramAsync();
}
