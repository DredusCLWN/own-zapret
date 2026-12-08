namespace OwnZapret.Core.Update;

public interface IUpdateService
{
    bool IsFlowsealBootstrapRequired { get; }

    Task CheckAndApplyAllUpdatesAsync(CancellationToken ct = default);

    Task<bool> UpdateFlowsealAsync(CancellationToken ct = default);

    Task<AppUpdateInfo?> CheckAppUpdateAsync(CancellationToken ct = default);

    Task<string?> DownloadAppUpdateAsync(AppUpdateInfo info, CancellationToken ct = default);
}
