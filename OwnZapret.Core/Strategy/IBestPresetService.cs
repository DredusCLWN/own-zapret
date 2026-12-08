namespace OwnZapret.Core.Strategy;

public interface IBestPresetService
{
    Task<BestPresetResult> FindBestAsync(
        IProgress<BestPresetProgress>? progress = null,
        CancellationToken ct = default);
}
