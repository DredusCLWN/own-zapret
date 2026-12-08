using System.Diagnostics;
using OwnZapret.Core.Configuration;
using OwnZapret.Core.Models;
using OwnZapret.Core.Paths;
using OwnZapret.Core.Process;
using OwnZapret.Core.Profiles;
using SysProcess = System.Diagnostics.Process;

namespace OwnZapret.Core.Update;

public sealed class UpdateService : IUpdateService
{
    private readonly AppPaths _paths;
    private readonly ConfigStore _configStore;
    private readonly FlowsealReleaseClient _flowsealClient;
    private readonly AppReleaseClient _appReleaseClient;
    private readonly FlowsealSettingsService _flowsealSettings;
    private readonly IZapretProcessService _processService;

    public UpdateService(
        AppPaths paths,
        ConfigStore configStore,
        FlowsealReleaseClient flowsealClient,
        AppReleaseClient appReleaseClient,
        FlowsealSettingsService flowsealSettings,
        IZapretProcessService processService)
    {
        _paths = paths;
        _configStore = configStore;
        _flowsealClient = flowsealClient;
        _appReleaseClient = appReleaseClient;
        _flowsealSettings = flowsealSettings;
        _processService = processService;
    }

    public bool IsFlowsealBootstrapRequired =>
        !File.Exists(Path.Combine(_paths.BinDir, "winws.exe"));

    public async Task CheckAndApplyAllUpdatesAsync(CancellationToken ct = default)
    {
        var config = await _configStore.LoadAsync().ConfigureAwait(false);
        if (_flowsealSettings.IsAutoUpdateCheckEnabled)
            await UpdateFlowsealAsync(ct).ConfigureAwait(false);

        await UpdateAppAsync(config, ct).ConfigureAwait(false);
    }

    public async Task<bool> UpdateFlowsealAsync(CancellationToken ct = default)
    {
        if (_processService.IsActive)
            return false;

        var config = await _configStore.LoadAsync().ConfigureAwait(false);
        var bootstrapRequired = IsFlowsealBootstrapRequired;

        if (bootstrapRequired && BundledFlowsealBootstrap.TryInstall(_paths))
        {
            config.LastFlowsealVersion ??= "bundled";
            await _configStore.SaveAsync(config).ConfigureAwait(false);
            return true;
        }

        string latestTag;
        try
        {
            latestTag = await _flowsealClient.GetLatestVersionTagAsync(ct).ConfigureAwait(false);
        }
        catch when (bootstrapRequired && BundledFlowsealBootstrap.TryInstall(_paths))
        {
            config.LastFlowsealVersion ??= "bundled";
            await _configStore.SaveAsync(config).ConfigureAwait(false);
            return true;
        }

        if (!bootstrapRequired &&
            string.Equals(config.LastFlowsealVersion, latestTag, StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }

        StopRunningWinws();

        try
        {
            var appliedVersion = await _flowsealClient
                .DownloadAndMergeAsync(_paths, config.UserGeneratedBats, ct)
                .ConfigureAwait(false);

            config.LastFlowsealVersion = appliedVersion;
            await _configStore.SaveAsync(config).ConfigureAwait(false);
            return true;
        }
        catch when (bootstrapRequired && BundledFlowsealBootstrap.TryInstall(_paths))
        {
            config.LastFlowsealVersion ??= "bundled";
            await _configStore.SaveAsync(config).ConfigureAwait(false);
            return true;
        }
    }

    public async Task<AppUpdateInfo?> CheckAppUpdateAsync(CancellationToken ct = default)
    {
        var config = await _configStore.LoadAsync().ConfigureAwait(false);
        var repo = config.AppGitHubRepo;
        if (string.IsNullOrWhiteSpace(repo))
            return null;

        var info = await _appReleaseClient.CheckAsync(repo, ct).ConfigureAwait(false);
        if (info is null)
            return null;

        config.LastAppVersion = info.CurrentVersion;
        await _configStore.SaveAsync(config).ConfigureAwait(false);
        return info;
    }

    public async Task<string?> DownloadAppUpdateAsync(AppUpdateInfo info, CancellationToken ct = default)
    {
        try
        {
            return await _appReleaseClient.DownloadAsync(info, ct).ConfigureAwait(false);
        }
        catch
        {
            return null;
        }
    }

    private async Task UpdateAppAsync(AppConfig config, CancellationToken ct)
    {
        if (string.IsNullOrWhiteSpace(config.AppGitHubRepo))
            return;

        try
        {
            var info = await CheckAppUpdateAsync(ct).ConfigureAwait(false);
            if (info is null || !info.IsUpdateAvailable)
                return;

            if (string.Equals(config.SkippedAppVersion, info.LatestVersion, StringComparison.OrdinalIgnoreCase))
                return;
        }
        catch
        {
            // Best-effort background check.
        }
    }

    private static void StopRunningWinws()
    {
        foreach (var process in SysProcess.GetProcessesByName("winws"))
        {
            try
            {
                if (!process.HasExited)
                    process.Kill(entireProcessTree: true);
            }
            catch
            {
                // Best-effort stop before replacing binaries.
            }
            finally
            {
                process.Dispose();
            }
        }
    }
}
